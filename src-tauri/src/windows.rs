//! The note windows and the All notes window: creating, showing, hiding and closing them,
//! keeping their places, and quitting (technical design 15.1, 15.6).

use std::collections::HashSet;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tauri::{
    AppHandle, Emitter, LogicalPosition, Manager, PhysicalPosition, PhysicalSize, Runtime,
    WebviewUrl, WebviewWindow, WebviewWindowBuilder, Window, WindowEvent,
};
use tauri_plugin_window_state::{AppHandleExt, StateFlags};

use crate::api::Api;
use crate::notes::{self, Kind, MAX_NOTES};
use crate::notes_list::{self, List};
use crate::settings::{self, FocusSettings, View};
use crate::{clocks, color, snapping, state};

/// The window with the list of notes and the Settings.
pub const NOTES: &str = "notes";

/// How long the windows may take to write their notes before the app goes on without them.
const FLUSH_WAIT: Duration = Duration::from_secs(3);

/// A new note opens this far to the right of and below the one it was made from.
const CASCADE: f64 = 28.0;

/// The smallest a window can be made: width and height.
pub const SMALLEST: (f64, f64) = (240.0, 200.0);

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

/// The windows of the notes that are open: not those kept hidden, to send what is unsent or
/// to ring the reminders of a closed Reminder.
fn open_windows(app: &AppHandle) -> Vec<(String, WebviewWindow)> {
    let settings = settings::store(app).get();
    let mut windows = note_windows(app);
    windows.retain(|(uid, _)| settings.note(uid).open);
    windows
}

fn window_of(app: &AppHandle, uid: &str) -> Option<WebviewWindow> {
    app.get_webview_window(&notes::label_of(uid))
}

/// How tall, in points, a note window and the All notes window are made.
pub const NOTE_SIZE: (f64, f64) = (320.0, 360.0);
pub const NOTES_WINDOW_SIZE: (f64, f64) = (340.0, 360.0);
/// The room All notes leaves, at first, to the taskbar or the Dock and to the screen's side.
/// Windows counts an unseen border about this wide in a window's size, so none is added there.
const CORNER_GAP: f64 = if cfg!(windows) { 0.0 } else { 8.0 };

/// Where a window of `size` stands in the bottom right of the area at `from` that is `room`
/// wide and high, `gap` in from both edges. All in pixels.
/// Windows: puts a window at a place with a size, both in pixels, also on a screen of another
/// scale. A window that comes onto such a screen is resized by Windows, by the ratio of the two:
/// so the place first, and the size after. And both again: with the size it still had, the window
/// may have been taken to be on the screen next to the new one.
pub(crate) fn put_in_pixels(window: &WebviewWindow, (x, y, w, h): (i32, i32, u32, u32)) {
    for _ in 0..2 {
        let _ = window.set_position(PhysicalPosition::new(x, y));
        let _ = window.set_size(PhysicalSize::new(w, h));
    }
}

fn bottom_right(
    from: PhysicalPosition<i32>,
    room: PhysicalSize<u32>,
    size: PhysicalSize<u32>,
    gap: i32,
) -> PhysicalPosition<i32> {
    // A window larger than the room starts where the room does.
    let far = |start: i32, room: u32, own: u32| {
        start.saturating_add((room as i32 - own as i32 - gap).max(0))
    };
    PhysicalPosition::new(
        far(from.x, room.width, size.width),
        far(from.y, room.height, size.height),
    )
}

/// Puts a window in the bottom right of the main screen, clear of the taskbar and the Dock.
fn put_in_corner<R: Runtime>(window: &WebviewWindow<R>) {
    let (Ok(Some(screen)), Ok(size)) = (window.primary_monitor(), window.outer_size()) else {
        return;
    };
    let area = screen.work_area();
    let gap = (CORNER_GAP * screen.scale_factor()).round() as i32;
    let _ = window.set_position(bottom_right(area.position, area.size, size, gap));
}

/// A box: left, top, width, height. In pixels, except on macOS, where it is in points: there
/// the pixel position of a window and of a screen are counted with the scale of each one's own
/// screen, so only points can be compared.
type Frame = (f64, f64, f64, f64);

/// How much of a window must be on a screen for the user to reach it: the width of its header
/// buttons and its title, and the height of the header.
const REACHABLE: (f64, f64) = (120.0, 40.0);

/// The width and the height of what two boxes share (not below 0).
fn shared(a: Frame, b: Frame) -> (f64, f64) {
    let wide = (a.0 + a.2).min(b.0 + b.2) - a.0.max(b.0);
    let high = (a.1 + a.3).min(b.1 + b.3) - a.1.max(b.1);
    (wide.max(0.0), high.max(0.0))
}

/// Whether the window can be reached: at least `REACHABLE` of its top left is on some screen.
fn is_reachable(window: Frame, screens: &[Frame]) -> bool {
    screens.iter().any(|screen| {
        let (wide, high) = shared(window, *screen);
        wide >= REACHABLE.0.min(window.2) && high >= REACHABLE.1.min(window.3)
    })
}

/// Where a window belongs so that all of it is on one screen: the free area of the screen it
/// shares the most with, as near as it was, and no bigger than the area. `None` when it is not
/// reachable on any screen.
fn fit_in(window: Frame, areas: &[Frame]) -> Option<Frame> {
    if !is_reachable(window, areas) {
        return None;
    }
    let area = areas.iter().copied().max_by(|a, b| {
        let (a, b) = (shared(window, *a), shared(window, *b));
        (a.0 * a.1).total_cmp(&(b.0 * b.1))
    })?;
    let (wide, high) = (window.2.min(area.2), window.3.min(area.3));
    Some((
        window.0.max(area.0).min(area.0 + area.2 - wide),
        window.1.max(area.1).min(area.1 + area.3 - high),
        wide,
        high,
    ))
}

/// The part of a window that can be seen. Windows counts a border that cannot be seen in the
/// outer box of a window without a frame, `side` wide at the left, the right and the bottom: a
/// window snapped to an edge reaches past it by that much and has to stay there. A Mac has none.
fn seen(outer: Frame, side: f64) -> Frame {
    (
        outer.0 + side,
        outer.1,
        outer.2 - 2.0 * side,
        outer.3 - side,
    )
}

/// A saved size can be far under the smallest a window may be (the window-state plugin gives
/// pixels back at the scale of another screen, and sets a size without looking at the least one),
/// so a window came back 144 points wide with its buttons cut off. It is made as big as the
/// least.
fn make_big_enough<R: Runtime>(window: &WebviewWindow<R>) {
    let (Ok(scale), Ok(inner)) = (window.scale_factor(), window.inner_size()) else {
        return;
    };
    let least = (
        (SMALLEST.0 * scale).ceil() as u32,
        (SMALLEST.1 * scale).ceil() as u32,
    );
    if inner.width < least.0 || inner.height < least.1 {
        let _ = window.set_size(PhysicalSize::new(
            inner.width.max(least.0),
            inner.height.max(least.1),
        ));
    }
}

/// A window can be seen and reached only if it is on a screen. A saved place can be on none (a
/// screen taken away or arranged again), or half below the bottom edge (a window saved on a
/// screen of another scale): the window goes to the bottom right of the main screen when no
/// part of it can be reached, and is moved, and made smaller if need be, to lie wholly on the
/// screen it is on otherwise.
fn keep_on_screen<R: Runtime>(window: &WebviewWindow<R>) {
    make_big_enough(window);
    let (Ok(scale), Ok(at), Ok(size), Ok(inner), Ok(monitors)) = (
        window.scale_factor(),
        window.outer_position(),
        window.outer_size(),
        window.inner_size(),
        window.available_monitors(),
    ) else {
        return;
    };
    let unit = |scale: f64| {
        if cfg!(target_os = "macos") {
            scale
        } else {
            1.0
        }
    };
    let own = unit(scale);
    let side = f64::from(size.width.saturating_sub(inner.width)) / 2.0 / own;
    let outer: Frame = (
        f64::from(at.x) / own,
        f64::from(at.y) / own,
        f64::from(size.width) / own,
        f64::from(size.height) / own,
    );
    let frame = seen(outer, side);
    let areas: Vec<Frame> = monitors
        .iter()
        .map(|screen| {
            let (area, unit) = (screen.work_area(), unit(screen.scale_factor()));
            (
                f64::from(area.position.x) / unit,
                f64::from(area.position.y) / unit,
                f64::from(area.size.width) / unit,
                f64::from(area.size.height) / unit,
            )
        })
        .collect();
    if areas.is_empty() {
        return;
    }
    let Some(fit) = fit_in(frame, &areas) else {
        put_in_corner(window);
        return;
    };
    let near = |a: f64, b: f64| (a - b).abs() < 0.5;
    if !near(fit.2, frame.2) || !near(fit.3, frame.3) {
        // The size set is the inner one.
        let under = f64::from(size.height.saturating_sub(inner.height)) / own - side;
        let _ = window.set_size(PhysicalSize::new(
            (fit.2 * own).round() as u32,
            ((fit.3 - under) * own).round() as u32,
        ));
    }
    if !near(fit.0, frame.0) || !near(fit.1, frame.1) {
        let _ = window.set_position(PhysicalPosition::new(
            ((fit.0 - side) * own).round() as i32,
            (fit.1 * own).round() as i32,
        ));
    }
}

/// Where the top edge of a window belongs once it has been resized from `made` to `now` points
/// tall around its bottom-left corner: back where it was before the resize.
// Used on macOS only; built everywhere so its test runs everywhere.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn top_before_resize(top: f64, made: f64, now: f64) -> f64 {
    top - (made - now)
}

/// The window-state plugin puts a window at its saved place and then gives it its saved size.
/// On macOS a size change keeps the window's bottom edge where it is, so a window whose saved
/// height is not the one it was made with ended up that far below (or above) its saved place,
/// and a little further at every start. This puts the top edge back. Call it right after the
/// window is built, which is where the plugin has done its part. Windows keeps the top edge, so
/// nothing is done there.
fn keep_top_edge<R: Runtime>(window: &WebviewWindow<R>, made: f64) {
    #[cfg(target_os = "macos")]
    {
        let (Ok(scale), Ok(size), Ok(at)) = (
            window.scale_factor(),
            window.outer_size(),
            window.outer_position(),
        ) else {
            return;
        };
        let now = f64::from(size.height) / scale;
        if (made - now).abs() < 0.5 {
            return;
        }
        let at = at.to_logical::<f64>(scale);
        let _ = window.set_position(LogicalPosition::new(
            at.x,
            top_before_resize(at.y, made, now),
        ));
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (window, made);
}

pub fn save_place(app: &AppHandle) {
    // The plugin writes only on a clean exit, so a crash or a shutdown would lose the places.
    if let Err(error) = app.save_window_state(REMEMBERED) {
        eprintln!("could not save the window places: {error}");
    }
    // On a Mac the plugin's pixels do not survive screens of two scales: see `places`.
    crate::places::save(app);
}

/// Shows a window's settings: colour, pin, and the text size, at once.
pub fn apply_view(app: &AppHandle, uid: &str, view: &View) {
    let Some(window) = window_of(app, uid) else {
        return;
    };
    let _ = window.set_always_on_top(view.pinned || clocks::running(app, uid));
    let _ = window.set_background_color(Some(color::paper(&view.color, view.kind)));
    let _ = app.emit_to(window.label(), "note-state", view);
}

/// A window is on top when its note is pinned or its clock is running. Only the pin is saved.
pub fn keep_on_top(app: &AppHandle, uid: &str) {
    if let Some(window) = window_of(app, uid) {
        let pinned = settings::store(app).get().note(uid).pinned;
        let _ = window.set_always_on_top(pinned || clocks::running(app, uid));
    }
}

/// The window's own settings, for the page to draw itself.
#[tauri::command]
pub fn note_state(window: WebviewWindow) -> Result<View, String> {
    let app = window.app_handle();
    let uid = notes::uid_of(window.label()).ok_or("this window has no note")?;
    let mut view = settings::store(app).get().view(uid);
    view.kind = notes_list::kind_of(app, uid);
    Ok(view)
}

/// Whether this window's menu has Delete. Asked each time the menu opens, as the row of the
/// Focus or of the Reminders can pass to another note.
#[tauri::command]
pub fn delete_offered(window: WebviewWindow) -> Result<bool, String> {
    let app = window.app_handle();
    let uid = notes::uid_of(window.label()).ok_or("this window has no note")?;
    let row = notes_list::home(app, notes_list::kind_of(app, uid));
    Ok(!notes::is_kept(uid, row.as_deref()))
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
        .min_inner_size(SMALLEST.0, SMALLEST.1)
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
    let mut view = settings::store(app).get().view(uid);
    view.kind = notes_list::kind_of(app, uid);
    // The page reads this before its first paint, so it never shows the wrong colour or paper.
    let start = serde_json::json!({ "color": view.color, "kind": view.kind, "isNew": is_new });
    let mut window = builder(app, &notes::label_of(uid), "index.html")
        .title(match view.kind {
            Kind::Note => "New note",
            Kind::Focus => "Focus",
            Kind::Reminder => "Reminders",
        })
        .inner_size(NOTE_SIZE.0, NOTE_SIZE.1)
        .always_on_top(view.pinned)
        .background_color(color::paper(&view.color, view.kind))
        .initialization_script(format!("window.__DESKNOTES__ = {start};"));
    if let Some(at) = at {
        window = window.position(at.x, at.y);
    }
    let window = window.build().map_err(|error| error.to_string())?;
    keep_top_edge(&window, NOTE_SIZE.1);
    crate::places::restore(app, &window);
    keep_on_screen(&window);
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
    let listed = notes_list::listed_kind(app, uid);
    settings::store(app).update(app, uid, |note| {
        note.open = true;
        // A note opened here for the first time takes what Andy says it is.
        if let Some(kind) = listed {
            note.kind = kind;
        }
    });
    if let Some(window) = window_of(app, uid) {
        keep_on_screen(&window);
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        let _ = app.emit_to(window.label(), "opened", ());
    } else {
        create_note(app, uid, false, false, None)?;
    }
    list_changed(app);
    Ok(())
}

/// All notes draws itself again.
pub fn list_changed(app: &AppHandle) {
    let _ = app.emit_to(NOTES, "list-changed-locally", ());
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

/// True with as many notes as Andy takes.
pub fn is_full(app: &AppHandle) -> bool {
    live_notes(app) >= MAX_NOTES
}

/// Where a note made now opens: beside the note in use, if there is one.
fn beside(app: &AppHandle) -> Option<LogicalPosition<f64>> {
    note_windows(app)
        .into_iter()
        .find(|(_, window)| window.is_focused().unwrap_or(false))
        .and_then(|(_, window)| {
            let scale = window.scale_factor().ok()?;
            let place: PhysicalPosition<i32> = window.outer_position().ok()?;
            Some(LogicalPosition::new(
                f64::from(place.x) / scale + CASCADE,
                f64::from(place.y) / scale + CASCADE,
            ))
        })
}

/// Makes the window of a note that is not on Andy's list, as one made here. Nothing is sent
/// until something is typed.
fn make_note(app: &AppHandle, uid: &str, kind: Kind) -> Result<(), String> {
    let at = beside(app);
    settings::store(app).update(app, uid, |note| {
        note.open = true;
        note.kind = kind;
    });
    create_note(app, uid, false, true, at)?;
    list_changed(app);
    Ok(())
}

/// Makes a Note. A Focus and the Reminders are not made like this: there is one of each.
pub fn new_note(app: &AppHandle) -> Result<String, String> {
    if is_full(app) {
        return Err(format!("{MAX_NOTES} notes already"));
    }
    let uid = notes::new_uid();
    make_note(app, &uid, Kind::Note)?;
    Ok(uid)
}

/// Opens the Focus, or the Reminders, making it the first time (functional spec 18.3).
pub fn open_list(app: &AppHandle, kind: Kind) -> Result<(), String> {
    let uid = notes_list::home(app, kind).ok_or("not a list")?;
    if notes_list::listed_kind(app, &uid).is_some() || window_of(app, &uid).is_some() {
        return open_note(app, &uid);
    }
    // One with a copy here has its place among the 20 already, or Andy takes it back above it.
    if notes_list::local_note(app, &uid).is_none() && is_full(app) {
        return Err(format!("{MAX_NOTES} notes already"));
    }
    make_note(app, &uid, kind)
}

// A command that makes a window is async: on Windows a synchronous one waits for the window on
// the very thread that has to make it, and the new window never loads.
#[tauri::command]
pub async fn new_note_command(app: AppHandle) -> Result<String, String> {
    new_note(&app)
}

/// From a row of My desk.
#[tauri::command]
pub async fn open_list_command(
    app: AppHandle,
    window: WebviewWindow,
    kind: String,
) -> Result<(), String> {
    if window.label() != NOTES {
        return Err("not allowed".to_string());
    }
    open_list(&app, Kind::named(Some(&kind)))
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

/// Brings the All notes window forward. A new one opens on the Settings page when asked,
/// as at a start with no connection.
pub fn open_notes_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(NOTES) {
        keep_on_screen(&window);
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    let created = builder(app, NOTES, "notes.html")
        .title("Desktop Toolkit")
        .inner_size(NOTES_WINDOW_SIZE.0, NOTES_WINDOW_SIZE.1)
        .always_on_top(true)
        .build();
    match created {
        Ok(window) => {
            keep_top_edge(&window, NOTES_WINDOW_SIZE.1);
            crate::places::restore(app, &window);
            if settings::store(app).first_placement(app) {
                put_in_corner(&window);
                save_place(app);
            } else {
                keep_on_screen(&window);
            }
            let _ = window.show();
            let _ = window.set_focus();
        }
        Err(error) => eprintln!("could not open the All notes window: {error}"),
    }
}

#[tauri::command]
pub async fn open_all_notes(app: AppHandle) {
    open_notes_window(&app);
}

/// The tray's **Show all**: the notes put away with **Hide** open again, then every open one is
/// shown. One that was deleted, or left blank and never kept, stays away.
pub fn show_all_with_hidden(app: &AppHandle) {
    let listed = app.state::<List>().entries();
    let hidden: Vec<String> = settings::store(app)
        .get()
        .notes
        .iter()
        .filter(|(_, note)| note.hidden && !note.open)
        .map(|(uid, _)| uid.clone())
        .filter(|uid| {
            listed.iter().any(|entry| &entry.uid == uid)
                || notes_list::local_note(app, uid).is_some_and(|(text, _)| !text.trim().is_empty())
        })
        .collect();
    for uid in hidden {
        if let Err(error) = open_note(app, &uid) {
            eprintln!("could not open a hidden note again: {error}");
        }
    }
    show_all(app);
}

/// Shows every open note, brings it forward, and gives it the focus one at a time.
pub fn show_all(app: &AppHandle) {
    let open = open_windows(app);
    if open.is_empty() {
        let _ = open_note(app, notes::MAIN);
        return;
    }
    for (_, window) in open {
        keep_on_screen(&window);
        let _ = window.unminimize();
        let _ = window.show();
        // `show` does not raise a window that is already visible, so an unpinned note under
        // other windows stayed there.
        let _ = window.set_focus();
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
    let state: Vec<(bool, bool, bool)> = open_windows(app)
        .iter()
        .map(|(uid, window)| {
            (
                window.is_visible().unwrap_or(false),
                window.is_minimized().unwrap_or(false),
                settings.note(uid).pinned || clocks::running(app, uid),
            )
        })
        .collect();
    match tray_click_action(&state) {
        TrayClick::Show => show_all(app),
        TrayClick::Hide => hide_all(app),
    }
}

#[tauri::command]
pub fn set_pinned(app: AppHandle, window: WebviewWindow, pinned: bool) -> Result<(), String> {
    let uid = notes::uid_of(window.label()).ok_or("this window has no note")?;
    let view = settings::store(&app).update(&app, uid, |note| note.pinned = pinned);
    apply_view(&app, uid, &view);
    Ok(())
}

/// A reminder is due: the window of a closed note opens, comes out of a minimise, and comes in
/// front of the others. It does not ask for the keyboard (the system may give it to a window
/// that was minimised). It stays above the others for a moment so that it can pass the ones that
/// are on top, then goes back to where it belongs (on top only when pinned or its clock runs).
/// With "Come to the front" off, a window that is there stays where it is, and one that was
/// closed opens behind the others.
#[tauri::command]
pub fn bring_forward(app: AppHandle, window: WebviewWindow) -> Result<(), String> {
    let uid = notes::uid_of(window.label())
        .ok_or("this window has no note")?
        .to_owned();
    let settings = settings::store(&app).get();
    let there = window.is_visible().unwrap_or(false) && !window.is_minimized().unwrap_or(false);
    if !settings.note(&uid).open {
        // A note never opened here has no settings yet: its kind goes in with them.
        let kind = notes_list::kind_of(&app, &uid);
        settings::store(&app).update(&app, &uid, |note| {
            note.open = true;
            note.kind = kind;
        });
        let _ = app.emit_to(window.label(), "opened", ());
        list_changed(&app);
    }
    if !settings.reminders_front {
        if !there {
            let _ = window.unminimize();
            let _ = window.show();
            // To the back and free again: it can be raised like any other.
            let _ = window.set_always_on_bottom(true);
            let _ = window.set_always_on_bottom(false);
            keep_on_top(&app, &uid);
        }
        return Ok(());
    }
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_always_on_top(true);
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(1500)).await;
        keep_on_top(&app, &uid);
    });
    Ok(())
}

#[tauri::command]
pub fn set_color(app: AppHandle, window: WebviewWindow, color: String) -> Result<(), String> {
    let uid = notes::uid_of(window.label()).ok_or("this window has no note")?;
    if !color::is_known(&color) {
        return Err("not a colour of this version".to_string());
    }
    let view = notes_list::picked(&app, uid, &color);
    apply_view(&app, uid, &view);
    // Its card, or its row, in My desk has the colour too.
    list_changed(&app);
    Ok(())
}

#[tauri::command]
pub fn set_font_size(app: AppHandle, size: i64) {
    let size = settings::store(&app).set_font_size(&app, size);
    let _ = app.emit("font-size", size);
}

#[tauri::command]
pub fn focus_settings(app: AppHandle) -> FocusSettings {
    settings::store(&app).get().focus
}

/// From the Settings page. Every window with a Focus takes the new values at once.
#[tauri::command]
pub fn set_focus_settings(app: AppHandle, focus: FocusSettings) -> Result<(), String> {
    settings::store(&app).set_focus(&app, focus)?;
    let _ = app.emit("focus-settings", focus);
    Ok(())
}

#[tauri::command]
pub fn reminders_front(app: AppHandle) -> bool {
    settings::store(&app).get().reminders_front
}

/// From the Settings page.
#[tauri::command]
pub fn set_reminders_front(app: AppHandle, on: bool) {
    settings::store(&app).set_reminders_front(&app, on);
}

/// The window's note was put away: it is hidden now, and destroyed once nothing is unsent.
fn put_away(window: &Window) {
    let app = window.app_handle();
    if let Some(uid) = notes::uid_of(window.label()) {
        settings::store(app).update(app, uid, |note| {
            note.open = false;
            note.hidden = true;
        });
        clocks::pause(app, Some(uid));
        list_changed(app);
    }
    save_place(app);
    let _ = window.hide();
    let _ = app.emit_to(window.label(), "closing", ());
}

/// A closed note has nothing left to send: its window goes, unless it is a Reminder's, which
/// stays hidden to ring.

#[tauri::command]
pub fn release_note(app: AppHandle, window: WebviewWindow) {
    let Some(uid) = notes::uid_of(window.label()) else {
        return;
    };
    // A note opened again meanwhile keeps its window.
    let rings = notes_list::kind_of(&app, uid) == Kind::Reminder;
    if !rings && !settings::store(&app).get().note(uid).open {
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
    clocks::forget(app, uid);
    app.state::<notes_list::List>().remove(uid);
    list_changed(app);
}

/// "Accepted": the note's own window will delete it. Also in `deleteProblem` (src/reply.ts).
const HANDED_OVER: u16 = 202;

/// Deletes a note from the All notes window. A note with a window deletes itself, so that
/// its unsent text goes first: that answers `HANDED_OVER`, else it is the server's status,
/// 0 with no answer.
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
    if uid == notes::MAIN || notes::is_fixed(&uid) || !notes::is_uid(&uid) {
        return Err("this note cannot be deleted".to_string());
    }
    if let Some(note) = window_of(&app, &uid) {
        app.emit_to(note.label(), "delete-request", ())
            .map_err(|error| error.to_string())?;
        return Ok(HANDED_OVER);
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
    clocks::pause(app, None);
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
            clocks::forget(app, uid);
        }
        let _ = open_note(app, notes::MAIN);
    });
}

/// At the start: All notes opens, then the open notes come back, and the list's rounds begin.
pub fn start(app: &AppHandle) {
    // All notes first: it is there while the keychain is read, and a note ends up with the
    // keyboard.
    open_notes_window(app);
    let app = app.clone();
    // macOS asks the owner before it gives the token, and the read lasts until the answer. On
    // the main thread no window would be drawn until then.
    tauri::async_runtime::spawn_blocking(move || {
        // With no connection only All notes is open, and it shows the Settings page itself.
        if app.state::<Api>().server_url().is_ok() {
            open_kept_notes(&app);
            keep_reminders(&app);
        }
        notes_list::start(&app);
    });
}

/// Every Reminder that is closed gets a hidden window, so that it rings (functional spec
/// 17.6), also one never opened on this computer. Called at the start and after each round of
/// the list, which may bring a new one.
pub fn keep_reminders(app: &AppHandle) {
    let settings = settings::store(app).get();
    let listed = app.state::<List>().entries();
    let uids = listed
        .iter()
        .map(|entry| &entry.uid)
        .chain(settings.notes.keys())
        .filter(|uid| notes_list::kind_of(app, uid) == Kind::Reminder)
        // One only in the settings, with no text here, has nothing to ring: thrown away, or
        // the Reminders after it was deleted elsewhere.
        .filter(|uid| {
            listed.iter().any(|entry| &entry.uid == *uid)
                || notes_list::local_note(app, uid).is_some_and(|(text, _)| !text.trim().is_empty())
        });
    for uid in uids {
        if window_of(app, uid).is_some() {
            continue;
        }
        let open = settings.note(uid).open && settings.notes.contains_key(uid);
        if open {
            // It comes back with the other open notes.
            continue;
        }
        if let Err(error) = create_note(app, uid, true, false, None) {
            eprintln!("could not keep a reminder's window: {error}");
        }
    }
}

/// The open notes come back, and a note put away with unsent text gets a hidden window, so
/// that it is still sent.
fn open_kept_notes(app: &AppHandle) {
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
        // Opened meanwhile, from All notes or the tray.
        if window_of(app, uid).is_some() {
            shown |= !hidden;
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
}

pub fn handle_event(window: &Window, event: &WindowEvent) {
    // The tray menu is not a window of the app's work: opening it is not coming back to it.
    if window.label() == crate::tray_menu::LABEL {
        crate::tray_menu::handle_event(window, event);
        return;
    }
    let app = window.app_handle();
    crate::restore::handle_event(window, event);
    crate::capture::handle_event(window, event);
    crate::shot::handle_event(window, event);
    crate::rec::handle_event(window, event);
    crate::clip::handle_event(window, event);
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
            // Andy is told with the next request (spec 13.9).
            app.state::<Api>().caller().activated();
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
    fn all_notes_stands_in_the_bottom_right_of_the_free_area() {
        let at = |from: (i32, i32), room: (u32, u32), size: (u32, u32)| {
            let at = bottom_right(from.into(), room.into(), size.into(), 8);
            (at.x, at.y)
        };
        // A 1920 by 1080 screen with a taskbar of 48 at the bottom.
        assert_eq!(at((0, 0), (1920, 1032), (340, 420)), (1572, 604));
        // The main screen need not start at the top left, as with a taskbar there.
        assert_eq!(at((62, 0), (1858, 1080), (340, 420)), (1572, 652));
        // Too small a screen keeps the window's top left on it.
        assert_eq!(at((0, 25), (300, 300), (340, 420)), (0, 25));
    }

    #[test]
    fn a_window_on_no_screen_is_not_reachable() {
        // The main screen in points, the other two beside it.
        let screens = [
            (0.0, 0.0, 1512.0, 982.0),
            (1512.0, 0.0, 1920.0, 1080.0),
            (-1920.0, 0.0, 1920.0, 1080.0),
        ];
        let one = [(0.0, 0.0, 1920.0, 1080.0)];
        // Wholly on a screen, or only its top left corner on one.
        assert!(is_reachable((100.0, 100.0, 340.0, 360.0), &screens));
        assert!(is_reachable((1800.0, 1000.0, 340.0, 360.0), &screens));
        // Below every screen, as a screen taken away leaves it.
        assert!(!is_reachable((2476.0, 1284.0, 552.0, 498.0), &screens));
        // Only a sliver of the header on a screen: not reachable.
        assert!(!is_reachable((100.0, 1060.0, 340.0, 360.0), &one));
        assert!(!is_reachable((-300.0, 100.0, 340.0, 360.0), &one));
        // No screens known: nothing is claimed here (the caller does not ask).
        assert!(!is_reachable((0.0, 0.0, 340.0, 360.0), &[]));
    }

    #[test]
    fn a_window_snapped_to_an_edge_stays_there_despite_its_unseen_border() {
        let areas = [(0.0, 0.0, 2560.0, 1528.0)];
        // Flush left, right and bottom: the outer box reaches 11 past the edge.
        for outer in [
            (-11.0, 300.0, 502.0, 553.0),
            (2069.0, 300.0, 502.0, 553.0),
            (600.0, 986.0, 502.0, 553.0),
        ] {
            let window = seen(outer, 11.0);
            assert_eq!(fit_in(window, &areas), Some(window));
        }
        // No border, as on a Mac: the window is its outer box.
        let outer = (100.0, 100.0, 340.0, 360.0);
        assert_eq!(seen(outer, 0.0), outer);
    }

    #[test]
    fn a_window_part_below_the_screen_is_moved_up_and_one_too_big_is_made_smaller() {
        let areas = [(1512.0, 0.0, 1920.0, 1055.0)];
        // Wholly on the screen: left as it is.
        let inside = (1600.0, 100.0, 340.0, 360.0);
        assert_eq!(fit_in(inside, &areas), Some(inside));
        // Only its header on the screen: moved up until all of it shows.
        assert_eq!(
            fit_in((2246.0, 954.0, 596.0, 682.0), &areas),
            Some((2246.0, 373.0, 596.0, 682.0))
        );
        // Over the right edge: moved left.
        assert_eq!(
            fit_in((3300.0, 100.0, 340.0, 360.0), &areas),
            Some((3092.0, 100.0, 340.0, 360.0))
        );
        // Taller than the screen: made smaller, from the top of the area.
        assert_eq!(
            fit_in((1600.0, 300.0, 340.0, 2000.0), &areas),
            Some((1600.0, 0.0, 340.0, 1055.0))
        );
        // On no screen: nothing is said, the caller puts it in the corner.
        assert_eq!(fit_in((2206.0, 1154.0, 622.0, 494.0), &areas), None);
        // On two screens: the one it shares more with.
        let two = [(0.0, 0.0, 1512.0, 982.0), (1512.0, 0.0, 1920.0, 1080.0)];
        assert_eq!(
            fit_in((1400.0, 900.0, 400.0, 300.0), &two),
            Some((1512.0, 780.0, 400.0, 300.0))
        );
    }

    #[test]
    fn the_top_edge_goes_back_where_a_resize_around_the_bottom_moved_it() {
        // Made 360 tall, saved 200 tall at a top of 220: the resize left the top at 380.
        assert_eq!(top_before_resize(380.0, 360.0, 200.0), 220.0);
        // Saved taller than made: the resize lifted the top.
        assert_eq!(top_before_resize(100.0, 360.0, 500.0), 240.0);
        // The same height: nothing moved.
        assert_eq!(top_before_resize(220.0, 360.0, 360.0), 220.0);
    }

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
