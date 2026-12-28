//! The resize pointer of the recording frame on a Mac (technical design 15.10, 21.2).
//!
//! The four windows of the frame take no focus (but for the header until another app is used),
//! so they are not the key window, and a web page in a window that is not key is not told that
//! the mouse is over it: the pages' `cursor`
//! rules do nothing and the pointer stays an arrow over the grips. So, while the frame is open
//! and can be resized, a thread looks at where the mouse is, finds the grip under it from the
//! frame (the same places as the grips in `rec.css`) and sets the pointer itself.
//! Resizing is still done by the pages.

use crate::rec::{Frame, HEADER, SIDE, bar_height};

/// How deep the grips along the header and the bar are, and how wide the corner squares: the
/// numbers of `rec.css` (logical pixels).
const GRIP: f64 = 8.0;
const CORNER: f64 = 16.0;

/// The grip under the point (`x`, `y`) in the unit of the frame, if there is one: one of
/// `n`, `s`, `e`, `w`, `nw`, `ne`, `sw`, `se`. `ui` is how many units make a logical pixel.
// Used on macOS only; built everywhere so its tests run everywhere.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn grip_at(frame: Frame, ui: f64, x: f64, y: f64) -> Option<&'static str> {
    let (side, header, bar) = (SIDE * ui, HEADER * ui, bar_height(frame.w, ui) * ui);
    let (grip, corner) = (GRIP * ui, CORNER * ui);
    let (left, top) = (f64::from(frame.x), f64::from(frame.y));
    let (width, height) = (f64::from(frame.w), f64::from(frame.h));
    let (across_left, across_right) = (left - side, left + width + side);
    if x < across_left || x >= across_right {
        return None;
    }
    let from_left = x - across_left;
    let from_right = across_right - x;
    let sideways = |name: &'static str, near_left: &'static str, near_right: &'static str| {
        if from_left < corner {
            near_left
        } else if from_right <= corner {
            near_right
        } else {
            name
        }
    };
    if y >= top - header && y < top {
        // The header: its top 8 and the corner squares, which go 16 down.
        let from_top = y - (top - header);
        if from_top < corner && (from_left < corner || from_right <= corner) {
            return Some(sideways("n", "nw", "ne"));
        }
        return (from_top < grip).then_some("n");
    }
    let below = top + height;
    if y >= below && y < below + bar {
        let from_bottom = below + bar - y;
        if from_bottom <= corner && (from_left < corner || from_right <= corner) {
            return Some(sideways("s", "sw", "se"));
        }
        return (from_bottom <= grip).then_some("s");
    }
    if y >= top && y < below {
        if from_left < side {
            return Some("w");
        }
        if from_right <= side {
            return Some("e");
        }
    }
    None
}

/// What the watcher is told about the frame each time it looks.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum Look {
    /// The frame is gone: stop watching.
    Gone,
    /// The frame is there but cannot be resized now (recording, paused, saving).
    Fixed,
    /// The frame can be resized.
    Open { frame: Frame, ui: f64 },
}

#[cfg(target_os = "macos")]
pub use mac::watch;

#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use objc2::runtime::{AnyObject, Sel};
    use objc2::{class, msg_send, sel};
    use tauri::AppHandle;

    use super::{Look, grip_at};

    /// How often the mouse is looked at.
    const EVERY: Duration = Duration::from_millis(25);

    static WATCHING: AtomicBool = AtomicBool::new(false);

    #[repr(C)]
    struct Point {
        x: f64,
        y: f64,
    }

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventCreate(source: *const c_void) -> *mut c_void;
        fn CGEventGetLocation(event: *const c_void) -> Point;
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        #[link_name = "CFRelease"]
        fn release(thing: *mut c_void);
        fn CFStringCreateWithCString(
            allocator: *const c_void,
            text: *const std::ffi::c_char,
            encoding: u32,
        ) -> *const c_void;
        static kCFBooleanTrue: *const c_void;
    }

    /// Where the mouse is, from the top left corner of the main screen, in points: the frame's
    /// own unit on a Mac. Reading it takes no permission.
    fn mouse() -> Option<(f64, f64)> {
        // SAFETY: `CGEventCreate(NULL)` makes an event of the current mouse state that we own and
        // release; the location is read before that.
        unsafe {
            let event = CGEventCreate(std::ptr::null());
            if event.is_null() {
                return None;
            }
            let at = CGEventGetLocation(event);
            release(event);
            Some((at.x, at.y))
        }
    }

    /// Lets this app set the pointer while another app is in front, which is where the frame
    /// mostly is (the app being recorded was clicked last). It is one call that the system does
    /// not document (`SetsCursorInBackground`), looked up by name so that a system without it
    /// only loses the pointer, not the app.
    fn set_in_background() {
        type Main = unsafe extern "C" fn() -> i32;
        type Set = unsafe extern "C" fn(i32, i32, *const c_void, *const c_void) -> i32;
        // SAFETY: both functions are looked up by name and used with the signatures they have
        // had since Mac OS X 10.5 (a connection id is an int); the key is a CFString we make
        // and release.
        unsafe {
            let main = libc::dlsym(libc::RTLD_DEFAULT, c"CGSMainConnectionID".as_ptr());
            let set = libc::dlsym(libc::RTLD_DEFAULT, c"CGSSetConnectionProperty".as_ptr());
            if main.is_null() || set.is_null() {
                return;
            }
            let main: Main = std::mem::transmute(main);
            let set: Set = std::mem::transmute(set);
            let key = CFStringCreateWithCString(
                std::ptr::null(),
                c"SetsCursorInBackground".as_ptr(),
                0x0800_0100, // kCFStringEncodingUTF8
            );
            if key.is_null() {
                return;
            }
            let id = main();
            let _ = set(id, id, key, kCFBooleanTrue);
            release(key.cast_mut());
        }
    }

    /// Sets the pointer of a grip, or the arrow for `None`. Main thread only.
    ///
    /// # Safety
    /// Call on the main thread.
    unsafe fn set_pointer(grip: Option<&str>) {
        let class = class!(NSCursor);
        // The two diagonal pointers are not in AppKit's public list; the system's own resize
        // pointers are asked for by name, and the crosshair stands in where they are not there.
        let diagonal = |selector: Sel| -> *mut AnyObject {
            // SAFETY: `NSCursor` answers `respondsToSelector:`, and each selector is a class
            // method that takes nothing and returns a cursor.
            unsafe {
                let known: bool = msg_send![class, respondsToSelector: selector];
                if known {
                    msg_send![class, performSelector: selector]
                } else {
                    msg_send![class, crosshairCursor]
                }
            }
        };
        // SAFETY: class methods of NSCursor that take nothing and return a cursor, and `set`.
        let cursor: *mut AnyObject = unsafe {
            match grip {
                None => msg_send![class, arrowCursor],
                Some("n" | "s") => msg_send![class, resizeUpDownCursor],
                Some("e" | "w") => msg_send![class, resizeLeftRightCursor],
                Some("nw" | "se") => diagonal(sel!(_windowResizeNorthWestSouthEastCursor)),
                Some(_) => diagonal(sel!(_windowResizeNorthEastSouthWestCursor)),
            }
        };
        if !cursor.is_null() {
            // SAFETY: `cursor` is a live NSCursor.
            let _: () = unsafe { msg_send![cursor, set] };
        }
    }

    /// Starts the watching of the frame, once. `look` says how the frame is each time.
    pub fn watch(app: AppHandle, look: impl Fn() -> Look + Send + 'static) {
        if WATCHING.swap(true, Ordering::SeqCst) {
            return;
        }
        std::thread::spawn(move || {
            set_in_background();
            let mut shown: Option<&'static str> = None;
            loop {
                std::thread::sleep(EVERY);
                let here = match look() {
                    Look::Gone => break,
                    Look::Fixed => None,
                    Look::Open { frame, ui } => mouse().and_then(|(x, y)| grip_at(frame, ui, x, y)),
                };
                // Set again each time over a grip, in case something else set the arrow.
                if here.is_some() || shown.is_some() {
                    let _ = app.run_on_main_thread(move || {
                        // SAFETY: this closure runs on the main thread.
                        unsafe { set_pointer(here) }
                    });
                }
                shown = here;
            }
            if shown.is_some() {
                let _ = app.run_on_main_thread(|| {
                    // SAFETY: this closure runs on the main thread.
                    unsafe { set_pointer(None) }
                });
            }
            WATCHING.store(false, Ordering::SeqCst);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 640 × 360 clear area at (400, 270): the header spans y 236 to 270, the bar 630 to 678,
    /// and the strips x 394 to 400 and 1040 to 1046.
    const F: Frame = Frame {
        x: 400,
        y: 270,
        w: 640,
        h: 360,
    };

    fn at(x: f64, y: f64) -> Option<&'static str> {
        grip_at(F, 1.0, x, y)
    }

    #[test]
    fn the_strips_at_the_sides_are_the_side_grips() {
        assert_eq!(at(394.0, 400.0), Some("w"));
        assert_eq!(at(399.0, 629.0), Some("w"));
        assert_eq!(at(1040.0, 400.0), Some("e"));
        assert_eq!(at(1045.0, 271.0), Some("e"));
    }

    #[test]
    fn the_clear_area_and_the_outside_have_no_grip() {
        assert_eq!(at(400.0, 400.0), None);
        assert_eq!(at(700.0, 400.0), None);
        assert_eq!(at(393.0, 400.0), None);
        assert_eq!(at(1046.0, 400.0), None);
        assert_eq!(at(700.0, 235.0), None, "above the header");
        assert_eq!(at(700.0, 710.0), None, "below the bar");
    }

    #[test]
    fn the_top_of_the_header_and_the_bottom_of_the_bar_are_grips_the_rest_is_not() {
        assert_eq!(at(700.0, 236.0), Some("n"));
        assert_eq!(at(700.0, 243.0), Some("n"));
        assert_eq!(
            at(700.0, 244.0),
            None,
            "the title, the size and the close button"
        );
        assert_eq!(at(700.0, 709.0), Some("s"));
        assert_eq!(at(700.0, 702.0), Some("s"));
        assert_eq!(at(700.0, 690.0), None, "the buttons of the bar");
    }

    #[test]
    fn the_corners_are_squares_that_go_deeper_than_the_edges() {
        assert_eq!(at(394.0, 236.0), Some("nw"));
        assert_eq!(at(409.0, 251.0), Some("nw"));
        assert_eq!(
            at(410.0, 251.0),
            None,
            "past the corner and below the edge grip"
        );
        assert_eq!(at(1045.0, 236.0), Some("ne"));
        assert_eq!(at(1035.0, 250.0), Some("ne"));
        assert_eq!(at(394.0, 709.0), Some("sw"));
        assert_eq!(at(405.0, 696.0), Some("sw"));
        assert_eq!(at(1045.0, 709.0), Some("se"));
        assert_eq!(at(1040.0, 695.0), Some("se"));
    }

    #[test]
    fn a_screen_of_another_scale_scales_the_grips() {
        // Units are pixels at 2: everything is twice as big.
        let frame = Frame {
            x: 800,
            y: 540,
            w: 1280,
            h: 720,
        };
        assert_eq!(grip_at(frame, 2.0, 788.0, 800.0), Some("w"));
        assert_eq!(grip_at(frame, 2.0, 787.0, 800.0), None);
        assert_eq!(grip_at(frame, 2.0, 1000.0, 472.0), Some("n"));
        assert_eq!(grip_at(frame, 2.0, 1000.0, 489.0), None);
    }
}
