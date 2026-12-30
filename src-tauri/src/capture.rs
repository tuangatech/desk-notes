//! Screen capture, the Rust side (technical design 17, functional spec 15). `start_capture`
//! checks the macOS permission, takes a still picture of every screen, and opens a picker window
//! on each; a picker sends back the area the user chose on its screen, which is cropped and
//! handed to the editor window (`shot.rs`).
//!
//! The picture is kept in memory in `Shots` and nowhere else: never on disk, never in a log,
//! never sent anywhere. Only the area the user chooses is kept.
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tauri::ipc::Response;
use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Manager, State, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, Window, WindowEvent,
};
use xcap::Monitor;
use xcap::image::{RgbaImage, imageops};

use crate::shot;
use crate::windows::{open_notes_window, put_in_pixels};

/// The smallest area worth keeping, in pixels on each side: a smaller drag is a cancel.
pub const SMALLEST: u32 = 8;

/// A picker window's label starts with this: `capture-0`, `capture-1`, one for each screen.
pub const PICKER_PREFIX: &str = "capture-";
/// How long a picker may be without the focus before the capture is given up: the focus goes from
/// one picker to another when a click is made on another screen.
const FOCUS_GRACE: Duration = Duration::from_millis(250);
/// How often the picker under the pointer is looked for (a Mac).
#[cfg(target_os = "macos")]
const FOLLOW_EVERY: Duration = Duration::from_millis(40);
/// How long All notes is given to leave the screen before it is photographed.
const HIDE_WAIT: Duration = Duration::from_millis(250);
/// How long the picker page has to show itself before it is given up on.
const SHOW_WITHIN: Duration = Duration::from_secs(5);

/// macOS shows other apps' windows only with the Screen Recording permission, and without it
/// still "succeeds" with a picture of one colour (technical design 17.1). So the permission is
/// asked about first, always. Windows has no such step.
#[cfg(target_os = "macos")]
pub(crate) mod access {
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGPreflightScreenCaptureAccess() -> bool;
        fn CGRequestScreenCaptureAccess() -> bool;
    }

    pub fn allowed() -> bool {
        unsafe { CGPreflightScreenCaptureAccess() }
    }

    /// Shows macOS's question the first time; later it only returns false. An answer counts
    /// only for a new process: macOS offers to quit and reopen the app.
    pub fn ask() {
        unsafe { CGRequestScreenCaptureAccess() };
    }
}

#[cfg(not(target_os = "macos"))]
pub(crate) mod access {
    pub fn allowed() -> bool {
        true
    }

    pub fn ask() {}
}

/// The mouse pointer is hidden while the picture is taken: the system draws it into the picture
/// (an orange arrow stayed in it for the owner), and it would be a second one under the picker's
/// own. Shown again when this goes out of scope, on every way out.
#[cfg(target_os = "macos")]
mod pointer {
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGMainDisplayID() -> u32;
        fn CGDisplayHideCursor(display: u32) -> i32;
        fn CGDisplayShowCursor(display: u32) -> i32;
    }

    pub struct Hidden;

    impl Hidden {
        pub fn new() -> Self {
            unsafe { CGDisplayHideCursor(CGMainDisplayID()) };
            Hidden
        }
    }

    impl Drop for Hidden {
        fn drop(&mut self) {
            unsafe { CGDisplayShowCursor(CGMainDisplayID()) };
        }
    }
}

/// Where the pointer is, and whether the left button is down, in the points of `xcap`.
#[cfg(target_os = "macos")]
mod cursor {
    use std::ffi::c_void;

    #[repr(C)]
    struct Point {
        x: f64,
        y: f64,
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventCreate(source: *const c_void) -> *mut c_void;
        fn CGEventGetLocation(event: *const c_void) -> Point;
        fn CGEventSourceButtonState(state: i32, button: u32) -> bool;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(object: *mut c_void);
    }

    pub fn location() -> Option<(i32, i32)> {
        // SAFETY: a null source is allowed; the event is ours and released once.
        unsafe {
            let event = CGEventCreate(std::ptr::null());
            if event.is_null() {
                return None;
            }
            let at = CGEventGetLocation(event);
            CFRelease(event);
            Some((at.x.floor() as i32, at.y.floor() as i32))
        }
    }

    pub fn button_down() -> bool {
        // 0: the combined state of the session; 0: the left button.
        unsafe { CGEventSourceButtonState(0, 0) }
    }
}

/// Windows leaves the pointer out of a picture of the screen already.
#[cfg(not(target_os = "macos"))]
mod pointer {
    pub struct Hidden;

    impl Hidden {
        pub fn new() -> Self {
            Hidden
        }
    }
}

/// One screen's picture, as taken.
pub struct Frozen {
    pub image: RgbaImage,
    /// The screen's place and size, in the unit of `xcap`: points on macOS, pixels on Windows.
    pub screen: (i32, i32, u32, u32),
    /// Pixels of the picture for each point (Mac) or each logical pixel (Windows) of the screen.
    pub scale: f64,
}

/// What `Shots` keeps for one capture.
pub enum Shot {
    /// The whole screen, while the area is being chosen.
    Frozen(Frozen),
    /// The chosen area only; the whole screen is dropped by then.
    Chosen(RgbaImage),
}

/// The pictures of the captures in progress, by number. Held in memory only.
#[derive(Default)]
pub struct Shots {
    next: AtomicU64,
    map: Mutex<HashMap<u64, Shot>>,
    /// A capture is starting or its picker is open: another is not started meanwhile.
    busy: AtomicBool,
    /// The picker windows, by label, and the picture each is showing.
    pickers: Mutex<Vec<(String, u64)>>,
    /// The picker that has the focus, by the focus events. On Windows a window with a web view
    /// says it has no focus while the view has the keyboard, so the window cannot be asked.
    focused: Mutex<Option<String>>,
}

impl Shots {
    fn map(&self) -> MutexGuard<'_, HashMap<u64, Shot>> {
        self.map.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keeps a picture and gives it a number (from 1).
    pub fn insert(&self, shot: Shot) -> u64 {
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        self.map().insert(id, shot);
        id
    }

    /// Replaces what is kept under `id`; false when there is nothing under it any more.
    #[cfg(test)]
    pub fn replace(&self, id: u64, shot: Shot) -> bool {
        match self.map().get_mut(&id) {
            Some(slot) => {
                *slot = shot;
                true
            }
            None => false,
        }
    }

    /// Takes the picture out.
    pub fn take(&self, id: u64) -> Option<Shot> {
        self.map().remove(&id)
    }

    /// A chosen area as `frame_bytes` writes it, for the editor that shows it.
    pub fn bytes(&self, id: u64) -> Option<Vec<u8>> {
        match self.map().get(&id) {
            Some(Shot::Chosen(image)) => Some(frame_bytes(image)),
            _ => None,
        }
    }

    pub fn forget(&self, id: u64) {
        self.map().remove(&id);
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.map().len()
    }

    /// Claims the right to start a capture: false while another one is going on.
    pub(crate) fn begin(&self) -> bool {
        !self.busy.swap(true, Ordering::AcqRel)
    }

    fn pickers(&self) -> MutexGuard<'_, Vec<(String, u64)>> {
        self.pickers.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The picture the picker window of this label shows. A window never names its picture.
    fn picker_of(&self, label: &str) -> Option<u64> {
        let pickers = self.pickers();
        pickers.iter().find(|(l, _)| l == label).map(|(_, id)| *id)
    }

    fn add_picker(&self, label: String, id: u64) {
        self.pickers().push((label, id));
    }

    /// The picker over the screen that has `point`, if its picture is still there.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    fn picker_at(&self, point: (i32, i32)) -> Option<String> {
        let pickers = self.pickers();
        let map = self.map();
        pickers.iter().find_map(|(label, id)| match map.get(id) {
            Some(Shot::Frozen(frozen)) if inside(frozen.screen, point) => Some(label.clone()),
            _ => None,
        })
    }

    /// A picker is open (or a picture is waiting for one).
    fn has_pickers(&self) -> bool {
        !self.pickers().is_empty()
    }

    /// A picker gained or lost the focus. The loss of one picker does not undo the gain of
    /// another, whichever of the two is told first.
    fn set_focused(&self, label: &str, focused: bool) {
        let mut now = self.focused.lock().unwrap_or_else(PoisonError::into_inner);
        if focused {
            *now = Some(label.to_owned());
        } else if now.as_deref() == Some(label) {
            *now = None;
        }
    }

    fn a_picker_is_focused(&self) -> bool {
        self.focused
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some()
    }

    /// The capture is over, whichever way: every picture goes and another can start.
    pub(crate) fn end(&self) {
        let pickers = std::mem::take(&mut *self.pickers());
        *self.focused.lock().unwrap_or_else(PoisonError::into_inner) = None;
        for (_, id) in pickers {
            self.forget(id);
        }
        self.busy.store(false, Ordering::Release);
    }
}

/// An area of a picture, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pixels {
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
}

/// An area given as fractions of the picture (0 is its left or top edge, 1 the right or
/// bottom), turned into pixels. The picker sends fractions so that nothing depends on how the
/// page scales the picture. A drag in any direction is the same area; what sticks out is cut
/// off. None when it is smaller than `SMALLEST` on a side, or not a number.
pub fn pixel_area(x: f64, y: f64, w: f64, h: f64, picture: (u32, u32)) -> Option<Pixels> {
    if ![x, y, w, h].iter().all(|v| v.is_finite()) {
        return None;
    }
    let edge = |from: f64, size: f64, full: u32| {
        let (a, b) = (from.min(from + size), from.max(from + size));
        let full_f = f64::from(full);
        let near = (a * full_f).round().clamp(0.0, full_f) as u32;
        let far = (b * full_f).round().clamp(0.0, full_f) as u32;
        (near, far)
    };
    let (left, right) = edge(x, w, picture.0);
    let (top, bottom) = edge(y, h, picture.1);
    let (width, height) = (right - left, bottom - top);
    if width < SMALLEST || height < SMALLEST {
        return None;
    }
    Some(Pixels {
        left,
        top,
        width,
        height,
    })
}

/// The area, as a picture of its own.
pub fn crop(image: &RgbaImage, area: Pixels) -> Result<RgbaImage, String> {
    if area.left + area.width > image.width() || area.top + area.height > image.height() {
        return Err("the area is outside the picture".into());
    }
    Ok(imageops::crop_imm(image, area.left, area.top, area.width, area.height).to_image())
}

/// The picture as a page takes it (the picker, and the editor): the width and the height as two little-endian
/// 32-bit numbers, then the pixels, four bytes each (red, green, blue, alpha), row by row. Raw,
/// so that nothing is encoded or decoded for a picture that is only looked at.
pub fn frame_bytes(image: &RgbaImage) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(8 + image.as_raw().len());
    bytes.extend_from_slice(&image.width().to_le_bytes());
    bytes.extend_from_slice(&image.height().to_le_bytes());
    bytes.extend_from_slice(image.as_raw());
    bytes
}

/// A point inside a window, where `xcap` looks for the screen: the window's middle. `xcap`
/// counts points on macOS and physical pixels on Windows, and a window's position and size are
/// physical, so on a Mac they are divided by the window's own scale.
pub fn middle(at: (i32, i32), size: (u32, u32), scale: f64, in_points: bool) -> (i32, i32) {
    let (x, y) = (
        f64::from(at.0) + f64::from(size.0) / 2.0,
        f64::from(at.1) + f64::from(size.1) / 2.0,
    );
    if in_points && scale > 0.0 {
        ((x / scale).round() as i32, (y / scale).round() as i32)
    } else {
        (x.round() as i32, y.round() as i32)
    }
}

/// The picture of one screen.
fn grab(monitor: &Monitor) -> Result<Frozen, String> {
    let screen = (
        monitor.x().map_err(|error| error.to_string())?,
        monitor.y().map_err(|error| error.to_string())?,
        monitor.width().map_err(|error| error.to_string())?,
        monitor.height().map_err(|error| error.to_string())?,
    );
    let scale = monitor.scale_factor().map_err(|error| error.to_string())?;
    let image = monitor.capture_image().map_err(|error| error.to_string())?;
    Ok(Frozen {
        image,
        screen,
        scale: f64::from(scale).max(1.0),
    })
}

/// The pictures of every screen, taken at once (one thread each: a Retina screen takes two
/// seconds, and three in a row would be six). A screen that cannot be taken is left out; none at
/// all is an error.
fn grab_all() -> Result<Vec<Frozen>, String> {
    // A `Monitor` holds a handle that cannot go to another thread on Windows: each thread is
    // given the screen's corner and looks the screen up for itself.
    let corners: Vec<(i32, i32)> = Monitor::all()
        .map_err(|error| error.to_string())?
        .iter()
        .filter_map(|monitor| Some((monitor.x().ok()?, monitor.y().ok()?)))
        .collect();
    let taken: Vec<Result<Frozen, String>> = std::thread::scope(|scope| {
        let handles: Vec<_> = corners
            .into_iter()
            .map(|(x, y)| {
                scope.spawn(move || {
                    let monitor = Monitor::from_point(x, y).map_err(|error| error.to_string())?;
                    grab(&monitor)
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|handle| {
                handle
                    .join()
                    .unwrap_or_else(|_| Err("a screen's picture panicked".to_string()))
            })
            .collect()
    });
    let mut frozen = Vec::new();
    let mut last_error = "there is no screen".to_string();
    for one in taken {
        match one {
            Ok(one) => frozen.push(one),
            Err(error) => last_error = error,
        }
    }
    if frozen.is_empty() {
        Err(last_error)
    } else {
        Ok(frozen)
    }
}

/// The screen that has `point`, or the first: the one whose picker takes the focus. `xcap` and
/// the point both count points on macOS and pixels on Windows.
fn primary_index(screens: &[(i32, i32, u32, u32)], point: (i32, i32)) -> usize {
    screens
        .iter()
        .position(|&screen| inside(screen, point))
        .unwrap_or(0)
}

/// Whether `point` is on the screen.
fn inside((x, y, w, h): (i32, i32, u32, u32), point: (i32, i32)) -> bool {
    let (px, py) = (i64::from(point.0), i64::from(point.1));
    px >= i64::from(x)
        && px < i64::from(x) + i64::from(w)
        && py >= i64::from(y)
        && py < i64::from(y) + i64::from(h)
}

/// A window that is not the key one gets no mouse moves from a Mac, so the red lines of the
/// picker on another screen would stand still. While the pickers are open, the one under the
/// pointer is given the focus (not during a drag: that one goes on where it started, and not
/// when the user has left for another app).
/// Windows delivers the moves to any window, so nothing is done there.
fn follow_pointer(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                tokio::time::sleep(FOLLOW_EVERY).await;
                let shots = app.state::<Shots>();
                if !shots.has_pickers() {
                    break;
                }
                // With no picker holding the focus the user has gone to another app (the capture
                // is given up a moment later): taking the focus back would undo that.
                let held = shots.a_picker_is_focused()
                    || app.webview_windows().into_iter().any(|(label, window)| {
                        is_picker(&label) && window.is_focused().unwrap_or(false)
                    });
                if cursor::button_down() || !held {
                    continue;
                }
                let Some(label) = cursor::location().and_then(|at| shots.picker_at(at)) else {
                    continue;
                };
                if let Some(window) = app.get_webview_window(&label)
                    && window.is_visible().unwrap_or(false)
                    && !window.is_focused().unwrap_or(true)
                {
                    let _ = window.set_focus();
                }
            }
        });
    }
    #[cfg(not(target_os = "macos"))]
    let _ = app;
}

/// The label of the picker of the `n`th screen.
fn picker_label(n: usize) -> String {
    format!("{PICKER_PREFIX}{n}")
}

fn is_picker(label: &str) -> bool {
    label
        .strip_prefix(PICKER_PREFIX)
        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// What `start_capture` tells the page.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum Started {
    /// The picture is taken and the picker is opening.
    Ready { id: u64 },
    /// The permission is missing (Mac). The page says what to do.
    Denied,
    /// A capture is already going on.
    Busy,
    /// The picture could not be taken, for another reason.
    Failed,
}

/// Puts the window over the whole screen it photographed, and above everything else. On macOS the
/// size goes first: a change of size keeps the window's bottom edge, so a size set after the place
/// would move the window up and off the screen. Windows needs the other order (`put_in_pixels`).
fn cover(window: &WebviewWindow, screen: (i32, i32, u32, u32)) {
    if cfg!(target_os = "macos") {
        let _ = window.set_size(LogicalSize::new(f64::from(screen.2), f64::from(screen.3)));
        let _ = window.set_position(LogicalPosition::new(
            f64::from(screen.0),
            f64::from(screen.1),
        ));
        above_menu_bar(window);
    } else {
        put_in_pixels(window, screen);
    }
}

/// A plain always-on-top window stays under the menu bar and the Dock. One level above the menu
/// bar's (24) covers them, so the whole screen can be chosen from. AppKit may be called from
/// the main thread only (it stops the app otherwise), and a command runs on another one.
#[cfg(target_os = "macos")]
pub(crate) fn above_menu_bar(window: &WebviewWindow) {
    use objc2::msg_send;
    use objc2::runtime::AnyObject;
    let own = window.clone();
    let _ = window.run_on_main_thread(move || {
        let Ok(pointer) = own.ns_window() else {
            return;
        };
        let ns_window: *mut AnyObject = pointer.cast();
        if ns_window.is_null() {
            return;
        }
        // SAFETY: `ns_window` is this window's own NSWindow, alive as long as `own` is, this
        // runs on the main thread, and `setLevel:` takes an NSInteger.
        unsafe {
            let _: () = msg_send![ns_window, setLevel: 25_isize];
        }
    });
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn above_menu_bar(_window: &WebviewWindow) {}

/// A window of this app is not shown over another app's full-screen Space unless it says so:
/// `FullScreenAuxiliary` (256) allows it, and `CanJoinAllSpaces` (1) puts it in every Space, so
/// that the recorder's control and border are seen when the app being recorded is in full screen.
/// The other bits of the behaviour are kept. Main thread only, as above.
#[cfg(target_os = "macos")]
pub(crate) fn over_full_screen_apps(window: &WebviewWindow) {
    use objc2::msg_send;
    use objc2::runtime::AnyObject;
    const CAN_JOIN_ALL_SPACES: usize = 1;
    const FULL_SCREEN_AUXILIARY: usize = 1 << 8;
    let own = window.clone();
    let _ = window.run_on_main_thread(move || {
        let Ok(pointer) = own.ns_window() else {
            return;
        };
        let ns_window: *mut AnyObject = pointer.cast();
        if ns_window.is_null() {
            return;
        }
        // SAFETY: `ns_window` is this window's own NSWindow, alive as long as `own` is, this
        // runs on the main thread, and `collectionBehavior` is an NSUInteger (a bit set).
        unsafe {
            let behaviour: usize = msg_send![ns_window, collectionBehavior];
            let wanted = behaviour | CAN_JOIN_ALL_SPACES | FULL_SCREEN_AUXILIARY;
            let _: () = msg_send![ns_window, setCollectionBehavior: wanted];
        }
    });
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn over_full_screen_apps(_window: &WebviewWindow) {}

/// Opens the picker `label` over `screen`. It stays hidden until its page has the picture and
/// says so; the page takes the focus only when `focus` is true (`?focus=1`).
fn open_picker(
    app: &AppHandle,
    label: &str,
    screen: (i32, i32, u32, u32),
    focus: bool,
) -> Result<(), String> {
    let page = if focus {
        "capture.html?focus=1"
    } else {
        "capture.html"
    };
    let window = WebviewWindowBuilder::new(app, label, WebviewUrl::App(page.into()))
        .title("Capture")
        .decorations(false)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .shadow(false)
        .visible(false)
        .accept_first_mouse(true)
        .visible_on_all_workspaces(true);
    // On a Mac the frame is right from the start; `cover` then makes sure of it.
    let window = if cfg!(target_os = "macos") {
        window
            .position(f64::from(screen.0), f64::from(screen.1))
            .inner_size(f64::from(screen.2), f64::from(screen.3))
    } else {
        window
    };
    let window = window.build().map_err(|error| error.to_string())?;
    cover(&window, screen);
    // A page that never shows itself must not leave the screen stuck.
    let (app, label) = (app.clone(), label.to_owned());
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(SHOW_WITHIN).await;
        if let Some(window) = app.get_webview_window(&label)
            && !window.is_visible().unwrap_or(true)
        {
            let _ = window.destroy();
        }
    });
    Ok(())
}

/// The capture is over: the pickers go, the pictures go, All notes comes back.
fn finish(app: &AppHandle) {
    app.state::<Shots>().end();
    for (label, window) in app.webview_windows() {
        if is_picker(&label) {
            let _ = window.destroy();
        }
    }
    open_notes_window(app);
}

/// From **Capture** in All notes, or the capture keys in any window: checks the permission, steps
/// aside (`hide`: the window is not in the picture; the keys in Settings or in a note's window
/// ask to keep it), takes the picture of every screen, and opens a picker on each. Asynchronous: a capture takes a second
/// or two on a Retina screen, and it must not stop the windows from drawing.
#[tauri::command]
pub async fn start_capture(
    app: AppHandle,
    window: Window,
    shots: State<'_, Shots>,
    hide: bool,
) -> Result<Started, String> {
    if !shots.begin() {
        return Ok(Started::Busy);
    }
    if !access::allowed() {
        access::ask();
        shots.end();
        return Ok(Started::Denied);
    }
    let (Ok(at), Ok(size), Ok(scale)) = (
        window.outer_position(),
        window.outer_size(),
        window.scale_factor(),
    ) else {
        eprintln!("capture: the window's place is not known");
        shots.end();
        return Ok(Started::Failed);
    };
    let point = middle(
        (at.x, at.y),
        (size.width, size.height),
        scale,
        cfg!(target_os = "macos"),
    );
    // Neither is the mouse pointer.
    let taken = {
        let _pointer = pointer::Hidden::new();
        if hide {
            // The window is not in the picture.
            let _ = window.hide();
            tokio::time::sleep(HIDE_WAIT).await;
        }
        tauri::async_runtime::spawn_blocking(grab_all).await
    };
    let screens = match taken {
        Ok(Ok(screens)) => screens,
        other => {
            eprintln!(
                "capture: the picture could not be taken: {:?}",
                other.map(|r| r.err()).map_err(|e| e.to_string())
            );
            shots.end();
            let _ = window.show();
            return Ok(Started::Failed);
        }
    };
    // The picker over the screen the window was on takes the focus.
    let places: Vec<_> = screens.iter().map(|frozen| frozen.screen).collect();
    let primary = primary_index(&places, point);
    let mut first = None;
    for (n, frozen) in screens.into_iter().enumerate() {
        let label = picker_label(n);
        let id = shots.insert(Shot::Frozen(frozen));
        shots.add_picker(label, id);
        first = first.or(Some(id));
    }
    for (n, screen) in places.into_iter().enumerate() {
        if let Err(error) = open_picker(&app, &picker_label(n), screen, n == primary) {
            eprintln!("capture: a picker did not open: {error}");
            finish(&app);
            return Ok(Started::Failed);
        }
    }
    follow_pointer(&app);
    Ok(Started::Ready {
        id: first.unwrap_or_default(),
    })
}

/// The picker page asks for the picture it is to show (`frame_bytes`).
#[tauri::command]
pub async fn capture_frame(
    window: WebviewWindow,
    shots: State<'_, Shots>,
) -> Result<Response, String> {
    let id = shots
        .picker_of(window.label())
        .ok_or("no capture is going on")?;
    match shots.map().get(&id) {
        Some(Shot::Frozen(frozen)) => Ok(Response::new(frame_bytes(&frozen.image))),
        _ => Err("no capture is going on".into()),
    }
}

/// The picker page says which area was chosen, as fractions of the picture. Whatever the answer,
/// the capture ends: the picker closes and All notes comes back. An area too small to keep is a
/// cancel. Otherwise the area is cropped and opens in an editor window.
#[tauri::command]
pub async fn capture_choose(
    app: AppHandle,
    window: WebviewWindow,
    shots: State<'_, Shots>,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
) -> Result<(), String> {
    let taken = shots
        .picker_of(window.label())
        .and_then(|id| shots.take(id));
    let Some(Shot::Frozen(frozen)) = taken else {
        finish(&app);
        return Ok(());
    };
    let picture = (frozen.image.width(), frozen.image.height());
    let Some(area) = pixel_area(x, y, w, h, picture) else {
        finish(&app);
        return Ok(());
    };
    let (screen, scale) = (frozen.screen, frozen.scale);
    let cropped = tauri::async_runtime::spawn_blocking(move || crop(&frozen.image, area)).await;
    // The editor is made first, while the picker still exists. Made after the picker was closed,
    // a window made here was dead from the start (every call on it failed, and the picker never
    // got its `Destroyed`); the cause was not found, and this order works (technical design 17.4).
    if let Ok(Ok(image)) = cropped {
        let id = shots.insert(Shot::Chosen(image));
        let place = shot::Place {
            screen,
            scale,
            area: (area.width, area.height),
        };
        if let Err(error) = shot::open(&app, id, &place) {
            eprintln!("capture: the editor did not open: {error}");
            shots.forget(id);
        }
    }
    finish(&app);
    Ok(())
}

/// The picker page was cancelled (Esc, a click, a lost focus).
#[tauri::command]
pub async fn capture_cancel(app: AppHandle) {
    finish(&app);
}

/// Opens the page of System Settings where the Screen Recording permission is given.
#[tauri::command]
pub async fn open_capture_settings(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(
            "x-apple.systempreferences:com.apple.preference.security?Privacy_ScreenCapture",
            None::<&str>,
        )
        .map_err(|error| error.to_string())
}

/// Called for every window event: a picker that is closed in any other way than by its own
/// commands (the window server, a crash of its page) still ends the capture.
pub fn handle_event(window: &Window, event: &WindowEvent) {
    if !is_picker(window.label()) {
        return;
    }
    let app = window.app_handle();
    match event {
        WindowEvent::Destroyed => {
            if app.state::<Shots>().has_pickers() {
                finish(app);
            }
        }
        // The focus goes from one picker to another when a click is made on another screen, so
        // the capture is given up only when no picker has it a moment later.
        WindowEvent::Focused(true) => {
            app.state::<Shots>().set_focused(window.label(), true);
        }
        WindowEvent::Focused(false) => {
            app.state::<Shots>().set_focused(window.label(), false);
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(FOCUS_GRACE).await;
                let shots = app.state::<Shots>();
                if !shots.a_picker_is_focused() && shots.has_pickers() {
                    finish(&app);
                }
            });
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use xcap::image::Rgba;

    #[test]
    fn a_drag_in_any_direction_is_the_same_area() {
        let down_right = pixel_area(0.25, 0.25, 0.5, 0.5, (1000, 800));
        let up_left = pixel_area(0.75, 0.75, -0.5, -0.5, (1000, 800));
        let expected = Pixels {
            left: 250,
            top: 200,
            width: 500,
            height: 400,
        };
        assert_eq!(down_right, Some(expected));
        assert_eq!(up_left, Some(expected));
    }

    #[test]
    fn fractions_become_whole_pixels_of_the_real_picture() {
        // A 400 x 300 point area on a Retina screen is 800 x 600 pixels of a 3024 x 1964 picture.
        let area = pixel_area(
            100.0 / 1512.0,
            100.0 / 982.0,
            400.0 / 1512.0,
            300.0 / 982.0,
            (3024, 1964),
        )
        .unwrap();
        assert_eq!(
            (area.left, area.top, area.width, area.height),
            (200, 200, 800, 600)
        );
    }

    #[test]
    fn what_sticks_out_of_the_picture_is_cut_off() {
        let area = pixel_area(0.9, -0.1, 0.5, 0.4, (1000, 800)).unwrap();
        assert_eq!(
            area,
            Pixels {
                left: 900,
                top: 0,
                width: 100,
                height: 240
            }
        );
    }

    #[test]
    fn an_area_under_eight_pixels_on_a_side_is_none() {
        assert_eq!(pixel_area(0.1, 0.1, 7.0 / 1000.0, 0.5, (1000, 800)), None);
        assert_eq!(pixel_area(0.1, 0.1, 0.5, 7.0 / 800.0, (1000, 800)), None);
        assert!(pixel_area(0.1, 0.1, 8.0 / 1000.0, 8.0 / 800.0, (1000, 800)).is_some());
        // Entirely outside, or nothing at all.
        assert_eq!(pixel_area(1.5, 0.1, 0.2, 0.2, (1000, 800)), None);
        assert_eq!(pixel_area(0.1, 0.1, 0.0, 0.0, (1000, 800)), None);
    }

    #[test]
    fn a_number_that_is_not_one_is_none() {
        assert_eq!(pixel_area(f64::NAN, 0.0, 0.5, 0.5, (1000, 800)), None);
        assert_eq!(pixel_area(0.0, 0.0, f64::INFINITY, 0.5, (1000, 800)), None);
    }

    #[test]
    fn a_crop_is_exactly_that_area() {
        let mut picture = RgbaImage::from_pixel(100, 80, Rgba([10, 20, 30, 255]));
        picture.put_pixel(40, 30, Rgba([255, 0, 0, 255]));
        let area = Pixels {
            left: 40,
            top: 30,
            width: 20,
            height: 10,
        };
        let part = crop(&picture, area).unwrap();
        assert_eq!(part.dimensions(), (20, 10));
        assert_eq!(part.get_pixel(0, 0), &Rgba([255, 0, 0, 255]));
        assert_eq!(part.get_pixel(19, 9), &Rgba([10, 20, 30, 255]));
    }

    #[test]
    fn a_crop_outside_the_picture_is_refused() {
        let picture = RgbaImage::new(100, 80);
        let area = Pixels {
            left: 90,
            top: 0,
            width: 20,
            height: 10,
        };
        assert!(crop(&picture, area).is_err());
    }

    #[test]
    fn the_picker_gets_the_size_and_then_the_pixels() {
        let mut picture = RgbaImage::new(3, 2);
        picture.put_pixel(0, 0, Rgba([1, 2, 3, 4]));
        picture.put_pixel(2, 1, Rgba([5, 6, 7, 8]));
        let bytes = frame_bytes(&picture);
        assert_eq!(bytes.len(), 8 + 3 * 2 * 4);
        assert_eq!(u32::from_le_bytes(bytes[0..4].try_into().unwrap()), 3);
        assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()), 2);
        assert_eq!(&bytes[8..12], &[1, 2, 3, 4]);
        // The last pixel of the last row.
        assert_eq!(&bytes[bytes.len() - 4..], &[5, 6, 7, 8]);
    }

    #[test]
    fn the_screen_is_looked_for_at_the_window_s_middle() {
        // Windows: physical pixels as they are. A 340 x 420 window at 1600, 600.
        assert_eq!(middle((1600, 600), (340, 420), 1.5, false), (1770, 810));
        // A Mac: the same window in points, on a Retina screen (scale 2), 680 x 840 pixels.
        assert_eq!(middle((3200, 1200), (680, 840), 2.0, true), (1770, 810));
        // A negative place, as on a screen to the left of the main one.
        assert_eq!(middle((-1900, -80), (340, 420), 1.0, true), (-1730, 130));
    }

    #[test]
    fn a_picture_is_kept_until_it_is_taken_or_forgotten() {
        let shots = Shots::default();
        let png = || Shot::Chosen(RgbaImage::new(1, 1));
        let first = shots.insert(png());
        let second = shots.insert(png());
        assert_ne!(first, second);
        assert_eq!(shots.len(), 2);
        assert!(shots.replace(first, Shot::Chosen(RgbaImage::new(2, 3))));
        assert!(matches!(shots.take(first), Some(Shot::Chosen(image)) if image.width() == 2));
        assert!(shots.take(first).is_none(), "taken once");
        shots.forget(second);
        assert_eq!(shots.len(), 0);
        assert!(
            !shots.replace(second, png()),
            "nothing to replace once forgotten"
        );
    }

    #[test]
    fn only_one_capture_goes_on_at_a_time_and_its_end_frees_the_next() {
        let shots = Shots::default();
        assert!(shots.begin());
        assert!(!shots.begin(), "a second click while one is going on");
        let id = shots.insert(Shot::Chosen(RgbaImage::new(1, 1)));
        shots.add_picker(picker_label(0), id);
        shots.end();
        assert_eq!(shots.len(), 0, "the picture goes with the capture");
        assert!(!shots.has_pickers());
        assert!(shots.begin());
    }

    #[test]
    fn each_screen_has_its_own_picker_and_picture_and_the_end_drops_them_all() {
        let shots = Shots::default();
        assert!(shots.begin());
        let ids: Vec<u64> = (0..3)
            .map(|n| {
                let id = shots.insert(Shot::Chosen(RgbaImage::new(1 + n, 1)));
                shots.add_picker(picker_label(n as usize), id);
                id
            })
            .collect();
        assert_eq!(shots.picker_of("capture-1"), Some(ids[1]));
        assert_eq!(shots.picker_of("capture-2"), Some(ids[2]));
        assert_eq!(shots.picker_of("capture-3"), None);
        assert_eq!(
            shots.picker_of("notes"),
            None,
            "a window of the app is no picker"
        );
        // The area is chosen on one screen: its picture is taken, the others go with the end.
        assert!(shots.take(ids[1]).is_some());
        shots.end();
        assert_eq!(shots.len(), 0);
        assert!(!shots.has_pickers());
        assert_eq!(shots.picker_of("capture-0"), None);
    }

    #[test]
    fn the_focus_moving_between_pickers_is_not_lost_in_either_order() {
        let shots = Shots::default();
        shots.set_focused("capture-0", true);
        // The new one first, then the old one's loss.
        shots.set_focused("capture-1", true);
        shots.set_focused("capture-0", false);
        assert!(shots.a_picker_is_focused());
        // The loss first.
        shots.set_focused("capture-1", false);
        assert!(!shots.a_picker_is_focused());
        shots.set_focused("capture-0", true);
        assert!(shots.a_picker_is_focused());
        shots.end();
        assert!(!shots.a_picker_is_focused());
    }

    #[test]
    fn a_picker_label_is_capture_and_a_number_and_nothing_else_is() {
        assert_eq!(picker_label(0), "capture-0");
        assert_eq!(picker_label(12), "capture-12");
        assert!(is_picker("capture-0") && is_picker("capture-12"));
        for label in [
            "capture",
            "capture-",
            "capture-x",
            "capture-1a",
            "shot-1",
            "notes",
            "note-capture-1",
            "",
        ] {
            assert!(!is_picker(label), "{label:?}");
        }
    }

    #[test]
    fn the_picker_under_the_pointer_is_the_one_of_the_screen_that_has_it() {
        let shots = Shots::default();
        let screens = [
            (0, 0, 1512, 982),
            (1512, 0, 1920, 1080),
            (-1920, 0, 1920, 1080),
        ];
        for (n, screen) in screens.into_iter().enumerate() {
            let id = shots.insert(Shot::Frozen(Frozen {
                image: RgbaImage::new(1, 1),
                screen,
                scale: 1.0,
            }));
            shots.add_picker(picker_label(n), id);
        }
        assert_eq!(shots.picker_at((10, 10)).as_deref(), Some("capture-0"));
        assert_eq!(shots.picker_at((2000, 500)).as_deref(), Some("capture-1"));
        assert_eq!(shots.picker_at((-5, 300)).as_deref(), Some("capture-2"));
        assert_eq!(shots.picker_at((9000, 0)), None);
        // Once a picture is taken (the area chosen) its picker is not offered.
        let id = shots.picker_of("capture-1").unwrap();
        shots.take(id);
        assert_eq!(shots.picker_at((2000, 500)), None);
    }

    #[test]
    fn the_picker_that_takes_the_focus_is_on_the_screen_of_the_window() {
        // A Mac's three screens in points: the main one, one to the right, one to the left.
        let screens = [
            (0, 0, 1512, 982),
            (1512, 0, 1920, 1080),
            (-1920, 0, 1920, 1080),
        ];
        assert_eq!(primary_index(&screens, (700, 400)), 0);
        assert_eq!(
            primary_index(&screens, (1512, 0)),
            1,
            "a left edge belongs to its screen"
        );
        assert_eq!(primary_index(&screens, (1511, 981)), 0);
        assert_eq!(primary_index(&screens, (-1, 5)), 2);
        assert_eq!(primary_index(&screens, (-1730, 130)), 2);
        // On no screen, the first.
        assert_eq!(primary_index(&screens, (9000, 9000)), 0);
        assert_eq!(primary_index(&[], (5, 5)), 0);
    }
}
