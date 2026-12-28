//! Clipboard history, the Rust side (technical design 18, functional spec 16). A thread looks
//! at the clipboard's change counter and keeps the last texts copied; a global hotkey shows a small
//! window next to where the user is typing to pick one from, which is put back on the clipboard
//! and pasted.
//!
//! The history is held in memory only: never written to disk, never logged, never sent anywhere.
//! The one exception is the favorites (`favorites.rs`), the texts the owner starred, which are saved.
//! The page gets a short preview of each, and the text itself goes to the clipboard in Rust.
//! Everything is off until the owner switches it on (Settings), and switching off forgets the history.
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Monitor, PhysicalPosition,
    PhysicalSize, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Window, WindowEvent,
};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use crate::favorites::Favorites;
use crate::pasteboard::{self, Copied};
use crate::{settings, state};

/// The label of the window, and the page it shows.
pub const LABEL: &str = "clip";
/// How many texts are kept.
pub const COUNT: usize = 12;
/// The longest text kept, in bytes: a larger copy is not a thing to paste from a list.
pub const LONGEST: usize = 64 * 1024;
/// How often the clipboard's change counter is looked at.
const CHECK_EVERY: Duration = Duration::from_millis(400);
/// A window that loses the focus this soon after it was shown is not closed: the system moves
/// the focus around as the window comes up.
const SETTLE: Duration = Duration::from_millis(400);

/// The file of the favorites, in the app's data folder.
const FAVORITES_FILE: &str = "favorites.json";
/// How many rows the window shows at most; more of them scroll.
const SHOWN: usize = 8;

/// The window's size in points. The page's `clip.css` uses the same numbers.
const WIDTH: f64 = 340.0;
const ROW: f64 = 48.0;
const HEADER: f64 = 38.0;
/// The space above the first row and under the last (`--pad` twice, one on each side).
const PAD: f64 = 12.0;
/// The page's own edge, a line at the top and one at the bottom.
const EDGE: f64 = 2.0;
/// The corner radius, in points (`--radius` in clip.css).
#[cfg(target_os = "macos")]
const RADIUS: f64 = 12.0;
/// The gap kept between the window and the screen's edge, and from what it is placed beside, in points.
const MARGIN: f64 = 8.0;

/// The hotkey when the owner has not chosen one. Ctrl+Cmd+V on a Mac: Cmd+Shift+V is "Paste and
/// Match Style" in many programs, and a global hotkey would take it from all of them. On Windows
/// Win+V is the system's own history and Ctrl+Alt alone is AltGr (on many keyboards a way to type
/// a letter), so Alt+Shift+V: no Ctrl, and with the V it is not the Alt+Shift that switches the
/// keyboard layout.
pub fn default_hotkey() -> &'static str {
    if cfg!(target_os = "macos") {
        "Control+Super+KeyV"
    } else {
        "Alt+Shift+KeyV"
    }
}

/// A hotkey as written by the plugin (`Control+Super+KeyV`). One that is not a key combination,
/// or has no Ctrl, Alt or Cmd in it (a bare letter would be taken from every program), is refused.
pub fn parse_hotkey(text: &str) -> Result<Shortcut, String> {
    let shortcut: Shortcut = text
        .parse()
        .map_err(|_| "That is not a combination of keys.".to_owned())?;
    let strong = Modifiers::CONTROL | Modifiers::ALT | Modifiers::SUPER;
    if !shortcut.mods.intersects(strong) {
        return Err(if cfg!(target_os = "macos") {
            "Use Ctrl, Option or Cmd with the key.".to_owned()
        } else {
            "Use Ctrl or Alt with the key.".to_owned()
        });
    }
    Ok(shortcut)
}

/// The hotkey as the owner reads it: `Ctrl+Cmd+V` on a Mac, `Alt+Shift+V` on Windows.
pub fn label(shortcut: &Shortcut, mac: bool) -> String {
    let mods = shortcut.mods;
    let mut parts: Vec<String> = Vec::new();
    if mods.contains(Modifiers::CONTROL) {
        parts.push("Ctrl".into());
    }
    if mods.contains(Modifiers::ALT) {
        parts.push(if mac { "Option" } else { "Alt" }.into());
    }
    if mods.contains(Modifiers::SHIFT) {
        parts.push("Shift".into());
    }
    if mods.contains(Modifiers::SUPER) {
        parts.push(if mac { "Cmd" } else { "Win" }.into());
    }
    let key = format!("{:?}", shortcut.key);
    let key = key
        .strip_prefix("Key")
        .or_else(|| key.strip_prefix("Digit"))
        .unwrap_or(&key);
    parts.push(key.to_owned());
    parts.join("+")
}

/// Whether this system has clipboard history.
pub fn available() -> bool {
    cfg!(any(target_os = "macos", windows))
}

/// The hotkey in use: the owner's, or the default when none was chosen or it cannot be read.
fn current_hotkey(app: &AppHandle) -> Shortcut {
    settings::store(app)
        .get()
        .clipboard_hotkey
        .and_then(|text| parse_hotkey(&text).ok())
        .or_else(|| parse_hotkey(default_hotkey()).ok())
        .unwrap_or_else(|| Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyV))
}

/// One remembered text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub id: u64,
    pub text: String,
}

/// What the page is given for one text.
#[derive(Debug, Serialize, PartialEq, Eq)]
pub struct Row {
    pub id: u64,
    pub preview: String,
    /// Whether the text is a favorite.
    pub star: bool,
}

/// The two lists of the window.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Tab {
    History,
    Favorites,
}

/// The first lines of a text, trimmed and cut, for a row of the window.
pub fn preview(text: &str) -> String {
    const LINES: usize = 3;
    const CHARS: usize = 240;
    let lines: Vec<&str> = text.trim().lines().take(LINES).collect();
    let joined = lines.join("\n");
    let cut: String = joined.chars().take(CHARS).collect();
    if cut.len() < text.trim().len() {
        format!("{}…", cut.trim_end())
    } else {
        cut
    }
}

/// The last texts, newest first.
pub struct History {
    items: VecDeque<Item>,
    next: u64,
    capacity: usize,
}

impl History {
    pub fn new(capacity: usize) -> Self {
        History {
            items: VecDeque::new(),
            next: 1,
            capacity,
        }
    }

    /// Remembers a text as the newest. Not blank, not longer than `LONGEST`; one that is already
    /// there moves to the top, with its id. False when nothing changed.
    pub fn add(&mut self, text: &str) -> bool {
        if text.trim().is_empty() || text.len() > LONGEST {
            return false;
        }
        if self.items.front().is_some_and(|item| item.text == text) {
            return false;
        }
        let id = match self.items.iter().position(|item| item.text == text) {
            Some(at) => self.items.remove(at).map_or(0, |item| item.id),
            None => 0,
        };
        let id = if id == 0 {
            self.next += 1;
            self.next - 1
        } else {
            id
        };
        self.items.push_front(Item {
            id,
            text: text.to_owned(),
        });
        self.items.truncate(self.capacity);
        true
    }

    pub fn text(&self, id: u64) -> Option<&str> {
        self.items
            .iter()
            .find(|item| item.id == id)
            .map(|item| item.text.as_str())
    }

    /// The rows for the page; `starred` says which texts are favorites.
    pub fn rows(&self, starred: impl Fn(&str) -> bool) -> Vec<Row> {
        self.items
            .iter()
            .map(|item| Row {
                id: item.id,
                preview: preview(&item.text),
                star: starred(&item.text),
            })
            .collect()
    }

    pub fn contains(&self, text: &str) -> bool {
        self.items.iter().any(|item| item.text == text)
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }
}

/// A place on a screen: (left, top, width, height), in one unit (points on a Mac, physical
/// pixels where the pointer is the only guide).
pub type Area = (f64, f64, f64, f64);

/// Keeps a window of `size` with its top left at `at` inside `screen`, `gap` from its edges. A
/// window larger than the screen goes to the screen's top left.
fn keep_inside(at: (f64, f64), size: (f64, f64), screen: Area, gap: f64) -> (f64, f64) {
    let fit = |want: f64, start: f64, room: f64, own: f64| {
        want.min(start + room - own - gap).max(start + gap)
    };
    (
        fit(at.0, screen.0, screen.2, size.0),
        fit(at.1, screen.1, screen.3, size.1),
    )
}

/// Where the window's top left goes to stand beside `near` (the caret, a text box, or the
/// pointer, which is an area of no size): under it, left edges together; above it when there is
/// no room below; always inside `screen`.
pub fn place_near(near: Area, size: (f64, f64), screen: Area, gap: f64) -> (f64, f64) {
    let below = near.1 + near.3 + gap;
    let fits_below = below + size.1 + gap <= screen.1 + screen.3;
    let y = if fits_below {
        below
    } else {
        near.1 - gap - size.1
    };
    keep_inside((near.0, y), size, screen, gap)
}

/// Where the window's top left goes to stand in the middle of `middle`.
pub fn place_middle(middle: Area, size: (f64, f64), screen: Area, gap: f64) -> (f64, f64) {
    keep_inside(
        (
            middle.0 + (middle.2 - size.0) / 2.0,
            middle.1 + (middle.3 - size.1) / 2.0,
        ),
        size,
        screen,
        gap,
    )
}

/// How tall the window is for `rows` texts, in points: at most `SHOWN` rows (the page scrolls
/// past them), and no taller than `free`, the height there is on the screen, less a gap above and
/// below. One row always fits.
fn height_for(rows: usize, free: Option<f64>) -> f64 {
    let row = |count: usize| HEADER + ROW * count.clamp(1, SHOWN) as f64 + PAD + EDGE;
    match free {
        Some(free) => row(rows).min(free - 2.0 * MARGIN).max(row(1)),
        None => row(rows),
    }
}

/// What the window is placed by.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Spot {
    /// Beside the caret or a small text box.
    Beside(Area),
    /// In the middle of the program's window.
    Middle(Area),
}

/// Where the program that had the focus is working, in the unit of the system (points on a Mac,
/// physical pixels on Windows). The caret needs, on a Mac, the Accessibility permission; the
/// program's window does not.
fn find_spot(target: Option<pasteboard::Target>) -> Option<Spot> {
    let target = target?;
    if let Some(area) = pasteboard::focus_rect(target) {
        return Some(Spot::Beside(area));
    }
    pasteboard::window_rect(target).map(Spot::Middle)
}

/// The state, managed by the app.
pub struct Clip {
    history: Mutex<History>,
    /// Saved in `favorites.json` after each change.
    favorites: Mutex<Favorites>,
    on: AtomicBool,
    /// The change counter last looked at; -1 makes the next look read the clipboard.
    seen: AtomicI64,
    /// The change counter after the app's own write (a pick): that copy is not news.
    own: AtomicI64,
    /// The program that had the focus when the window was asked for.
    before: Mutex<Option<pasteboard::Target>>,
    /// The last program, not this app, seen with the focus (looked at with the clipboard): the one
    /// the Clipboard button of My desk gives a pick to, as My desk has the focus by then.
    last_other: Mutex<Option<pasteboard::Target>>,
    shown_at: Mutex<Option<Instant>>,
    /// When a click elsewhere last closed the window (`clip_open` looks at it).
    lost_at: Mutex<Option<Instant>>,
    /// macOS has been asked, in this run, to let the app press keys.
    asked: AtomicBool,
    /// The hotkey that is registered now.
    registered: Mutex<Option<Shortcut>>,
}

impl Default for Clip {
    fn default() -> Self {
        Clip {
            history: Mutex::new(History::new(COUNT)),
            favorites: Mutex::new(Favorites::default()),
            on: AtomicBool::new(false),
            seen: AtomicI64::new(-1),
            own: AtomicI64::new(-2),
            before: Mutex::new(None),
            last_other: Mutex::new(None),
            shown_at: Mutex::new(None),
            lost_at: Mutex::new(None),
            asked: AtomicBool::new(false),
            registered: Mutex::new(None),
        }
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Clip {
    fn history(&self) -> MutexGuard<'_, History> {
        locked(&self.history)
    }

    fn favorites(&self) -> MutexGuard<'_, Favorites> {
        locked(&self.favorites)
    }

    pub fn is_on(&self) -> bool {
        self.on.load(Ordering::Acquire)
    }
}

/// Reads the favorites saved by an earlier run. A file that cannot be read is kept aside, not
/// overwritten, and the list starts empty.
pub fn load_favorites(app: &AppHandle) {
    let Some(json) = state::saved(app, FAVORITES_FILE) else {
        return;
    };
    match Favorites::parse(&json) {
        Some(favorites) => *app.state::<Clip>().favorites() = favorites,
        None => {
            eprintln!("clipboard history: favorites.json could not be read; it is kept aside");
            let _ = state::set_aside_file(app, FAVORITES_FILE);
        }
    }
}

/// Writes the favorites, after a change. Called with the list locked, so that two changes are
/// written in the order they were made.
fn save_favorites(app: &AppHandle, favorites: &Favorites) -> Result<(), String> {
    state::write_file(app, FAVORITES_FILE, &favorites.to_json())
        .map_err(|_| "The favorites could not be saved on this computer.".to_owned())
}

/// Starts the thread that looks at the clipboard. It does nothing while the list is off.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(CHECK_EVERY);
            look(&app);
        }
    });
}

fn look(app: &AppHandle) {
    let clip = app.state::<Clip>();
    if !clip.is_on() {
        return;
    }
    if let Some(target) = pasteboard::frontmost() {
        *locked(&clip.last_other) = Some(target);
    }
    let Some(count) = pasteboard::change_count() else {
        return;
    };
    if clip.seen.swap(count, Ordering::AcqRel) == count || clip.own.load(Ordering::Acquire) == count
    {
        return;
    }
    if let Copied::Text(text) = pasteboard::read() {
        clip.history().add(&text);
    }
}

/// Switches the list on or off, and keeps the choice. Off forgets the list and gives the hotkey
/// back; on takes the hotkey, which may fail when another program has it.
pub fn switch(app: &AppHandle, on: bool) -> Result<(), String> {
    set_enabled(app, on)?;
    settings::store(app).set_clipboard_history(app, on);
    Ok(())
}

/// What `switch` does, without keeping the choice (the app's start uses it).
pub fn set_enabled(app: &AppHandle, on: bool) -> Result<(), String> {
    let clip = app.state::<Clip>();
    if on {
        if !available() {
            return Err("Clipboard history is not built for this system yet.".into());
        }
        register(app, current_hotkey(app))?;
        clip.seen.store(-1, Ordering::Release);
        clip.on.store(true, Ordering::Release);
    } else {
        clip.on.store(false, Ordering::Release);
        release(app);
        clip.history().clear();
        hide(app, Then::Nothing);
    }
    Ok(())
}

/// Takes the hotkey (and lets go of the one held before).
fn register(app: &AppHandle, shortcut: Shortcut) -> Result<(), String> {
    release(app);
    app.global_shortcut()
        .on_shortcut(shortcut, |app, _, event| {
            if event.state == ShortcutState::Pressed {
                pressed(app);
            }
        })
        .map_err(|_| {
            format!(
                "{} could not be taken: another program may use it.",
                label(&shortcut, cfg!(target_os = "macos"))
            )
        })?;
    *locked(&app.state::<Clip>().registered) = Some(shortcut);
    Ok(())
}

/// Lets go of the hotkey, when one is held.
fn release(app: &AppHandle) {
    if let Some(shortcut) = locked(&app.state::<Clip>().registered).take() {
        let _ = app.global_shortcut().unregister(shortcut);
    }
}

/// Changes the hotkey, now when the list is on. A hotkey that cannot be taken leaves the old
/// one. Returns the new one as the owner reads it.
pub fn set_hotkey(app: &AppHandle, text: &str) -> Result<String, String> {
    let shortcut = parse_hotkey(text)?;
    let clip = app.state::<Clip>();
    if clip.is_on() {
        let old = *locked(&clip.registered);
        if let Err(error) = register(app, shortcut) {
            if let Some(old) = old {
                let _ = register(app, old);
            }
            return Err(error);
        }
    }
    settings::store(app).set_clipboard_hotkey(app, Some(text.to_owned()));
    Ok(label(&shortcut, cfg!(target_os = "macos")))
}

/// Forgets the list.
pub fn clear(app: &AppHandle) {
    app.state::<Clip>().history().clear();
}

fn window_of(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(LABEL)
}

/// The hotkey: closes the window when it is open, otherwise opens it.
fn pressed(app: &AppHandle) {
    let clip = app.state::<Clip>();
    if !clip.is_on() {
        return;
    }
    if window_of(app).is_some_and(|window| window.is_visible().unwrap_or(false)) {
        hide(app, Then::Back);
        return;
    }
    // Asked now, before the window takes the focus.
    *locked(&clip.before) = pasteboard::frontmost();
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(error) = show(&app, true).await {
            eprintln!("clipboard history: the window did not open: {error}");
        }
    });
}

fn build(app: &AppHandle) -> Result<WebviewWindow, String> {
    WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("clip.html".into()))
        .title("Clipboard history")
        .inner_size(WIDTH, height_for(1, None))
        .decorations(false)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible_on_all_workspaces(true)
        .visible(false)
        .build()
        .map_err(|error| error.to_string())
        .inspect(round_corners)
}

/// A window without a frame has square corners on a Mac. The window is made clear (and so
/// without a square background), and the content is cut to the page's rounded edge; the shadow
/// follows what is drawn. All public AppKit calls, on the main thread.
#[cfg(target_os = "macos")]
pub fn round_corners(window: &WebviewWindow) {
    use objc2::msg_send;
    use objc2::runtime::{AnyClass, AnyObject};
    let own = window.clone();
    let _ = window.run_on_main_thread(move || {
        let Ok(pointer) = own.ns_window() else {
            return;
        };
        let ns_window: *mut AnyObject = pointer.cast();
        let Some(colors) = AnyClass::get(c"NSColor") else {
            return;
        };
        if ns_window.is_null() {
            return;
        }
        // SAFETY: `ns_window` is this window's own NSWindow, alive as long as `own` is, and this
        // runs on the main thread. The selectors are those of NSWindow, NSView and CALayer, with
        // the argument types they take (BOOL, id, CGFloat).
        unsafe {
            let clear: *mut AnyObject = msg_send![colors, clearColor];
            let _: () = msg_send![ns_window, setOpaque: false];
            let _: () = msg_send![ns_window, setBackgroundColor: clear];
            let _: () = msg_send![ns_window, setHasShadow: true];
            let content: *mut AnyObject = msg_send![ns_window, contentView];
            if content.is_null() {
                return;
            }
            let _: () = msg_send![content, setWantsLayer: true];
            let layer: *mut AnyObject = msg_send![content, layer];
            if !layer.is_null() {
                let _: () = msg_send![layer, setCornerRadius: RADIUS];
                let _: () = msg_send![layer, setMasksToBounds: true];
            }
            let _: () = msg_send![ns_window, invalidateShadow];
        }
    });
}

/// Windows 11 rounds the corners of a window when asked (a smaller radius than the Mac's, which
/// `clip.css` follows); Windows 10 ignores the request and the window stays square.
#[cfg(windows)]
pub fn round_corners(window: &WebviewWindow) {
    use ::windows::Win32::Graphics::Dwm::{
        DWM_WINDOW_CORNER_PREFERENCE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
        DwmSetWindowAttribute,
    };
    let Ok(hwnd) = window.hwnd() else {
        return;
    };
    let round: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND;
    // SAFETY: the window's own handle, and a value of the size the attribute takes.
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&raw const round).cast(),
            std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
        )
    };
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn round_corners(_window: &WebviewWindow) {}

/// The screen with `point` on it, as (left, top, width, height) in the unit of the system, and
/// how many of that unit make a point of the window (1 on a Mac, the screen's scale on Windows).
fn screen_of(app: &AppHandle, point: (f64, f64)) -> Option<(Area, f64)> {
    if cfg!(target_os = "macos") {
        // `xcap` counts points, as the caret and the windows are, whatever each screen's scale.
        let screen = xcap::Monitor::from_point(point.0 as i32, point.1 as i32).ok()?;
        let area = (
            f64::from(screen.x().ok()?),
            f64::from(screen.y().ok()?),
            f64::from(screen.width().ok()?),
            f64::from(screen.height().ok()?),
        );
        return Some((area, 1.0));
    }
    let screen = app.monitor_from_point(point.0, point.1).ok()??;
    Some((work_of(&screen), screen.scale_factor()))
}

/// The part of a screen a window may cover, in physical pixels: without the taskbar.
fn work_of(screen: &Monitor) -> Area {
    let work = screen.work_area();
    (
        f64::from(work.position.x),
        f64::from(work.position.y),
        f64::from(work.size.width),
        f64::from(work.size.height),
    )
}

/// The height there is on the screen the window will open on, in points. On a Mac the screen is
/// the one `xcap` gives, menu bar and Dock included, when the place is known.
fn free_height(app: &AppHandle, spot: Option<Spot>) -> Option<f64> {
    if let Some(Spot::Beside(area) | Spot::Middle(area)) = spot
        && let Some((screen, scale)) =
            screen_of(app, (area.0 + area.2 / 2.0, area.1 + area.3 / 2.0))
    {
        return Some(screen.3 / scale);
    }
    let pointer = app.cursor_position().ok()?;
    let screen = app.monitor_from_point(pointer.x, pointer.y).ok()??;
    Some(work_of(&screen).3 / screen.scale_factor())
}

/// Puts the window where `spot` says, on that screen; false when the screen is not known.
fn put_by(app: &AppHandle, window: &WebviewWindow, spot: Spot, size: (f64, f64)) -> bool {
    let (Spot::Beside(area) | Spot::Middle(area)) = spot;
    let Some((screen, scale)) = screen_of(app, (area.0 + area.2 / 2.0, area.1 + area.3 / 2.0))
    else {
        return false;
    };
    let (width, height) = (size.0 * scale, size.1 * scale);
    let gap = MARGIN * scale;
    let (x, y) = match spot {
        Spot::Beside(near) => place_near(near, (width, height), screen, gap),
        Spot::Middle(middle) => place_middle(middle, (width, height), screen, gap),
    };
    if cfg!(target_os = "macos") {
        let _ = window.set_position(LogicalPosition::new(x, y));
    } else {
        // Both in physical pixels, so that the screen's scale does not matter where the window
        // is now.
        let _ = window.set_size(PhysicalSize::new(
            width.round() as u32,
            height.round() as u32,
        ));
        let _ = window.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
    }
    true
}

/// Beside the mouse pointer, when nothing is known of where the user is typing.
fn put_by_pointer(app: &AppHandle, window: &WebviewWindow, size: (f64, f64)) {
    let Ok(pointer) = app.cursor_position() else {
        return;
    };
    let Ok(Some(screen)) = app.monitor_from_point(pointer.x, pointer.y) else {
        return;
    };
    let scale = screen.scale_factor();
    let (x, y) = place_near(
        (pointer.x, pointer.y, 0.0, 0.0),
        (size.0 * scale, size.1 * scale),
        work_of(&screen),
        MARGIN * scale,
    );
    let _ = window.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
}

/// Opens the window next to where the user is typing, on that screen, sized for the rows there
/// are. Where that is not known, or `by_program` is false, beside the pointer.
async fn show(app: &AppHandle, by_program: bool) -> Result<(), String> {
    let clip = app.state::<Clip>();
    // The same height on both tabs: the longer list decides.
    // One lock at a time: the star holds the favorites while it takes the history.
    let texts = clip.history().len();
    let favorites = clip.favorites().len();
    let rows = texts.max(favorites).max(1);
    let target = if by_program {
        *locked(&clip.before)
    } else {
        None
    };
    // The caret is asked of the other program before the window takes the focus; it may be slow.
    let spot = tauri::async_runtime::spawn_blocking(move || find_spot(target))
        .await
        .ok()
        .flatten();
    let window = match window_of(app) {
        Some(window) => window,
        None => build(app)?,
    };
    let height = height_for(rows, free_height(app, spot));
    window
        .set_size(LogicalSize::new(WIDTH, height))
        .map_err(|error| error.to_string())?;
    let size = (WIDTH, height);
    if !spot.is_some_and(|spot| put_by(app, &window, spot, size)) {
        put_by_pointer(app, &window, size);
    }
    *locked(&clip.shown_at) = Some(Instant::now());
    window.show().map_err(|error| error.to_string())?;
    let _ = window.set_focus();
    let _ = app.emit_to(LABEL, "clip-show", ());
    Ok(())
}

/// What happens to the focus when the window closes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Then {
    /// Nothing: the user clicked somewhere else.
    Nothing,
    /// The program that had the focus gets it again.
    Back,
    /// It gets it again, and the clipboard is pasted into it.
    Paste,
}

/// How long the other program is given to take the focus back, and to settle, before the keys.
const FOCUS_WITHIN: Duration = Duration::from_millis(800);
const SETTLE_AFTER_FOCUS: Duration = Duration::from_millis(80);

/// Closes the window, and sees to the focus as `then` says.
fn hide(app: &AppHandle, then: Then) {
    if let Some(window) = window_of(app) {
        let _ = window.hide();
    }
    let before = locked(&app.state::<Clip>().before).take();
    let (true, Some(target)) = (then != Then::Nothing, before) else {
        return;
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = app.run_on_main_thread(move || {
            if !pasteboard::restore(target) {
                eprintln!("clipboard history: the focus could not be given back");
            }
        });
        if then == Then::Paste {
            paste_into(&app, target).await;
        }
    });
}

/// Waits for the program to have the focus, then presses Cmd+V. Without the permission to press
/// keys the text stays on the clipboard for the user to paste, and macOS is asked once.
async fn paste_into(app: &AppHandle, target: pasteboard::Target) {
    if !pasteboard::trusted(false) {
        if !app.state::<Clip>().asked.swap(true, Ordering::AcqRel) {
            pasteboard::trusted(true);
        }
        eprintln!(
            "clipboard history: pasting needs the Accessibility permission; the text is on the clipboard"
        );
        return;
    }
    let start = Instant::now();
    while pasteboard::frontmost() != Some(target) {
        if start.elapsed() > FOCUS_WITHIN {
            eprintln!("clipboard history: the program did not take the focus; not pasted");
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    tokio::time::sleep(SETTLE_AFTER_FOCUS).await;
    pasteboard::paste();
}

/// Called for every window event: a click elsewhere closes the window.
pub fn handle_event(window: &Window, event: &WindowEvent) {
    if window.label() != LABEL || !matches!(event, WindowEvent::Focused(false)) {
        return;
    }
    let app = window.app_handle();
    let settled = locked(&app.state::<Clip>().shown_at).is_some_and(|at| at.elapsed() > SETTLE);
    if settled && window.is_visible().unwrap_or(false) {
        *locked(&app.state::<Clip>().lost_at) = Some(Instant::now());
        hide(app, Then::Nothing);
    }
}

/// For Settings: whether this system has clipboard history, whether it is on, the hotkey as the
/// owner reads it, whether a pick is pasted at once, and how many favorites are saved.
#[derive(Serialize)]
pub struct ClipState {
    pub available: bool,
    pub on: bool,
    pub hotkey: String,
    pub paste: bool,
    pub favorites: usize,
}

#[tauri::command]
pub async fn clip_state(app: AppHandle, clip: State<'_, Clip>) -> Result<ClipState, String> {
    Ok(ClipState {
        available: available(),
        on: clip.is_on(),
        hotkey: label(&current_hotkey(&app), cfg!(target_os = "macos")),
        paste: settings::store(&app).get().clipboard_paste,
        favorites: clip.favorites().len(),
    })
}

/// From Settings: switches the list on or off. Fails, and stays off, when the hotkey is taken.
#[tauri::command]
pub async fn clip_switch(app: AppHandle, on: bool) -> Result<(), String> {
    switch(&app, on)
}

/// From Settings: another hotkey (`Control+Alt+KeyH`). Gives it as the owner reads it, or the
/// reason it was refused; the old one stays then.
#[tauri::command]
pub async fn clip_set_hotkey(app: AppHandle, hotkey: String) -> Result<String, String> {
    set_hotkey(&app, &hotkey)
}

/// From Settings: whether a pick is pasted at once.
#[tauri::command]
pub async fn clip_set_paste(app: AppHandle, on: bool) {
    settings::store(&app).set_clipboard_paste(&app, on);
}

/// The rows of one tab, for the page: the history newest first, or the favorites in the order
/// they were starred.
fn rows_of(clip: &Clip, tab: Tab) -> Vec<Row> {
    match tab {
        Tab::History => {
            let favorites = clip.favorites();
            clip.history().rows(|text| favorites.contains(text))
        }
        Tab::Favorites => clip.favorites().rows(),
    }
}

#[tauri::command]
pub async fn clip_list(clip: State<'_, Clip>, tab: Tab) -> Result<Vec<Row>, String> {
    Ok(rows_of(&clip, tab))
}

/// Puts the text on the clipboard, closes the window, gives the focus back and pastes (when
/// macOS lets the app press keys). A text of the history becomes the newest; a favorite moves
/// the same text to the top of the history when it is there, and is not added when it is not.
#[tauri::command]
pub async fn clip_pick(
    app: AppHandle,
    clip: State<'_, Clip>,
    id: u64,
    tab: Tab,
) -> Result<(), String> {
    let text = match tab {
        Tab::History => clip.history().text(id).map(str::to_owned),
        Tab::Favorites => clip.favorites().text(id).map(str::to_owned),
    }
    .ok_or("that text is gone")?;
    app.clipboard()
        .write_text(text.as_str())
        .map_err(|error| error.to_string())?;
    // Our own copy is not news: it is only moved to the top.
    if let Some(count) = pasteboard::change_count() {
        clip.own.store(count, Ordering::Release);
    }
    {
        let mut history = clip.history();
        if tab == Tab::History || history.contains(&text) {
            history.add(&text);
        }
    }
    let paste = settings::store(&app).get().clipboard_paste;
    hide(&app, if paste { Then::Paste } else { Then::Back });
    Ok(())
}

/// From the Clipboard button of My desk: opens the list beside the pointer, or closes it when it is
/// open. My desk has the focus by then, so the program that had it before is the one a pick goes
/// back to (and is pasted into, as with the hotkey); with none seen, a pick only puts the text on
/// the clipboard. Refused, with the reason, while the history is off: it is switched on in
/// Settings, not from here.
#[tauri::command]
pub async fn clip_open(
    app: AppHandle,
    window: WebviewWindow,
    clip: State<'_, Clip>,
) -> Result<(), String> {
    if window.label() != crate::windows::NOTES {
        return Err("not allowed".to_string());
    }
    if !clip.is_on() {
        return Err(NOT_ON.to_string());
    }
    if window_of(&app).is_some_and(|open| open.is_visible().unwrap_or(false)) {
        hide(&app, Then::Nothing);
        return Ok(());
    }
    // On Windows the press on the button has already closed the open list, by taking the focus
    // from it: the click that follows must not open it again.
    if locked(&clip.lost_at)
        .take()
        .is_some_and(|at| at.elapsed() < SAME_CLICK)
    {
        return Ok(());
    }
    *locked(&clip.before) = *locked(&clip.last_other);
    // Beside the pointer, which is on My desk: the other program's caret is not where they look.
    show(&app, false).await
}

/// From the focus leaving the list to the click of the same press being heard, at most.
const SAME_CLICK: Duration = Duration::from_millis(400);

/// What My desk says when its Clipboard button is pressed while the history is off.
const NOT_ON: &str = "Clipboard history is off. Switch it on in Settings.";

/// The star of a row: makes its text a favorite (`on`) or not. Gives the rows of that tab as they
/// are now. Refused, with the reason, when there are 12 favorites already.
#[tauri::command]
pub async fn clip_star(
    app: AppHandle,
    clip: State<'_, Clip>,
    id: u64,
    tab: Tab,
    on: bool,
) -> Result<Vec<Row>, String> {
    {
        let mut favorites = clip.favorites();
        let changed = match (tab, on) {
            (Tab::History, true) => {
                let text = clip
                    .history()
                    .text(id)
                    .map(str::to_owned)
                    .ok_or("that text is gone")?;
                favorites.add(&text)?
            }
            (Tab::History, false) => {
                let text = clip.history().text(id).map(str::to_owned);
                text.is_some_and(|text| favorites.remove_text(&text))
            }
            (Tab::Favorites, true) => false,
            (Tab::Favorites, false) => favorites.remove(id),
        };
        if changed {
            save_favorites(&app, &favorites)?;
        }
    }
    Ok(rows_of(&clip, tab))
}

/// From Settings: forgets every favorite, and the file.
#[tauri::command]
pub async fn clip_favorites_clear(app: AppHandle, clip: State<'_, Clip>) -> Result<(), String> {
    let mut favorites = clip.favorites();
    favorites.clear();
    save_favorites(&app, &favorites)
}

/// Esc: closes the window and gives the focus back.
#[tauri::command]
pub async fn clip_close(app: AppHandle) {
    hide(&app, Then::Back);
}

/// Forgets the history (not the favorites); the page is given the empty list.
#[tauri::command]
pub async fn clip_clear(app: AppHandle) -> Result<Vec<Row>, String> {
    clear(&app);
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(history: &History) -> Vec<&str> {
        history
            .items
            .iter()
            .map(|item| item.text.as_str())
            .collect()
    }

    #[test]
    fn the_newest_text_comes_first_and_only_the_last_twelve_are_kept() {
        let mut history = History::new(COUNT);
        for number in 1..=13 {
            assert!(history.add(&number.to_string()));
        }
        assert_eq!(history.len(), 12);
        assert_eq!(texts(&history)[0], "13");
        assert_eq!(texts(&history)[11], "2");
    }

    #[test]
    fn the_window_is_no_taller_than_the_screen_has_room_for() {
        assert_eq!(height_for(1, None), 100.0);
        // Eight rows at most, header included, however many texts there are.
        assert_eq!(height_for(8, None), 436.0);
        assert_eq!(height_for(12, Some(900.0)), 436.0);
        // 1080p at 175 %, less the taskbar: the screen is the limit.
        assert_eq!(height_for(12, Some(400.0)), 384.0);
        // A screen too short for anything still shows a row.
        assert_eq!(height_for(12, Some(40.0)), 100.0);
    }

    #[test]
    fn only_the_last_ones_of_a_shorter_list_are_kept() {
        let mut history = History::new(5);
        for text in ["a", "b", "c", "d", "e", "f", "g"] {
            assert!(history.add(text));
        }
        assert_eq!(texts(&history), ["g", "f", "e", "d", "c"]);
    }

    #[test]
    fn a_text_copied_again_moves_to_the_top_and_keeps_its_id() {
        let mut history = History::new(5);
        history.add("one");
        history.add("two");
        let id = history.items[1].id;
        assert!(history.add("one"));
        assert_eq!(texts(&history), ["one", "two"]);
        assert_eq!(history.items[0].id, id);
    }

    #[test]
    fn copying_the_newest_text_again_changes_nothing() {
        let mut history = History::new(5);
        history.add("one");
        assert!(!history.add("one"));
        assert_eq!(history.len(), 1);
    }

    #[test]
    fn blank_and_very_long_texts_are_not_kept() {
        let mut history = History::new(5);
        assert!(!history.add(""));
        assert!(!history.add("  \n\t "));
        assert!(!history.add(&"x".repeat(LONGEST + 1)));
        assert!(history.add(&"x".repeat(LONGEST)));
        assert_eq!(history.len(), 1);
    }

    #[test]
    fn an_id_is_not_given_to_another_text() {
        let mut history = History::new(2);
        history.add("one");
        let gone = history.items[0].id;
        history.add("two");
        history.add("three");
        assert_eq!(history.text(gone), None);
        assert!(history.items.iter().all(|item| item.id != gone));
    }

    #[test]
    fn clearing_forgets_everything() {
        let mut history = History::new(5);
        history.add("one");
        history.clear();
        assert_eq!(history.len(), 0);
        assert!(history.rows(|_| false).is_empty());
    }

    #[test]
    fn a_row_has_a_preview_and_the_id_but_not_the_text_of_a_long_copy() {
        let mut history = History::new(5);
        history.add(&"word ".repeat(200));
        let rows = history.rows(|_| false);
        assert_eq!(rows.len(), 1);
        assert!(!rows[0].star);
        assert!(rows[0].preview.chars().count() <= 241);
        assert!(rows[0].preview.ends_with('…'));
    }

    #[test]
    fn a_preview_is_the_first_lines_trimmed() {
        assert_eq!(preview("  hello\nworld\n"), "hello\nworld");
        assert_eq!(preview("a\nb\nc\nd\ne"), "a\nb\nc…");
        assert_eq!(preview("short"), "short");
    }

    #[test]
    fn a_preview_cuts_at_a_character_not_in_the_middle_of_one() {
        let text = "é".repeat(500);
        let cut = preview(&text);
        assert_eq!(cut.chars().count(), 241);
    }

    #[test]
    fn a_hotkey_is_read_as_the_plugin_writes_it() {
        let shortcut = parse_hotkey("Control+Super+KeyV").unwrap();
        assert_eq!(shortcut.key, Code::KeyV);
        assert_eq!(shortcut.mods, Modifiers::CONTROL | Modifiers::SUPER);
        assert!(parse_hotkey(default_hotkey()).is_ok());
    }

    #[test]
    fn a_hotkey_needs_ctrl_alt_or_cmd_and_a_key() {
        assert!(parse_hotkey("KeyV").is_err());
        assert!(parse_hotkey("Shift+KeyV").is_err());
        assert!(parse_hotkey("Control+Shift").is_err());
        assert!(parse_hotkey("not a key").is_err());
        assert!(parse_hotkey("Alt+Digit1").is_ok());
        assert!(parse_hotkey("Control+F5").is_ok());
    }

    #[test]
    fn a_hotkey_is_named_for_the_system_it_is_on() {
        let shortcut = parse_hotkey("Control+Alt+Shift+Super+KeyH").unwrap();
        assert_eq!(label(&shortcut, true), "Ctrl+Option+Shift+Cmd+H");
        assert_eq!(label(&shortcut, false), "Ctrl+Alt+Shift+Win+H");
        let digit = parse_hotkey("Control+Digit7").unwrap();
        assert_eq!(label(&digit, true), "Ctrl+7");
        let function = parse_hotkey("Control+F5").unwrap();
        assert_eq!(label(&function, false), "Ctrl+F5");
    }

    const SCREEN: Area = (0.0, 0.0, 2000.0, 1200.0);
    const SIZE: (f64, f64) = (340.0, 150.0);

    #[test]
    fn the_window_opens_under_the_caret_with_their_left_edges_together() {
        let caret = (500.0, 400.0, 2.0, 18.0);
        assert_eq!(place_near(caret, SIZE, SCREEN, 8.0), (500.0, 426.0));
    }

    #[test]
    fn with_no_room_below_the_window_opens_above() {
        let caret = (500.0, 1150.0, 2.0, 18.0);
        assert_eq!(place_near(caret, SIZE, SCREEN, 8.0), (500.0, 992.0));
    }

    #[test]
    fn the_window_is_kept_inside_the_screen_sideways() {
        let caret = (1900.0, 400.0, 2.0, 18.0);
        assert_eq!(place_near(caret, SIZE, SCREEN, 8.0).0, 1652.0);
        let left = (-30.0, 400.0, 2.0, 18.0);
        assert_eq!(place_near(left, SIZE, SCREEN, 8.0).0, 8.0);
    }

    #[test]
    fn a_screen_that_does_not_start_at_zero_is_respected() {
        let right = (2000.0, -200.0, 2000.0, 1200.0);
        let caret = (2100.0, -100.0, 2.0, 18.0);
        assert_eq!(place_near(caret, SIZE, right, 8.0), (2100.0, -74.0));
        let low = (2100.0, 980.0, 2.0, 18.0);
        assert_eq!(place_near(low, SIZE, right, 8.0), (2100.0, 822.0));
    }

    #[test]
    fn the_pointer_is_an_area_of_no_size() {
        assert_eq!(
            place_near((500.0, 400.0, 0.0, 0.0), SIZE, SCREEN, 8.0),
            (500.0, 408.0)
        );
    }

    #[test]
    fn a_window_larger_than_the_screen_goes_to_its_top_left() {
        assert_eq!(
            place_near((100.0, 100.0, 0.0, 0.0), (3000.0, 2000.0), SCREEN, 8.0),
            (8.0, 8.0)
        );
    }

    #[test]
    fn the_window_stands_in_the_middle_of_the_program_window() {
        let window = (200.0, 100.0, 1000.0, 800.0);
        assert_eq!(place_middle(window, SIZE, SCREEN, 8.0), (530.0, 425.0));
        // A program window partly off the screen still gives a window on it.
        let off = (1900.0, 1100.0, 1000.0, 800.0);
        assert_eq!(place_middle(off, SIZE, SCREEN, 8.0), (1652.0, 1042.0));
    }
}
