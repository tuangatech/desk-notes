//! Full screen in the recorder (functional spec 19.1, technical design 21.16). The whole of one
//! screen is recorded, so the frame's header and bar cannot stand round it: in their place are a
//! panel before Record, a small control while it records, and a border on the screen's edges, all
//! kept out of the picture. Only places are worked out here; `rec.rs` has the windows.

use crate::rec::{BAR, Display, HEADER, Rect, Screen};

/// The panel's width, the header's and the bar's. Logical pixels, as all the sizes here.
pub const PANEL_WIDTH: f64 = 560.0;
/// The bar with a row of screens over its two rows.
pub const PANEL_BAR_SCREENS: f64 = 108.0;
/// The small control: its width and height.
pub const CONTROL: (f64, f64) = (440.0, 46.0);
/// How far the control opens from the bottom of the screen, clear of the taskbar and the Dock.
const CONTROL_UP: f64 = 80.0;
/// How thick the border on the screen's edges is.
pub const EDGE: f64 = 5.0;

fn units(logical: f64, ui: f64) -> u32 {
    (logical * ui).round().max(1.0) as u32
}

/// The screens from the left, the upper one first where two are one over the other: the order of
/// their numbers in the panel.
pub fn ordered(mut displays: Vec<Display>) -> Vec<Display> {
    displays.sort_by_key(|display| (display.screen.0, display.screen.1));
    displays
}

/// The border of a screen, in the order left, right, top, bottom; the sides stop short of the
/// top and bottom ones, so that none lies on another.
pub fn border(screen: Screen, ui: f64) -> [Rect; 4] {
    let (x, y, w, h) = screen;
    let edge = units(EDGE, ui);
    let side = h.saturating_sub(2 * edge).max(1);
    [
        Rect {
            x,
            y: y + edge as i32,
            w: edge,
            h: side,
        },
        Rect {
            x: x + w as i32 - edge as i32,
            y: y + edge as i32,
            w: edge,
            h: side,
        },
        Rect { x, y, w, h: edge },
        Rect {
            x,
            y: y + h as i32 - edge as i32,
            w,
            h: edge,
        },
    ]
}

/// The panel before Record with its top left corner at `at`: the header, and the bar under it,
/// which is higher when there are screens to choose from.
pub fn panel(at: (i32, i32), screens: usize, ui: f64) -> [Rect; 2] {
    let (w, header) = (units(PANEL_WIDTH, ui), units(HEADER, ui));
    let bar = if screens > 1 { PANEL_BAR_SCREENS } else { BAR };
    [
        Rect {
            x: at.0,
            y: at.1,
            w,
            h: header,
        },
        Rect {
            x: at.0,
            y: at.1 + header as i32,
            w,
            h: units(bar, ui),
        },
    ]
}

/// The size of the whole panel.
pub fn panel_size(screens: usize, ui: f64) -> (u32, u32) {
    let [header, bar] = panel((0, 0), screens, ui);
    (header.w, header.h + bar.h)
}

/// The size of the small control.
pub fn control_size(ui: f64) -> (u32, u32) {
    (units(CONTROL.0, ui), units(CONTROL.1, ui))
}

/// `at` moved as little as needed for a window of `size` to lie inside the screen.
pub fn inside(at: (i32, i32), size: (u32, u32), screen: Screen) -> (i32, i32) {
    let right = screen.0 + screen.2 as i32 - size.0 as i32;
    let bottom = screen.1 + screen.3 as i32 - size.1 as i32;
    (
        at.0.min(right).max(screen.0),
        at.1.min(bottom).max(screen.1),
    )
}

/// Where the panel opens: the middle of the screen.
pub fn middle(screen: Screen, size: (u32, u32)) -> (i32, i32) {
    let at = (
        screen.0 + (screen.2 as i32 - size.0 as i32) / 2,
        screen.1 + (screen.3 as i32 - size.1 as i32) / 2,
    );
    inside(at, size, screen)
}

/// Where the control opens: in the middle, near the bottom.
pub fn below(screen: Screen, ui: f64) -> (i32, i32) {
    let size = control_size(ui);
    let at = (
        screen.0 + (screen.2 as i32 - size.0 as i32) / 2,
        screen.1 + screen.3 as i32 - size.1 as i32 - units(CONTROL_UP, ui) as i32,
    );
    inside(at, size, screen)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Screen = (0, 0, 2560, 1600);

    fn display(x: i32, y: i32) -> Display {
        Display {
            screen: (x, y, 1920, 1080),
            ui: 1.0,
        }
    }

    #[test]
    fn the_screens_are_numbered_from_the_left() {
        let order = ordered(vec![display(1920, 0), display(-1920, 0), display(0, 0)]);
        let lefts: Vec<i32> = order.iter().map(|d| d.screen.0).collect();
        assert_eq!(lefts, [-1920, 0, 1920]);
        let order = ordered(vec![display(0, 1080), display(0, 0)]);
        assert_eq!(order[0].screen.1, 0);
    }

    #[test]
    fn the_border_lies_on_the_edges_of_the_screen_and_no_part_on_another() {
        let [left, right, top, bottom] = border((100, 50, 1000, 800), 1.0);
        assert_eq!((top.x, top.y, top.w, top.h), (100, 50, 1000, 5));
        assert_eq!(
            (bottom.x, bottom.y, bottom.w, bottom.h),
            (100, 845, 1000, 5)
        );
        assert_eq!((left.x, left.y, left.w, left.h), (100, 55, 5, 790));
        assert_eq!((right.x, right.y, right.w, right.h), (1095, 55, 5, 790));
        // A scaled screen on Windows: the border is as thick to the eye.
        assert_eq!(border(SCREEN, 1.5)[2].h, 8);
    }

    #[test]
    fn the_panel_is_the_header_over_the_bar() {
        let [header, bar] = panel((10, 20), 1, 1.5);
        assert_eq!((header.x, header.y, header.w, header.h), (10, 20, 840, 51));
        assert_eq!((bar.x, bar.y, bar.w, bar.h), (10, 71, 840, 120));
        // A row more when there are screens to choose.
        assert_eq!(panel((0, 0), 2, 1.0)[1].h, 108);
        assert_eq!(panel_size(1, 1.0), (560, 114));
    }

    #[test]
    fn the_panel_opens_in_the_middle_and_the_control_near_the_bottom() {
        assert_eq!(middle(SCREEN, (560, 114)), (1000, 743));
        assert_eq!(below(SCREEN, 1.0), (1060, 1474));
        // On a screen to the left of the first.
        assert_eq!(below((-1920, 0, 1920, 1080), 1.0), (-1180, 954));
    }

    #[test]
    fn a_window_dropped_over_an_edge_goes_inside() {
        assert_eq!(inside((-40, 1590), (440, 46), SCREEN), (0, 1554));
        assert_eq!(inside((2500, -3), (440, 46), SCREEN), (2120, 0));
        assert_eq!(inside((100, 100), (440, 46), SCREEN), (100, 100));
        // A window bigger than the screen starts at its corner.
        assert_eq!(inside((100, 100), (3000, 46), SCREEN), (0, 100));
    }
}
