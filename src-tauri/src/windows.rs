//! The note windows and the All notes window: creating, showing, hiding and closing them,
//! keeping their places, and quitting (technical design 15.1, 15.6).

use std::collections::HashSet;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tauri::{
    AppHandle, Emitter, LogicalPosition, Manager, PhysicalPosition, Runtime, WebviewUrl,
    WebviewWindow, WebviewWindowBuilder, Window, WindowEvent,
};
use tauri_plugin_window_state::{AppHandleExt, StateFlags};

use crate::api::Api;
use crate::notes::{self, MAX_NOTES};
use crate::notes_list::{self, List};
use crate::settings::{self, View};
use crate::{color, snapping, state, tray};

/// The window with the list of notes and the Settings.
pub const NOTES: &str = "notes";

/// How long the windows may take to write their notes before the app goes on without them.
const FLUSH_WAIT: Duration = Duration::from_secs(3);

/// A new note opens this far to the right of and below the one it was made from.
const CASCADE: f64 = 28.0;

/// What is remembered about each window.
pub const REMEMBERED: StateFlags = StateFlags::POSITION.union(StateFlags::SIZE);

/// What a click on the tray icon should do.
#[derive(Debug, PartialEq)]
pub enum TrayClick {
    Show,
    Hide,
}

/// With no note open, a click opens one. With notes open, it hides them all only when every
/// one is on screen and pinned: an unpinned window may be under others, so it is brought
/// forward instead.
pub fn tray_click_action(notes: &[(bool, bool, bool)]) -> TrayClick {
    // Each is (visible, minimized, pinned).
    let all_on_top = !notes.is_empty()
        && notes
            .iter()
            .all(|&(visible, minimized, pinned)| visible && !minimized && pinned);
    if all_on_top {
        TrayClick::Hide
    } else {
        TrayClick::Show
    }
}

/// The live windows that show a note, with their uids.
pub fn note_windows<R: Runtime>(app: &AppHandle<R>) -> Vec<(String, WebviewWindow<R>)> {
    app.webview_windows()
        .into_iter()
        .filter_map(|(label, window)| notes::uid_of(&label).map(|uid| (uid.to_owned(), window)))
        .collect()
}

fn window_of(app: &AppHandle, uid: &str) -> Option<WebviewWindow> {
    app.get_webview_window(&notes::label_of(uid))
}

fn save_place<R: Runtime>(app: &AppHandle<R>) {
    // The plugin writes only on a clean exit, so a crash or a shutdown would lose the places.
    if let Err(error) = app.save_window_state(REMEMBERED) {
        eprintln!("could not save the window places: {error}");
    }
}

/// Shows a window's settings: colour, pin, and the text size, at once.
pub fn apply_view(app: &AppHandle, uid: &str, view: &View) {
    let Some(window) = window_of(app, uid) else {
        return;
    };
    let _ = window.set_always_on_top(view.pinned);
    let _ = window.set_background_color(Some(color::paper(&view.color)));
    let _ = app.emit_to(window.label(), "note-state", view);
    refresh_tray(app);
}

/// The window's own settings, for the page to draw itself.
#[tauri::command]
pub fn note_state(window: WebviewWindow) -> Result<View, String> {
    let uid = notes::uid_of(window.label()).ok_or("this window has no note")?;
    Ok(settings::store(window.app_handle()).get().view(uid))
}

fn builder<'a>(
    app: &'a AppHandle,
    label: &str,
    page: &str,
) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    WebviewWindowBuilder::new(app, label, WebviewUrl::App(page.into()))
        .decorations(false)
        .maximizable(false)
        .visible(false)
        .accept_first_mouse(true)
        .visible_on_all_workspaces(true)
        .min_inner_size(240.0, 200.0)
}

/// Makes the window of a note and, unless `hidden`, shows it. `is_new` is true for a note
/// made here that Andy does not have yet.
fn create_note(
    app: &AppHandle,
    uid: &str,
    hidden: bool,
    is_new: bool,
    at: Option<LogicalPosition<f64>>,
) -> Result<WebviewWindow, String> {
    let view = settings::store(app).get().view(uid);
    // The page reads this before its first paint, so it never shows the wrong colour.
    let start = serde_json::json!({ "color": view.color, "isNew": is_new });
    let mut window = builder(app, &notes::label_of(uid), "index.html")
        .title("New note")
        .inner_size(320.0, 360.0)
        .always_on_top(view.pinned)
        .background_color(color::paper(&view.color))
        .initialization_script(format!("window.__DESKNOTES__ = {start};"));
    if let Some(at) = at {
        window = window.position(at.x, at.y);
    }
    let window = window.build().map_err(|error| error.to_string())?;
    snapping::attach(&window);
    if !hidden {
        let _ = window.show();
        let _ = window.set_focus();
    }
    Ok(window)
}

/// Brings a note's window forward, making it first if it was put away and destroyed.
pub fn open_note(app: &AppHandle, uid: &str) -> Result<(), String> {
    if !notes::is_uid(uid) {
        return Err("not a note".to_string());
    }
    settings::store(app).update(app, uid, |note| note.open = true);
    if let Some(window) = window_of(app, uid) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        let _ = app.emit_to(window.label(), "opened", ());
    } else {
        create_note(app, uid, false, false, None)?;
    }
    refresh_tray(app);
    Ok(())
}

fn live_notes(app: &AppHandle) -> usize {
    let listed = app.state::<List>().entries();
    let local = settings::store(app).get();
    let only_here = local
        .notes
        .keys()
        .filter(|uid| !listed.iter().any(|entry| &entry.uid == *uid))
        .filter(|uid| {
            notes_list::local_note(app, uid)
                .is_some_and(|(text, dirty)| dirty && !text.trim().is_empty())
        })
        .count();
    listed.len() + only_here
}

/// Makes a note beside the one in use. Nothing is sent until something is typed.
pub fn new_note(app: &AppHandle) -> Result<String, String> {
    if live_notes(app) >= MAX_NOTES {
        return Err(format!("{MAX_NOTES} notes already"));
    }
    let uid = notes::new_uid();
    // Beside the note in use, if there is one.
    let at = note_windows(app)
        .into_iter()
        .find(|(_, window)| window.is_focused().unwrap_or(false))
        .and_then(|(_, window)| {
            let scale = window.scale_factor().ok()?;
            let place: PhysicalPosition<i32> = window.outer_position().ok()?;
            Some(LogicalPosition::new(
                f64::from(place.x) / scale + CASCADE,
                f64::from(place.y) / scale + CASCADE,
            ))
        });
    settings::store(app).update(app, &uid, |note| note.open = true);
    create_note(app, &uid, false, true, at)?;
    refresh_tray(app);
    Ok(uid)
}

// A command that makes a window is async: on Windows a synchronous one waits for the window on
// the very thread that has to make it, and the new window never loads.
#[tauri::command]
pub async fn new_note_command(app: AppHandle) -> Result<String, String> {
    new_note(&app)
}

#[tauri::command]
pub async fn open_note_command(
    app: AppHandle,
    window: WebviewWindow,
    uid: String,
) -> Result<(), String> {
    // Only the All notes window names a note: a note window opens others from there.
    if window.label() != NOTES && notes::uid_of(window.label()).is_none() {
        return Err("not allowed".to_string());
    }
    open_note(&app, &uid)
}

/// Brings the All notes window forward, on the Settings page when asked.
pub fn open_notes_window(app: &AppHandle, settings_page: bool) {
    if let Some(window) = app.get_webview_window(NOTES) {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        if settings_page {
            let _ = app.emit_to(NOTES, "open-settings", ());
        }
        return;
    }
    let page = if settings_page {
        "notes.html?settings=1"
    } else {
        "notes.html"
    };
    let created = builder(app, NOTES, page)
        .title("All notes")
        .inner_size(340.0, 420.0)
        .always_on_top(true)
        .build();
    match created {
        Ok(window) => {
            let _ = window.show();
            let _ = window.set_focus();
        }
        Err(error) => eprintln!("could not open the All notes window: {error}"),
    }
}

#[tauri::command]
pub async fn open_all_notes(app: AppHandle) {
    open_notes_window(&app, false);
}

/// Shows every open note, brings it forward, and gives it the focus one at a time.
pub fn show_all(app: &AppHandle) {
    let open: Vec<_> = note_windows(app);
    if open.is_empty() {
        let _ = open_note(app, notes::MAIN);
        return;
    }
    for (_, window) in open {
        let _ = window.unminimize();
        let _ = window.show();
    }
}

fn hide_all(app: &AppHandle) {
    for (_, window) in note_windows(app) {
        let _ = window.hide();
    }
    save_place(app);
}

pub fn toggle_from_tray(app: &AppHandle) {
    let settings = settings::store(app).get();
    let state: Vec<(bool, bool, bool)> = note_windows(app)
        .iter()
        .map(|(uid, window)| {
            (
                window.is_visible().unwrap_or(false),
                window.is_minimized().unwrap_or(false),
                settings.note(uid).pinned,
            )
        })
        .collect();
    match tray_click_action(&state) {
        TrayClick::Show => show_all(app),
        TrayClick::Hide => hide_all(app),
    }
}

/// True when every open note is pinned.
pub fn all_pinned(app: &AppHandle) -> bool {
    let settings = settings::store(app).get();
    let open = note_windows(app);
    !open.is_empty() && open.iter().all(|(uid, _)| settings.note(uid).pinned)
}

/// Pins every note, or unpins every note when all are pinned.
pub fn pin_all(app: &AppHandle) {
    let pinned = !all_pinned(app);
    for (uid, _) in note_windows(app) {
        let view = settings::store(app).update(app, &uid, |note| note.pinned = pinned);
        apply_view(app, &uid, &view);
    }
    refresh_tray(app);
}

pub fn refresh_tray(app: &AppHandle) {
    tray::show_pinned(app, all_pinned(app));
}

/// Pin, colour and text size change on a worker thread, not the main one: each writes the
/// settings file and waits for the disk, which would freeze every window. They go one at a
/// time, so that two quick clicks leave the windows showing the last one.
static VIEW_ORDER: Mutex<()> = Mutex::new(());

fn one_at_a_time() -> MutexGuard<'static, ()> {
    VIEW_ORDER.lock().unwrap_or_else(PoisonError::into_inner)
}

#[tauri::command]
pub async fn set_pinned(app: AppHandle, window: WebviewWindow, pinned: bool) -> Result<(), String> {
    let uid = notes::uid_of(window.label()).ok_or("this window has no note")?;
    let _turn = one_at_a_time();
    let view = settings::store(&app).update(&app, uid, |note| note.pinned = pinned);
    apply_view(&app, uid, &view);
    Ok(())
}

#[tauri::command]
pub async fn set_color(app: AppHandle, window: WebviewWindow, color: String) -> Result<(), String> {
    let uid = notes::uid_of(window.label()).ok_or("this window has no note")?;
    if !color::is_known(&color) {
        return Err("not a colour of this version".to_string());
    }
    let _turn = one_at_a_time();
    let view = notes_list::picked(&app, uid, &color);
    apply_view(&app, uid, &view);
    Ok(())
}

#[tauri::command]
pub async fn set_font_size(app: AppHandle, size: i64) {
    let _turn = one_at_a_time();
    let size = settings::store(&app).set_font_size(&app, size);
    let _ = app.emit("font-size", size);
}

/// The window's note was put away: it is hidden now, and destroyed once nothing is unsent.
fn put_away(window: &Window) {
    let app = window.app_handle();
    if let Some(uid) = notes::uid_of(window.label()) {
        settings::store(app).update(app, uid, |note| note.open = false);
    }
    save_place(app);
    let _ = window.hide();
    let _ = app.emit_to(window.label(), "closing", ());
    refresh_tray(app);
}

/// A closed note has nothing left to send: its window goes.
#[tauri::command]
pub fn release_note(app: AppHandle, window: WebviewWindow) {
    let Some(uid) = notes::uid_of(window.label()) else {
        return;
    };
    // A note opened again meanwhile keeps its window.
    if !settings::store(&app).get().note(uid).open {
        let _ = window.destroy();
    }
}

/// The note was deleted: its copy is set aside, its settings go, and its window with them.
#[tauri::command]
pub fn note_deleted(app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    let uid = notes::uid_of(window.label()).ok_or("this window has no note")?;
    if uid == notes::MAIN {
        return Err("the main note cannot be deleted".to_string());
    }
    forget_note(&app, uid);
    let _ = window.destroy();
    Ok(())
}

fn forget_note(app: &AppHandle, uid: &str) {
    if let Some(name) = notes::file_of(uid) {
        let _ = state::set_aside_file(app, &name);
    }
    settings::store(app).forget(app, uid);
    app.state::<notes_list::List>().remove(uid);
    refresh_tray(app);
    let _ = app.emit_to(NOTES, "list-changed-locally", ());
}

/// Deletes a note from the All notes window. A note with a window deletes itself, so that
/// its unsent text goes first.
#[tauri::command]
pub async fn delete_note(
    app: AppHandle,
    window: WebviewWindow,
    api: tauri::State<'_, Api>,
    uid: String,
) -> Result<u16, String> {
    if window.label() != NOTES {
        return Err("not allowed".to_string());
    }
    if uid == notes::MAIN || !notes::is_uid(&uid) {
        return Err("the main note cannot be deleted".to_string());
    }
    if let Some(note) = window_of(&app, &uid) {
        app.emit_to(note.label(), "delete-request", ())
            .map_err(|error| error.to_string())?;
        return Ok(0);
    }
    let result = api.delete(&uid).await?;
    if result.status == 200 {
        forget_note(&app, &uid);
    }
    Ok(result.status)
}

/// Waits for the windows of the notes to write what they have, then goes on.
#[derive(Default)]
pub struct Flush {
    waiting: Mutex<Option<Waiting>>,
}

type Then = Box<dyn FnOnce(&AppHandle) + Send>;

struct Waiting {
    labels: HashSet<String>,
    then: Option<Then>,
}

impl Flush {
    fn lock(&self) -> MutexGuard<'_, Option<Waiting>> {
        self.waiting.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn finish(app: &AppHandle) {
    let then = app
        .state::<Flush>()
        .lock()
        .take()
        .and_then(|mut waiting| waiting.then.take());
    if let Some(then) = then {
        then(app);
    }
}

/// Asks every note window to write and send what it has, and then runs `then`: when all have
/// answered, or after a few seconds.
pub fn flush_all(app: &AppHandle, then: impl FnOnce(&AppHandle) + Send + 'static) {
    let labels: HashSet<String> = note_windows(app)
        .into_iter()
        .map(|(uid, _)| notes::label_of(&uid))
        .collect();
    if labels.is_empty() {
        then(app);
        return;
    }
    *app.state::<Flush>().lock() = Some(Waiting {
        labels: labels.clone(),
        then: Some(Box::new(then)),
    });
    for label in &labels {
        let _ = app.emit_to(label.as_str(), "flush", ());
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(FLUSH_WAIT);
        finish(&app);
    });
}

/// A note window has written and sent what it could.
#[tauri::command]
pub fn flushed(app: AppHandle, window: WebviewWindow) {
    let done = {
        let flush = app.state::<Flush>();
        let mut waiting = flush.lock();
        match waiting.as_mut() {
            Some(waiting) => {
                waiting.labels.remove(window.label());
                waiting.labels.is_empty()
            }
            None => false,
        }
    };
    if done {
        finish(&app);
    }
}

pub fn request_quit(app: &AppHandle) {
    flush_all(app, |app| app.exit(0));
}

/// The connection is to another server: its notes are not these. Every note window writes
/// and closes, every copy is set aside, and the main note of the new server opens.
pub fn reset_for_new_server(app: &AppHandle) {
    flush_all(app, |app| {
        for (uid, window) in note_windows(app) {
            let _ = window.destroy();
            if let Some(name) = notes::file_of(&uid) {
                let _ = state::set_aside_file(app, &name);
            }
        }
        let store = settings::store(app);
        for uid in store.get().notes.keys() {
            if let Some(name) = notes::file_of(uid) {
                let _ = state::set_aside_file(app, &name);
            }
            store.forget(app, uid);
        }
        let _ = open_note(app, notes::MAIN);
    });
}

/// At the start: the open notes come back, and a note put away with unsent text gets a
/// hidden window, so that it is still sent. With no connection only All notes opens, on
/// the Settings page.
pub fn start(app: &AppHandle) {
    let connected = app.state::<Api>().server_url().is_ok();
    if !connected {
        open_notes_window(app, true);
        return;
    }
    let settings = settings::store(app).get();
    let mut shown = false;
    for (uid, note) in &settings.notes {
        let hidden = !note.open;
        if hidden
            && !notes_list::local_note(app, uid)
                .is_some_and(|(text, dirty)| dirty && !text.trim().is_empty())
        {
            continue;
        }
        if let Err(error) = create_note(app, uid, hidden, false, None) {
            eprintln!("could not open a note: {error}");
        } else if !hidden {
            shown = true;
        }
    }
    // Every note put away: the app still shows something, the main note.
    if !shown {
        let _ = open_note(app, notes::MAIN);
    }
    refresh_tray(app);
}

pub fn handle_event(window: &Window, event: &WindowEvent) {
    let app = window.app_handle();
    match event {
        WindowEvent::CloseRequested { api, .. } => {
            if window.label() == NOTES {
                // Closing All notes only hides it.
                api.prevent_close();
                let _ = window.hide();
            } else if notes::uid_of(window.label()).is_some() {
                // A note with a window that is not asked to go: put it away.
                api.prevent_close();
                put_away(window);
            }
        }
        WindowEvent::Focused(false) => save_place(app),
        WindowEvent::Focused(true) => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move { notes_list::poll(&app, false).await });
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_hides_notes_that_are_all_on_screen_and_pinned() {
        assert_eq!(
            tray_click_action(&[(true, false, true), (true, false, true)]),
            TrayClick::Hide
        );
    }

    #[test]
    fn a_click_shows_when_any_note_is_hidden_minimized_or_not_pinned() {
        for state in [
            [(true, false, true), (false, false, true)],
            [(true, false, true), (true, true, true)],
            [(true, false, true), (true, false, false)],
        ] {
            assert_eq!(tray_click_action(&state), TrayClick::Show, "{state:?}");
        }
    }

    #[test]
    fn a_click_with_no_note_open_shows() {
        assert_eq!(tray_click_action(&[]), TrayClick::Show);
    }
}
