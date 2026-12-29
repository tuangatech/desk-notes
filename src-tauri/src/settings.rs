//! What this computer remembers about each note, in settings.json (technical design 15.2).
//! Rust is the only writer: the windows ask for a change and are told the result.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde_json::{Value, json};
use tauri::{AppHandle, Manager};

use crate::gifenc::Quality;
use crate::notes::Kind;
use crate::{color, notes, state};

const FILE: &str = "settings.json";
const DEFAULT_SIZE: u8 = 14;
const MIN_SIZE: u8 = 10;
const MAX_SIZE: u8 = 28;

/// One note's settings. The place and size of its window are the window-state plugin's.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteSettings {
    /// Kept here so that a window knows it before Andy has answered, and offline.
    pub kind: Kind,
    /// `None` until one was picked here or taken from Andy; the note is then blue.
    pub color: Option<String>,
    /// The colour is not yet stored in Andy.
    pub color_pending: bool,
    pub pinned: bool,
    /// Has a window on this computer (not put away). Only opening or making the note here
    /// sets it: settings made to remember something else must not bring a window.
    pub open: bool,
    /// Put away by its window's Hide button, so **Show all** brings it back. It counts only
    /// while `open` is false.
    pub hidden: bool,
}

impl Default for NoteSettings {
    fn default() -> Self {
        NoteSettings {
            kind: Kind::Note,
            color: None,
            color_pending: false,
            pinned: true,
            open: false,
            hidden: false,
        }
    }
}

/// The settings of Focus (functional spec 14.5), the same for every Focus on this computer.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FocusSettings {
    /// The time of a task.
    pub minutes: u8,
    /// Characters in a task.
    pub chars: u8,
}

/// What Settings offers; `notes.html` has the same (tests/focus.test.ts checks).
const MINUTES: [u8; 4] = [10, 15, 20, 30];
const CHARS: [u8; 3] = [30, 40, 50];

impl Default for FocusSettings {
    fn default() -> Self {
        FocusSettings {
            minutes: 20,
            chars: 40,
        }
    }
}

impl FocusSettings {
    fn offered(&self) -> bool {
        MINUTES.contains(&self.minutes) && CHARS.contains(&self.chars)
    }
}

/// The settings of Focus in the file; a value that is not offered gets its default.
fn focus_of(value: &Value) -> FocusSettings {
    let read = |name: &str, offered: &[u8], default: u8| {
        value["focus"][name]
            .as_u64()
            .and_then(|number| u8::try_from(number).ok())
            .filter(|number| offered.contains(number))
            .unwrap_or(default)
    };
    let default = FocusSettings::default();
    FocusSettings {
        minutes: read("minutes", &MINUTES, default.minutes),
        chars: read("chars", &CHARS, default.chars),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub font_size: u8,
    pub focus: FocusSettings,
    /// All notes has been put in its default place; where it is moved to is kept from then on.
    pub list_placed: bool,
    /// What Andy knows this computer by (`X-Client`): a random id, made once.
    pub client: Option<String>,
    /// Clipboard history (functional spec 16) is switched on. On at first (from 0.7.2); a saved choice is kept.
    pub clipboard_history: bool,
    /// Its hotkey as the global-shortcut plugin writes it (`Control+Super+KeyV`); the system's
    /// default when none.
    pub clipboard_hotkey: Option<String>,
    /// A pick is pasted at once (otherwise it is only put on the clipboard).
    pub clipboard_paste: bool,
    /// A reminder that rings brings its window to the front. On until the owner says otherwise.
    pub reminders_front: bool,
    /// The newest version whose line on My desk was closed (spec 20).
    pub update_dismissed: Option<String>,
    /// Screen recording's choices (spec 19.1): frames a second, the quality's name, and the size
    /// of the frame in logical pixels.
    pub rec_fps: u32,
    pub rec_quality: String,
    /// "gif" or "mp4".
    pub rec_format: String,
    /// "free", "1:1", "4:3" or "3:2".
    pub rec_shape: String,
    /// An MP4 gets the computer's sound; off at first.
    pub rec_sound: bool,
    pub rec_size: Option<(u32, u32)>,
    pub notes: BTreeMap<String, NoteSettings>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            font_size: DEFAULT_SIZE,
            focus: FocusSettings::default(),
            list_placed: false,
            client: None,
            clipboard_history: true,
            clipboard_hotkey: None,
            clipboard_paste: true,
            reminders_front: true,
            update_dismissed: None,
            rec_fps: crate::recorder::FPS_DEFAULT,
            rec_quality: Quality::default().name().to_string(),
            rec_format: crate::recorder::Format::default().name().to_string(),
            rec_shape: crate::rec::Shape::default().name().to_string(),
            rec_sound: false,
            rec_size: None,
            notes: BTreeMap::new(),
        }
    }
}

pub fn clamp_size(size: i64) -> u8 {
    u8::try_from(size.clamp(MIN_SIZE.into(), MAX_SIZE.into())).unwrap_or(DEFAULT_SIZE)
}

fn known_color(value: &Value) -> Option<String> {
    value
        .as_str()
        .filter(|name| color::is_known(name))
        .map(str::to_owned)
}

fn flag(value: Option<&Value>, default: bool) -> bool {
    value.and_then(Value::as_bool).unwrap_or(default)
}

/// The frame's size from the file, when both numbers are sensible.
fn rec_size_of(value: &Value) -> Option<(u32, u32)> {
    let pair = value.get("rec_size")?.as_array()?;
    let side = |i: usize| {
        pair.get(i)
            .and_then(Value::as_u64)
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| (1..=20_000).contains(n))
    };
    Some((side(0)?, side(1)?))
}

fn size_of(value: &Value) -> u8 {
    value
        .get("font_size")
        .and_then(Value::as_i64)
        .map_or(DEFAULT_SIZE, clamp_size)
}

/// `None` when the file is not ours. A single bad value gets its default. Schema 1, the
/// file of the one-note app, becomes the settings of `main`.
pub fn parse(json: &str) -> Option<Settings> {
    let value: Value = serde_json::from_str(json).ok()?;
    let mut settings = Settings {
        font_size: size_of(&value),
        focus: focus_of(&value),
        list_placed: flag(value.get("list_placed"), false),
        client: value
            .get("client")
            .and_then(Value::as_str)
            .filter(|id| notes::is_uid(id))
            .map(str::to_owned),
        clipboard_history: flag(value.get("clipboard_history"), true),
        clipboard_hotkey: value
            .get("clipboard_hotkey")
            .and_then(Value::as_str)
            .filter(|text| text.len() <= 64)
            .map(str::to_owned),
        clipboard_paste: flag(value.get("clipboard_paste"), true),
        reminders_front: flag(value.get("reminders_front"), true),
        update_dismissed: value
            .get("update_dismissed")
            .and_then(Value::as_str)
            .filter(|text| text.len() <= 32)
            .map(str::to_owned),
        rec_fps: value
            .get("rec_fps")
            .and_then(Value::as_u64)
            .and_then(|fps| u32::try_from(fps).ok())
            .filter(|fps| crate::recorder::FPS_CHOICES.contains(fps))
            .unwrap_or(crate::recorder::FPS_DEFAULT),
        rec_quality: value
            .get("rec_quality")
            .and_then(Value::as_str)
            .and_then(Quality::named)
            .unwrap_or_default()
            .name()
            .to_string(),
        rec_format: value
            .get("rec_format")
            .and_then(Value::as_str)
            .and_then(crate::recorder::Format::named)
            .unwrap_or_default()
            .name()
            .to_string(),
        rec_shape: value
            .get("rec_shape")
            .and_then(Value::as_str)
            .and_then(crate::rec::Shape::named)
            .unwrap_or_default()
            .name()
            .to_string(),
        rec_sound: value
            .get("rec_sound")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        rec_size: rec_size_of(&value),
        notes: BTreeMap::new(),
    };
    match value.get("schema")?.as_u64()? {
        1 => {
            let color = value.get("color").and_then(known_color);
            // A file from before colours were shared holds a colour that was picked, or the
            // default; either counts as this computer's own.
            let set = flag(value.get("color_set"), color.is_some()) && color.is_some();
            settings.notes.insert(
                notes::MAIN.to_owned(),
                NoteSettings {
                    kind: Kind::Note,
                    color: if set { color.clone() } else { None },
                    color_pending: set && flag(value.get("color_pending"), false),
                    pinned: flag(value.get("pinned"), true),
                    open: true,
                    hidden: false,
                },
            );
        }
        2 => {
            let entries = value.get("notes")?.as_object()?;
            for (uid, entry) in entries {
                if !notes::is_uid(uid) {
                    continue;
                }
                let color = entry.get("color").and_then(known_color);
                settings.notes.insert(
                    uid.clone(),
                    NoteSettings {
                        kind: Kind::named(entry.get("kind").and_then(Value::as_str)),
                        color_pending: color.is_some() && flag(entry.get("color_pending"), false),
                        color,
                        pinned: flag(entry.get("pinned"), true),
                        open: flag(entry.get("open"), false),
                        hidden: flag(entry.get("hidden"), false),
                    },
                );
            }
        }
        _ => return None,
    }
    Some(settings)
}

pub fn to_json(settings: &Settings) -> String {
    let notes: serde_json::Map<String, Value> = settings
        .notes
        .iter()
        .map(|(uid, note)| {
            let entry = json!({
                "kind": note.kind.name(),
                "color": note.color,
                "color_pending": note.color_pending,
                "pinned": note.pinned,
                "open": note.open,
                "hidden": note.hidden,
            });
            (uid.clone(), entry)
        })
        .collect();
    json!({
        "schema": 2,
        "font_size": settings.font_size,
        "focus": settings.focus,
        "list_placed": settings.list_placed,
        "client": settings.client,
        "clipboard_history": settings.clipboard_history,
        "clipboard_hotkey": settings.clipboard_hotkey,
        "clipboard_paste": settings.clipboard_paste,
        "reminders_front": settings.reminders_front,
        "update_dismissed": settings.update_dismissed,
        "rec_fps": settings.rec_fps,
        "rec_quality": settings.rec_quality,
        "rec_format": settings.rec_format,
        "rec_shape": settings.rec_shape,
        "rec_sound": settings.rec_sound,
        "rec_size": settings.rec_size,
        "notes": notes,
    })
    .to_string()
}

/// What a window needs to draw itself.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct View {
    pub kind: Kind,
    pub color: String,
    pub pinned: bool,
    pub font_size: u8,
}

impl Settings {
    /// The kept id, or a new one that is now kept; true when it is new.
    fn client_id(&mut self) -> (String, bool) {
        if let Some(id) = &self.client {
            return (id.clone(), false);
        }
        let id = notes::new_uid();
        self.client = Some(id.clone());
        (id, true)
    }

    pub fn note(&self, uid: &str) -> NoteSettings {
        self.notes.get(uid).cloned().unwrap_or_default()
    }

    /// Changes one note's settings, making them first for a note that had none, and returns
    /// its new view.
    fn change(&mut self, uid: &str, change: impl FnOnce(&mut NoteSettings)) -> View {
        change(self.notes.entry(uid.to_owned()).or_default());
        self.view(uid)
    }

    pub fn view(&self, uid: &str) -> View {
        let note = self.note(uid);
        View {
            kind: note.kind,
            color: note.color.unwrap_or_else(|| "blue".to_owned()),
            pinned: note.pinned,
            font_size: self.font_size,
        }
    }
}

/// The settings in memory, and the file they are written to.
pub struct Store {
    inner: Mutex<Settings>,
    /// Held while the file is written, so that writes go one at a time and the last one on
    /// disk is the newest. `inner` is never held for that: a window asking for its settings
    /// does not wait for the disk.
    saving: Mutex<()>,
    /// False when the file was there but could not be read: writing would replace what was
    /// never seen.
    writable: bool,
}

impl Store {
    pub fn load(app: &AppHandle) -> Store {
        let (settings, writable) = match state::saved(app, FILE) {
            None => (Settings::default(), true),
            Some(json) => match parse(&json) {
                Some(settings) => (settings, true),
                None => {
                    // Not ours: kept under another name, never overwritten.
                    let moved = state::set_aside_file(app, FILE).is_ok();
                    (Settings::default(), moved)
                }
            },
        };
        Store::new(settings, writable)
    }

    fn new(settings: Settings, writable: bool) -> Store {
        Store {
            inner: Mutex::new(settings),
            saving: Mutex::new(()),
            writable,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Settings> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn get(&self) -> Settings {
        self.lock().clone()
    }

    /// Changes one note's settings, writes the file, and returns the note's new view. A lost
    /// write is not worth a failure: the next change writes everything again.
    pub fn update(
        &self,
        app: &AppHandle,
        uid: &str,
        change: impl FnOnce(&mut NoteSettings),
    ) -> View {
        let view = self.lock().change(uid, change);
        self.write(app);
        view
    }

    pub fn set_font_size(&self, app: &AppHandle, size: i64) -> u8 {
        let size = {
            let mut settings = self.lock();
            settings.font_size = clamp_size(size);
            settings.font_size
        };
        self.write(app);
        size
    }

    /// The line saying this version is out was closed.
    pub fn dismiss_update(&self, app: &AppHandle, version: String) {
        self.lock().update_dismissed = Some(version);
        self.write(app);
    }

    /// True the first time it is asked on this computer, and never again.
    pub fn first_placement(&self, app: &AppHandle) -> bool {
        let first = !std::mem::replace(&mut self.lock().list_placed, true);
        if first {
            self.write(app);
        }
        first
    }

    /// Keeps the settings of Focus; a value that Settings does not offer is refused.
    pub fn set_focus(&self, app: &AppHandle, focus: FocusSettings) -> Result<(), String> {
        if !focus.offered() {
            return Err("not a choice of this version".to_string());
        }
        self.lock().focus = focus;
        self.write(app);
        Ok(())
    }

    pub fn set_reminders_front(&self, app: &AppHandle, on: bool) {
        self.lock().reminders_front = on;
        self.write(app);
    }

    /// This computer's id, made and written the first time it is asked for.
    pub fn client_id(&self, app: &AppHandle) -> String {
        let (id, made) = self.lock().client_id();
        if made {
            self.write(app);
        }
        id
    }

    /// Keeps the recording choices; the size only when there is one.
    pub fn set_recording(
        &self,
        app: &AppHandle,
        fps: u32,
        quality: &str,
        format: &str,
        shape: &str,
        size: Option<(u32, u32)>,
    ) {
        {
            let mut settings = self.lock();
            settings.rec_fps = fps;
            settings.rec_quality = quality.to_string();
            settings.rec_format = format.to_string();
            settings.rec_shape = shape.to_string();
            if size.is_some() {
                settings.rec_size = size;
            }
        }
        self.write(app);
    }

    /// Keeps whether a recording gets the computer's sound.
    pub fn set_recording_sound(&self, app: &AppHandle, on: bool) {
        self.lock().rec_sound = on;
        self.write(app);
    }

    /// Keeps whether clipboard history is on.
    pub fn set_clipboard_history(&self, app: &AppHandle, on: bool) {
        self.lock().clipboard_history = on;
        self.write(app);
    }

    /// Keeps the hotkey of clipboard history (None: the default).
    pub fn set_clipboard_hotkey(&self, app: &AppHandle, hotkey: Option<String>) {
        self.lock().clipboard_hotkey = hotkey;
        self.write(app);
    }

    /// Keeps whether a pick is pasted at once.
    pub fn set_clipboard_paste(&self, app: &AppHandle, on: bool) {
        self.lock().clipboard_paste = on;
        self.write(app);
    }

    /// Forgets a note's settings (it was deleted, or its server was left).
    pub fn forget(&self, app: &AppHandle, uid: &str) {
        let removed = self.lock().notes.remove(uid).is_some();
        if removed {
            self.write(app);
        }
    }

    /// Saves on a worker thread: the write waits for the disk, and the caller is usually the
    /// thread that draws the windows.
    fn write(&self, app: &AppHandle) {
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || store(&app).save(&app));
    }

    /// Saves before returning. On the way out, so that a write still waiting is not lost.
    pub fn save(&self, app: &AppHandle) {
        self.persist(|json| state::write_file(app, FILE, json));
    }

    /// Hands the settings as they are now to `save`. The settings are read once the turn to
    /// write has come, so a write that waited saves the changes made meanwhile too.
    fn persist(&self, save: impl FnOnce(&str) -> Result<(), String>) {
        if !self.writable {
            return;
        }
        let _turn = self.saving.lock().unwrap_or_else(PoisonError::into_inner);
        let json = to_json(&self.lock());
        if let Err(error) = save(&json) {
            eprintln!("could not save the settings: {error}");
        }
    }
}

pub fn store(app: &AppHandle) -> tauri::State<'_, Store> {
    app.state::<Store>()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipboard_history_is_on_and_pastes_until_the_owner_says_otherwise() {
        let settings = parse(r#"{"schema":2,"notes":{}}"#).unwrap();
        assert!(settings.clipboard_history);
        assert_eq!(settings.clipboard_hotkey, None);
        assert!(settings.clipboard_paste);
        assert!(Settings::default().clipboard_history);
    }

    #[test]
    fn a_saved_choice_to_switch_the_clipboard_history_off_is_kept() {
        let settings = parse(r#"{"schema":2,"notes":{},"clipboard_history":false}"#).unwrap();
        assert!(!settings.clipboard_history);
    }

    #[test]
    fn the_recording_choices_start_at_8_frames_medium_and_come_back() {
        let settings = parse(r#"{"schema":2,"notes":{}}"#).unwrap();
        assert_eq!(
            (
                settings.rec_fps,
                settings.rec_quality.as_str(),
                settings.rec_size
            ),
            (8, "medium", None)
        );
        assert_eq!(
            (settings.rec_format.as_str(), settings.rec_shape.as_str()),
            ("gif", "free")
        );
        assert!(!settings.rec_sound);
        let chosen = Settings {
            rec_fps: 30,
            rec_quality: "high".into(),
            rec_format: "mp4".into(),
            rec_shape: "3:2".into(),
            rec_sound: true,
            rec_size: Some((700, 400)),
            ..Settings::default()
        };
        assert_eq!(parse(&to_json(&chosen)).unwrap(), chosen);
    }

    #[test]
    fn a_bad_recording_choice_gets_its_default() {
        let json = r#"{"schema":2,"rec_fps":7,"rec_quality":"best","rec_format":"avi","rec_shape":"5:4","rec_sound":"yes","rec_size":[0,99999999],"notes":{}}"#;
        let settings = parse(json).unwrap();
        assert_eq!(
            (
                settings.rec_fps,
                settings.rec_quality.as_str(),
                settings.rec_size
            ),
            (8, "medium", None)
        );
        assert_eq!(
            (settings.rec_format.as_str(), settings.rec_shape.as_str()),
            ("gif", "free")
        );
    }

    #[test]
    fn the_clipboard_choices_are_written_and_read_back() {
        let settings = Settings {
            clipboard_history: false,
            clipboard_hotkey: Some("Control+Alt+KeyH".into()),
            clipboard_paste: false,
            ..Settings::default()
        };
        assert_eq!(parse(&to_json(&settings)).unwrap(), settings);
    }

    #[test]
    fn the_file_of_the_one_note_app_becomes_the_main_note() {
        let old = r#"{"schema":1,"pinned":false,"font_size":18,"color":"pink"}"#;
        let settings = parse(old).unwrap();
        assert_eq!(settings.font_size, 18);
        assert_eq!(
            settings.note("main"),
            NoteSettings {
                kind: Kind::Note,
                color: Some("pink".into()),
                color_pending: false,
                pinned: false,
                open: true,
                hidden: false,
            }
        );
    }

    #[test]
    fn an_old_colour_that_was_never_shared_is_still_pending() {
        let old = r#"{"schema":1,"color":"green","color_set":true,"color_pending":true}"#;
        let main = parse(old).unwrap().note("main");
        assert_eq!(main.color.as_deref(), Some("green"));
        assert!(main.color_pending);
        let none = parse(r#"{"schema":1,"color":"green","color_set":false}"#).unwrap();
        assert_eq!(none.note("main").color, None);
        let unknown = parse(r#"{"schema":1,"color":"plaid"}"#).unwrap();
        assert_eq!(unknown.note("main").color, None);
    }

    #[test]
    fn a_bad_value_gets_its_default_and_the_rest_is_kept() {
        let json = r#"{"schema":2,"font_size":400,"notes":{
            "main":{"color":"charcoal","pinned":"yes","open":false},
            "Bad Uid":{"color":"pink"},
            "a-1":{"color":"plaid","color_pending":true}}}"#;
        let settings = parse(json).unwrap();
        assert_eq!(settings.font_size, 28);
        assert_eq!(settings.notes.len(), 2);
        let main = settings.note("main");
        assert_eq!(main.color.as_deref(), Some("charcoal"));
        assert!(main.pinned);
        assert!(!main.open);
        // An unknown colour, and a pending flag that goes with none.
        assert_eq!(settings.note("a-1"), NoteSettings::default());
    }

    #[test]
    fn a_file_that_is_not_ours_is_refused() {
        for json in [
            "not json",
            "null",
            "[]",
            r#"{"schema":3}"#,
            r#"{"pinned":true}"#,
        ] {
            assert_eq!(parse(json), None, "{json}");
        }
        assert_eq!(parse(r#"{"schema":2}"#), None, "a schema 2 file has notes");
    }

    #[test]
    fn what_is_written_is_read_back() {
        let mut settings = Settings {
            font_size: 20,
            list_placed: true,
            reminders_front: false,
            client: Some("0f5e-1".into()),
            ..Settings::default()
        };
        settings.notes.insert(
            "main".into(),
            NoteSettings {
                kind: Kind::Focus,
                color: Some("yellow".into()),
                color_pending: true,
                pinned: false,
                open: true,
                hidden: false,
            },
        );
        settings.notes.insert("a-1".into(), NoteSettings::default());
        settings.notes.insert(
            "a-2".into(),
            NoteSettings {
                hidden: true,
                ..NoteSettings::default()
            },
        );
        assert_eq!(parse(&to_json(&settings)), Some(settings));
    }

    #[test]
    fn a_file_from_before_the_kinds_holds_notes() {
        let old =
            r#"{"schema":2,"notes":{"main":{},"a-1":{"kind":"plaid"},"a-2":{"kind":"focus"}}}"#;
        let settings = parse(old).unwrap();
        assert_eq!(settings.note("main").kind, Kind::Note);
        assert_eq!(settings.note("a-1").kind, Kind::Note);
        assert_eq!(settings.note("a-2").kind, Kind::Focus);
    }

    #[test]
    fn the_settings_of_focus_are_kept_and_a_value_not_offered_is_not() {
        // A file from before the settings.
        let old = parse(r#"{"schema":2,"notes":{}}"#).unwrap();
        assert_eq!(old.focus, FocusSettings::default());
        let chosen = FocusSettings {
            minutes: 10,
            chars: 50,
        };
        let settings = Settings {
            focus: chosen,
            ..Settings::default()
        };
        assert_eq!(parse(&to_json(&settings)).unwrap().focus, chosen);
        // `tasks` is in files from before the limit went, and is passed over.
        let bad = r#"{"schema":2,"notes":{},"focus":{"minutes":0,"chars":50,"tasks":5}}"#;
        assert_eq!(
            parse(bad).unwrap().focus,
            FocusSettings {
                chars: 50,
                ..FocusSettings::default()
            }
        );
        assert!(!to_json(&settings).contains("tasks"));
        assert!(chosen.offered());
        assert!(
            !FocusSettings {
                chars: 41,
                ..chosen
            }
            .offered()
        );
    }

    #[test]
    fn the_id_andy_knows_this_computer_by_is_made_once() {
        let mut settings = Settings::default();
        let (id, made) = settings.client_id();
        assert!(made && notes::is_uid(&id));
        // The next start reads it back.
        let mut kept = parse(&to_json(&settings)).unwrap();
        assert_eq!(kept.client_id(), (id, false));
        // One Andy would ignore is not kept.
        let bad = parse(r#"{"schema":2,"notes":{},"client":"Not An Id"}"#).unwrap();
        assert_eq!(bad.client, None);
    }

    #[test]
    fn a_note_with_no_colour_looks_blue() {
        let view = Settings::default().view("main");
        assert_eq!(
            view,
            View {
                kind: Kind::Note,
                color: "blue".into(),
                pinned: true,
                font_size: 14
            }
        );
    }

    fn store_with_font_size(size: u8, writable: bool) -> Store {
        Store::new(
            Settings {
                font_size: size,
                ..Settings::default()
            },
            writable,
        )
    }

    #[test]
    fn the_settings_are_free_while_the_file_is_written() {
        let store = store_with_font_size(20, true);
        let mut free = false;
        store.persist(|_| {
            free = store.inner.try_lock().is_ok();
            Ok(())
        });
        assert!(
            free,
            "a window asking for its settings would wait for the disk"
        );
    }

    #[test]
    fn what_is_saved_is_the_settings_of_that_moment() {
        let store = store_with_font_size(20, true);
        let mut saved = String::new();
        store.persist(|json| {
            saved = json.to_owned();
            Ok(())
        });
        assert_eq!(parse(&saved).map(|settings| settings.font_size), Some(20));
        // A change made after that is in the next write, not lost.
        store.lock().font_size = 12;
        store.persist(|json| {
            saved = json.to_owned();
            Ok(())
        });
        assert_eq!(parse(&saved).map(|settings| settings.font_size), Some(12));
    }

    #[test]
    fn a_failed_write_is_not_an_error_and_nothing_is_written_when_unwritable() {
        let store = store_with_font_size(20, true);
        store.persist(|_| Err("disk full".into()));
        let store = store_with_font_size(20, false);
        store.persist(|_| panic!("the file was not read, so it must not be replaced"));
    }

    #[test]
    fn remembering_something_about_a_note_does_not_open_its_window() {
        let mut settings = Settings::default();
        // A listed note that was never opened here, with a colour picked on another computer.
        settings.change("a-1", |note| note.color = Some("pink".into()));
        assert!(!settings.note("a-1").open);
        // It is a Focus: the listed kind goes on the entry just made.
        settings.change("a-1", |note| note.kind = Kind::Focus);
        // Nor at the next start.
        let saved = parse(&to_json(&settings)).unwrap();
        assert!(!saved.note("a-1").open);
        assert_eq!(saved.note("a-1").color.as_deref(), Some("pink"));
        assert_eq!(saved.note("a-1").kind, Kind::Focus);
        // A note opened here comes back, also after its colour changes.
        settings.change("a-2", |note| note.open = true);
        settings.change("a-2", |note| note.color = Some("green".into()));
        assert!(parse(&to_json(&settings)).unwrap().note("a-2").open);
    }
}
