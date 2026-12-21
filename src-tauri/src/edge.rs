//! Resizing a note window or My desk by its edges, from the page (technical design 15.10).
//!
//! On a Mac a window with no title bar can be resized by AppKit, but only from a hair-thin strip
//! at its edge, and the web page over it keeps changing the pointer back to an arrow. So on a
//! Mac the pages draw their own grips, with their own pointers, and send how far the mouse went;
//! the window is sized here. `screenX` and `screenY` of the page do not move with the window, so
//! the distance is right however late the window follows. Windows has its own border and does
//! not use this.
//!
//! The drag is kept as the window was when it began and the sum of the distances since, so a
//! window held at its smallest size does not lose the mouse: moving back resizes it at once.

use std::sync::{Mutex, PoisonError};

use tauri::{LogicalPosition, LogicalSize, WebviewWindow};

use crate::windows::SMALLEST;

/// A window's place and size in points (logical pixels).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// `start` with the edges named in `edge` (some of `n`, `s`, `e`, `w`) moved by `dx` and `dy`, but
/// never to less than `smallest`. The edge on the other side stays where it is.
pub fn dragged(start: Rect, edge: &str, dx: f64, dy: f64, smallest: (f64, f64)) -> Rect {
    let (mut left, mut top) = (start.x, start.y);
    let (mut right, mut bottom) = (start.x + start.w, start.y + start.h);
    if edge.contains('w') {
        left = (left + dx).min(right - smallest.0);
    }
    if edge.contains('e') {
        right = (right + dx).max(left + smallest.0);
    }
    if edge.contains('n') {
        top = (top + dy).min(bottom - smallest.1);
    }
    if edge.contains('s') {
        bottom = (bottom + dy).max(top + smallest.1);
    }
    Rect {
        x: left,
        y: top,
        w: right - left,
        h: bottom - top,
    }
}

/// Whether `edge` is one of the eight a page may name.
fn is_edge(edge: &str) -> bool {
    matches!(edge, "n" | "s" | "e" | "w" | "nw" | "ne" | "sw" | "se")
}

struct Held {
    label: String,
    start: Rect,
    dx: f64,
    dy: f64,
}

/// The drag in progress. Only one mouse, so only one.
static HELD: Mutex<Option<Held>> = Mutex::new(None);

fn rect_of(window: &WebviewWindow) -> Result<Rect, String> {
    let scale = window.scale_factor().map_err(|error| error.to_string())?;
    let at = window
        .outer_position()
        .map_err(|error| error.to_string())?
        .to_logical::<f64>(scale);
    let size = window
        .outer_size()
        .map_err(|error| error.to_string())?
        .to_logical::<f64>(scale);
    Ok(Rect {
        x: at.x,
        y: at.y,
        w: size.width,
        h: size.height,
    })
}

/// The mouse went down on a grip: remember the window as it is.
#[tauri::command]
pub fn edge_begin(window: WebviewWindow) -> Result<(), String> {
    let start = rect_of(&window)?;
    *HELD.lock().unwrap_or_else(PoisonError::into_inner) = Some(Held {
        label: window.label().to_owned(),
        start,
        dx: 0.0,
        dy: 0.0,
    });
    Ok(())
}

/// The mouse moved by `dx` and `dy` more; `last` says it was let go.
#[tauri::command]
pub fn edge_resize(
    window: WebviewWindow,
    edge: String,
    dx: f64,
    dy: f64,
    last: bool,
) -> Result<(), String> {
    if !is_edge(&edge) || !dx.is_finite() || !dy.is_finite() {
        return Ok(());
    }
    let to = {
        let mut held = HELD.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(held_now) = held.as_mut().filter(|h| h.label == window.label()) else {
            return Ok(());
        };
        held_now.dx += dx;
        held_now.dy += dy;
        let to = dragged(held_now.start, &edge, held_now.dx, held_now.dy, SMALLEST);
        if last {
            *held = None;
        }
        to
    };
    // A size change on macOS keeps the bottom edge, so the place is set after it.
    window
        .set_size(LogicalSize::new(to.w, to.h))
        .map_err(|error| error.to_string())?;
    window
        .set_position(LogicalPosition::new(to.x, to.y))
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: Rect = Rect {
        x: 100.0,
        y: 100.0,
        w: 300.0,
        h: 250.0,
    };
    const SMALL: (f64, f64) = (240.0, 200.0);

    #[test]
    fn the_right_and_bottom_edges_grow_the_window_and_keep_its_corner() {
        let to = dragged(START, "se", 30.0, 20.0, SMALL);
        assert_eq!(
            to,
            Rect {
                x: 100.0,
                y: 100.0,
                w: 330.0,
                h: 270.0
            }
        );
    }

    #[test]
    fn the_left_and_top_edges_move_the_corner_and_keep_the_far_side() {
        let to = dragged(START, "nw", -40.0, -10.0, SMALL);
        assert_eq!(
            to,
            Rect {
                x: 60.0,
                y: 90.0,
                w: 340.0,
                h: 260.0
            }
        );
        assert_eq!(to.x + to.w, 400.0);
        assert_eq!(to.y + to.h, 350.0);
    }

    #[test]
    fn one_edge_changes_one_side_only() {
        let to = dragged(START, "e", 50.0, 99.0, SMALL);
        assert_eq!((to.x, to.y, to.h), (100.0, 100.0, 250.0));
        assert_eq!(to.w, 350.0);
        let to = dragged(START, "n", 99.0, 25.0, SMALL);
        assert_eq!((to.x, to.w, to.y, to.h), (100.0, 300.0, 125.0, 225.0));
    }

    #[test]
    fn the_smallest_size_holds_and_the_far_side_stays() {
        let to = dragged(START, "w", 500.0, 0.0, SMALL);
        assert_eq!(to.w, 240.0);
        assert_eq!(to.x + to.w, 400.0, "the right edge did not move");
        let to = dragged(START, "s", 0.0, -500.0, SMALL);
        assert_eq!(to.h, 200.0);
        assert_eq!(to.y, 100.0);
    }

    #[test]
    fn going_back_from_the_smallest_size_follows_the_mouse_at_once() {
        // The mouse went 500 past the limit, then 480 back: still 20 past where it began.
        let to = dragged(START, "w", 500.0 - 480.0, 0.0, SMALL);
        assert_eq!(to.x, 120.0);
        assert_eq!(to.w, 280.0);
    }

    #[test]
    fn only_the_eight_edges_are_edges() {
        for edge in ["n", "s", "e", "w", "nw", "ne", "sw", "se"] {
            assert!(is_edge(edge));
        }
        for edge in ["", "x", "ns", "ew", "nn", "north", "N"] {
            assert!(!is_edge(edge), "{edge:?}");
        }
    }
}
