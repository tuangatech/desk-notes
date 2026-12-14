//! The clocks of the Focus notes (functional spec 14.4). The page works out what a click does
//! to its own note's clocks; this keeps the result in focus.json, lets only one run across all
//! windows, and says which window has a running one and so stays on top.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

use crate::{notes, state, windows};

const FILE: &str = "focus.json";
/// Far more than a Focus shows, and more than one can be typed to hold.
const MOST_CLOCKS: usize = 32;
const LONGEST_TEXT: usize = 1_000;
const LONGEST_TIME: u64 = 24 * 60 * 60 * 1_000;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Running,
    /// Stopped by a click on it, or by closing: it still shows as a clock.
    Paused,
    /// Stopped because another task was started.
    Stopped,
}

/// The clock of one task. Times are in milliseconds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Clock {
    /// The task's text and line, by which the page finds it again.
    text: String,
    line: u32,
    /// The whole time, and what was left of it when the clock last stopped.
    total: u64,
    left: u64,
    /// When a running clock ends, since 1970; `None` for one that is not running.
    ends_at: Option<u64>,
    phase: Phase,
}

impl Clock {
    fn runs(&self) -> bool {
        self.phase == Phase::Running
    }

    fn halt(&mut self, now: u64, phase: Phase) {
        if let Some(ends_at) = self.ends_at.take() {
            self.left = ends_at.saturating_sub(now).min(self.total);
        }
        self.phase = phase;
    }

    /// Holds what came from a page or a file to what makes sense.
    fn checked(mut self) -> Option<Clock> {
        if self.text.chars().count() > LONGEST_TEXT {
            return None;
        }
        self.total = self.total.min(LONGEST_TIME);
        self.left = self.left.min(self.total);
        if self.runs() && self.ends_at.is_none() {
            self.phase = Phase::Paused;
        }
        if !self.runs() {
            self.ends_at = None;
        }
        Some(self)
    }
}

/// Every note's clocks, by uid.
#[derive(Debug, Default, PartialEq)]
pub struct Book(BTreeMap<String, Vec<Clock>>);

impl Book {
    pub fn of(&self, uid: &str) -> Vec<Clock> {
        self.0.get(uid).cloned().unwrap_or_default()
    }

    pub fn running(&self, uid: &str) -> bool {
        self.0
            .get(uid)
            .is_some_and(|all| all.iter().any(Clock::runs))
    }

    /// Takes a note's clocks as its page has them. A running one stops every other; returns
    /// the notes whose clock that stopped.
    fn put(&mut self, uid: &str, clocks: Vec<Clock>, now: u64) -> Vec<String> {
        let mut clocks: Vec<Clock> = clocks
            .into_iter()
            .take(MOST_CLOCKS)
            .filter_map(Clock::checked)
            .collect();
        let mut one = false;
        for clock in &mut clocks {
            if clock.runs() {
                if one {
                    clock.halt(now, Phase::Stopped);
                }
                one = true;
            }
        }
        let stopped = if one {
            self.halt(now, Phase::Stopped, |other| other != uid)
        } else {
            Vec::new()
        };
        if clocks.is_empty() {
            self.0.remove(uid);
        } else {
            self.0.insert(uid.to_owned(), clocks);
        }
        stopped
    }

    /// Stops the running clocks of the notes `which` picks; returns their uids.
    fn halt(&mut self, now: u64, phase: Phase, which: impl Fn(&str) -> bool) -> Vec<String> {
        let mut stopped = Vec::new();
        for (uid, clocks) in &mut self.0 {
            if !which(uid) || !clocks.iter().any(Clock::runs) {
                continue;
            }
            for clock in clocks.iter_mut().filter(|clock| clock.runs()) {
                clock.halt(now, phase);
            }
            stopped.push(uid.clone());
        }
        stopped
    }

    /// The file's clocks. One that was still running, after a crash, is paused with what is
    /// left of it now.
    fn parse(text: &str, now: u64) -> Book {
        let value: Value = serde_json::from_str(text).unwrap_or_default();
        let mut book = Book::default();
        for (uid, entry) in value
            .get("notes")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
        {
            let Ok(clocks) = serde_json::from_value::<Vec<Clock>>(entry.clone()) else {
                continue;
            };
            if notes::is_uid(uid) {
                book.put(uid, clocks, now);
            }
        }
        book.halt(now, Phase::Paused, |_| true);
        book
    }

    fn to_json(&self) -> String {
        json!({ "schema": 1, "notes": self.0 }).to_string()
    }
}

/// The clocks in memory, and the turn to write them.
#[derive(Default)]
pub struct Clocks {
    book: Mutex<Book>,
    /// Held while the file is written, so that writes go one at a time and the last one on
    /// disk is the newest. `book` is never held for that.
    saving: Mutex<()>,
}

impl Clocks {
    fn lock(&self) -> MutexGuard<'_, Book> {
        self.book.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
        })
}

/// Saves before returning. The clocks are read once the turn to write has come.
pub fn save_now(app: &AppHandle) {
    let clocks = app.state::<Clocks>();
    let _turn = clocks.saving.lock().unwrap_or_else(PoisonError::into_inner);
    let text = clocks.lock().to_json();
    if let Err(error) = state::write_file(app, FILE, &text) {
        eprintln!("could not save the clocks: {error}");
    }
}

/// Saves on a worker thread: the caller may be the thread that draws the windows.
fn save(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || save_now(&app));
}

pub fn load(app: &AppHandle) -> Clocks {
    let book = state::saved(app, FILE).map_or_else(Book::default, |text| Book::parse(&text, now()));
    Clocks {
        book: Mutex::new(book),
        saving: Mutex::new(()),
    }
}

/// A note's clocks, as they are now.
pub fn of(app: &AppHandle, uid: &str) -> Vec<Clock> {
    app.state::<Clocks>().lock().of(uid)
}

pub fn running(app: &AppHandle, uid: &str) -> bool {
    app.state::<Clocks>().lock().running(uid)
}

/// Tells the windows of notes whose clock was stopped from here, and lets them off the top.
fn tell(app: &AppHandle, uids: &[String]) {
    for uid in uids {
        let clocks = app.state::<Clocks>().lock().of(uid);
        let _ = app.emit_to(notes::label_of(uid), "clocks", clocks);
        windows::keep_on_top(app, uid);
    }
}

/// Pauses the clock of one note, or of every note: closing and quitting do that.
pub fn pause(app: &AppHandle, only: Option<&str>) {
    let stopped = app
        .state::<Clocks>()
        .lock()
        .halt(now(), Phase::Paused, |uid| {
            only.is_none_or(|one| one == uid)
        });
    if !stopped.is_empty() {
        save(app);
    }
    tell(app, &stopped);
}

/// The note was deleted, or its server was left.
pub fn forget(app: &AppHandle, uid: &str) {
    let removed = app.state::<Clocks>().lock().0.remove(uid).is_some();
    if removed {
        save(app);
    }
}

#[tauri::command]
pub async fn read_clocks(window: WebviewWindow) -> Result<Vec<Clock>, String> {
    let uid = notes::uid_of(window.label()).ok_or("this window has no note")?;
    Ok(window.app_handle().state::<Clocks>().lock().of(uid))
}

/// The window's own note's clocks, after a click or a change of its tasks.
#[tauri::command]
pub async fn write_clocks(window: WebviewWindow, clocks: Vec<Clock>) -> Result<(), String> {
    let app = window.app_handle();
    let uid = notes::uid_of(window.label()).ok_or("this window has no note")?;
    let stopped = app.state::<Clocks>().lock().put(uid, clocks, now());
    save(app);
    windows::keep_on_top(app, uid);
    tell(app, &stopped);
    // The card in All notes names the task whose clock this is.
    windows::list_changed(app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_000_000;

    fn clock(text: &str, phase: Phase, left: u64) -> Clock {
        Clock {
            text: text.into(),
            line: 0,
            total: 60_000,
            left,
            ends_at: (phase == Phase::Running).then_some(NOW + left),
            phase,
        }
    }

    #[test]
    fn a_running_clock_stops_every_other() {
        let mut book = Book::default();
        book.put("a", vec![clock("one", Phase::Running, 60_000)], NOW);
        book.put("b", vec![clock("two", Phase::Paused, 30_000)], NOW);
        assert!(book.running("a") && !book.running("b"));

        let stopped = book.put("b", vec![clock("two", Phase::Running, 30_000)], NOW + 5_000);
        assert_eq!(stopped, ["a"]);
        assert!(book.running("b") && !book.running("a"));
        // The stopped one keeps the time it had left.
        let kept = &book.of("a")[0];
        assert_eq!(
            (kept.phase, kept.left, kept.ends_at),
            (Phase::Stopped, 55_000, None)
        );
    }

    #[test]
    fn a_note_keeps_one_running_clock_of_those_it_sends() {
        let mut book = Book::default();
        let two = vec![
            clock("one", Phase::Running, 60_000),
            clock("two", Phase::Running, 60_000),
        ];
        book.put("a", two, NOW);
        let phases: Vec<Phase> = book.of("a").iter().map(|clock| clock.phase).collect();
        assert_eq!(phases, [Phase::Running, Phase::Stopped]);
    }

    #[test]
    fn a_clock_that_does_not_run_stops_no_other() {
        let mut book = Book::default();
        book.put("a", vec![clock("one", Phase::Running, 60_000)], NOW);
        assert!(
            book.put("b", vec![clock("two", Phase::Paused, 1)], NOW)
                .is_empty()
        );
        assert!(book.running("a"));
        // A note with no clocks left is not kept.
        book.put("a", Vec::new(), NOW);
        assert_eq!(book.of("a"), []);
    }

    #[test]
    fn closing_pauses_the_clock_with_the_time_left() {
        let mut book = Book::default();
        book.put("a", vec![clock("one", Phase::Running, 60_000)], NOW);
        assert_eq!(
            book.halt(NOW + 10_000, Phase::Paused, |uid| uid == "a"),
            ["a"]
        );
        let paused = &book.of("a")[0];
        assert_eq!((paused.phase, paused.left), (Phase::Paused, 50_000));
    }

    #[test]
    fn the_file_is_read_back_and_a_clock_left_running_is_paused() {
        let mut book = Book::default();
        book.put("a", vec![clock("one", Phase::Running, 60_000)], NOW);
        book.put("b", vec![clock("two", Phase::Stopped, 20_000)], NOW);
        let text = book.to_json();

        let later = Book::parse(&text, NOW + 45_000);
        assert_eq!(later.of("a")[0].left, 15_000);
        assert_eq!(later.of("a")[0].phase, Phase::Paused);
        assert_eq!(later.of("b"), book.of("b"));
        // Ended while the app was not running.
        assert_eq!(Book::parse(&text, NOW + 600_000).of("a")[0].left, 0);
    }

    #[test]
    fn what_makes_no_sense_is_left_out() {
        for text in [
            "",
            "not json",
            "{}",
            r#"{"notes":{"Bad Uid":[]}}"#,
            r#"{"notes":{"a":1}}"#,
        ] {
            assert_eq!(Book::parse(text, NOW), Book::default(), "{text}");
        }
        let mut book = Book::default();
        let mut long = clock(&"x".repeat(LONGEST_TEXT + 1), Phase::Paused, 1);
        long.line = 1;
        let mut over = clock("over", Phase::Paused, 90_000);
        over.ends_at = Some(1);
        book.put("a", vec![long, over], NOW);
        let kept = book.of("a");
        assert_eq!(kept.len(), 1);
        assert_eq!((kept[0].left, kept[0].ends_at), (60_000, None));
    }
}
