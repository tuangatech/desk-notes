//! Getting a window back to its normal size after the system made it fill the screen (on macOS,
//! a drag to the top edge; functional spec 13.2). A frameless window has no title bar to
//! double-click, so the header does it: `restore_size`.
//!
//! The system's change comes with no word from the mouse, so nothing here looks at the button.
//! Each window's size and place are noted at every move and resize, and the one that stood
//! still for a moment before the change is the one to go back to. `Normal` is pure, so its
//! tests run everywhere.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use tauri::{LogicalPosition, LogicalSize, Manager, State, Window, WindowEvent};

use crate::windows::{NOTE_SIZE, NOTES, NOTES_WINDOW_SIZE};

/// How long a size and place must stand unchanged to count as the normal ones. A drag or an
/// animation changes them every few milliseconds, so what it passes through never counts.
const SETTLED_MS: u64 = 400;
/// A window this much of the free width or height of the screen, or more, is filling it. That
/// covers the whole screen and its halves.
const FILLS: f64 = 0.9;

/// A window or an area, in points (logical pixels), the unit that does not change with the
/// screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Frame {
    /// The part of `self` inside `area`: no larger than it and not sticking out.
    fn inside(self, area: Frame) -> Frame {
        let width = self.width.min(area.width);
        let height = self.height.min(area.height);
        Frame {
            x: self.x.clamp(area.x, area.x + area.width - width),
            y: self.y.clamp(area.y, area.y + area.height - height),
            width,
            height,
        }
    }
}

/// Does `frame` fill `area`, in width or in height?
pub fn fills(frame: Frame, area: Frame) -> bool {
    frame.width >= area.width * FILLS || frame.height >= area.height * FILLS
}

/// What one window looked like when it last stood still.
#[derive(Debug, Default)]
pub struct Normal {
    /// The last size and place that stood still and were not filling the screen.
    stable: Option<Frame>,
    /// The latest size and place, and when it was seen: not known to stand still yet.
    pending: Option<(Frame, u64)>,
}

impl Normal {
    /// The window has this size and place now, at `now` milliseconds.
    pub fn seen(&mut self, frame: Frame, area: Frame, now: u64) {
        // The one before this stood still if it was left alone long enough.
        if let Some((before, at)) = self.pending
            && now.saturating_sub(at) >= SETTLED_MS
        {
            self.stable = Some(before);
            self.pending = None;
        }
        // What the system made of the window is not a size to go back to, and neither is what
        // it passed through on the way.
        self.pending = if fills(frame, area) {
            None
        } else {
            Some((frame, now))
        };
    }

    /// Where a window `current` should go to get its normal size back, or none when it is not
    /// filling the screen. Without a size on record the window gets `default`, from its corner.
    pub fn restore(&mut self, current: Frame, area: Frame, default: (f64, f64)) -> Option<Frame> {
        if !fills(current, area) {
            return None;
        }
        let target = self
            .stable
            .filter(|frame| !fills(*frame, area))
            .unwrap_or(Frame {
                x: current.x,
                y: current.y,
                width: default.0,
                height: default.1,
            })
            .inside(area);
        self.stable = Some(target);
        self.pending = None;
        Some(target)
    }
}

/// The sizes noted for each window, by its label.
pub struct Restore {
    started: Instant,
    windows: Mutex<HashMap<String, Normal>>,
}

impl Default for Restore {
    fn default() -> Self {
        Restore {
            started: Instant::now(),
            windows: Mutex::default(),
        }
    }
}

impl Restore {
    fn windows(&self) -> MutexGuard<'_, HashMap<String, Normal>> {
        self.windows.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The window and the part of its screen the taskbar, menu bar and Dock leave free, in points.
fn frames(window: &Window) -> Option<(Frame, Frame)> {
    let scale = window.scale_factor().ok()?;
    let at = window.outer_position().ok()?.to_logical::<f64>(scale);
    let size = window.inner_size().ok()?.to_logical::<f64>(scale);
    let monitor = window.current_monitor().ok()??;
    let work = monitor.work_area();
    let to = monitor.scale_factor();
    let area = Frame {
        x: f64::from(work.position.x) / to,
        y: f64::from(work.position.y) / to,
        width: f64::from(work.size.width) / to,
        height: f64::from(work.size.height) / to,
    };
    let frame = Frame {
        x: at.x,
        y: at.y,
        width: size.width,
        height: size.height,
    };
    Some((frame, area))
}

/// Called for every window event: notes the window's size and place when they change.
pub fn handle_event(window: &Window, event: &WindowEvent) {
    let restore = window.state::<Restore>();
    match event {
        WindowEvent::Moved(_) | WindowEvent::Resized(_) => {
            let Some((frame, area)) = frames(window) else {
                return;
            };
            let now = restore.started.elapsed().as_millis() as u64;
            restore
                .windows()
                .entry(window.label().to_owned())
                .or_default()
                .seen(frame, area, now);
        }
        WindowEvent::Destroyed => {
            restore.windows().remove(window.label());
        }
        _ => {}
    }
}

/// A double-click on a window's header: gives the window its normal size back if the system
/// made it fill the screen, and does nothing otherwise. True when it did.
#[tauri::command]
pub fn restore_size(window: Window, restore: State<Restore>) -> bool {
    let Some((current, area)) = frames(&window) else {
        return false;
    };
    let default = if window.label() == NOTES {
        NOTES_WINDOW_SIZE
    } else {
        NOTE_SIZE
    };
    let target = restore
        .windows()
        .entry(window.label().to_owned())
        .or_default()
        .restore(current, area, default);
    let Some(target) = target else {
        return false;
    };
    // Size first: on macOS a change of size keeps the bottom edge, which would undo the place.
    let sized = window.set_size(LogicalSize::new(target.width, target.height));
    let placed = window.set_position(LogicalPosition::new(target.x, target.y));
    sized.is_ok() && placed.is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Frame = Frame {
        x: 0.0,
        y: 38.0,
        width: 1440.0,
        height: 800.0,
    };
    const DEFAULT: (f64, f64) = (320.0, 360.0);

    fn at(x: f64, y: f64, width: f64, height: f64) -> Frame {
        Frame {
            x,
            y,
            width,
            height,
        }
    }

    fn note(x: f64, y: f64) -> Frame {
        at(x, y, 400.0, 500.0)
    }

    fn whole() -> Frame {
        at(0.0, 38.0, 1440.0, 800.0)
    }

    #[test]
    fn the_whole_screen_and_its_halves_fill_it() {
        assert!(fills(whole(), AREA));
        assert!(fills(at(0.0, 38.0, 720.0, 800.0), AREA));
        assert!(fills(at(0.0, 38.0, 1440.0, 400.0), AREA));
        assert!(!fills(note(100.0, 100.0), AREA));
        assert!(
            !fills(at(0.0, 38.0, 720.0, 400.0), AREA),
            "a quarter is not"
        );
    }

    #[test]
    fn a_window_that_stood_still_is_the_one_to_go_back_to() {
        let mut normal = Normal::default();
        normal.seen(note(100.0, 100.0), AREA, 0);
        // Dragged to the top edge, then held there a while, then filled.
        normal.seen(note(100.0, 38.0), AREA, 2_000);
        normal.seen(whole(), AREA, 3_000);
        assert_eq!(
            normal.restore(whole(), AREA, DEFAULT),
            Some(note(100.0, 38.0))
        );
    }

    #[test]
    fn what_the_window_passes_through_on_the_way_is_not_the_normal_size() {
        let mut normal = Normal::default();
        normal.seen(note(100.0, 100.0), AREA, 0);
        // The system grows it in steps a few milliseconds apart.
        normal.seen(at(80.0, 90.0, 600.0, 650.0), AREA, 5_000);
        normal.seen(at(40.0, 60.0, 1000.0, 740.0), AREA, 5_016);
        normal.seen(whole(), AREA, 5_032);
        // The first change after a long rest settled the old size.
        assert_eq!(
            normal.restore(whole(), AREA, DEFAULT),
            Some(note(100.0, 100.0))
        );
    }

    #[test]
    fn a_size_that_has_not_stood_still_yet_is_not_kept() {
        let mut normal = Normal::default();
        normal.seen(note(100.0, 100.0), AREA, 0);
        normal.seen(note(110.0, 100.0), AREA, 10);
        normal.seen(note(120.0, 100.0), AREA, 20);
        normal.seen(whole(), AREA, 30);
        // Nothing stood still: the default, from the window's corner.
        assert_eq!(
            normal.restore(whole(), AREA, DEFAULT),
            Some(at(0.0, 38.0, 320.0, 360.0))
        );
    }

    #[test]
    fn a_window_that_is_not_filling_the_screen_is_left_alone() {
        let mut normal = Normal::default();
        normal.seen(note(100.0, 100.0), AREA, 0);
        assert_eq!(normal.restore(note(100.0, 100.0), AREA, DEFAULT), None);
        // A large size chosen by hand is not undone either.
        let large = at(50.0, 60.0, 900.0, 600.0);
        normal.seen(large, AREA, 5_000);
        assert_eq!(normal.restore(large, AREA, DEFAULT), None);
    }

    #[test]
    fn the_default_stays_on_the_screen() {
        let mut normal = Normal::default();
        // A window filling the screen with its corner at the bottom right of a small one.
        let area = at(0.0, 25.0, 300.0, 300.0);
        let current = at(200.0, 250.0, 300.0, 300.0);
        let target = normal.restore(current, area, DEFAULT).unwrap();
        assert_eq!(target, at(0.0, 25.0, 300.0, 300.0));
        let mut normal = Normal::default();
        let area = at(0.0, 25.0, 1000.0, 600.0);
        let current = at(900.0, 500.0, 1000.0, 600.0);
        assert_eq!(
            normal.restore(current, area, DEFAULT),
            Some(at(680.0, 265.0, 320.0, 360.0))
        );
    }

    #[test]
    fn a_second_double_click_changes_nothing() {
        let mut normal = Normal::default();
        normal.seen(note(100.0, 100.0), AREA, 0);
        normal.seen(whole(), AREA, 5_000);
        assert!(normal.restore(whole(), AREA, DEFAULT).is_some());
        assert_eq!(normal.restore(note(100.0, 100.0), AREA, DEFAULT), None);
    }

    #[test]
    fn a_size_on_record_that_fills_the_screen_is_not_used() {
        let mut normal = Normal::default();
        // A window already filling when it was first seen, say after the app was restarted.
        normal.seen(whole(), AREA, 0);
        normal.seen(whole(), AREA, 5_000);
        assert_eq!(
            normal.restore(whole(), AREA, DEFAULT),
            Some(at(0.0, 38.0, 320.0, 360.0))
        );
    }
}
