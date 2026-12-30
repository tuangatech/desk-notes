//! Screen recording, the frame and the run (technical design 21.2 to 21.3, functional spec 19).
//! The frame is four small windows around the clear area, which is what is recorded: the clicks
//! go through the area because no window is over it. Rust holds the frame as the one truth and
//! places the four windows from it; the pages only send how far the pointer moved.
//!
//! A recording is held in a temporary file (`recorder.rs`), made into the GIF at the end
//! (`gifenc.rs`), and moved to the place the user chooses in a Save dialog. It is never kept
//! anywhere else and nothing of it is logged.
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, State, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, Window, WindowEvent,
};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use xcap::Monitor;

use crate::audio;
use crate::capture::{self, Shots, access};
use crate::disk;
use crate::gamut;
use crate::gifenc::{self, Quality};
use crate::mp4enc;
use crate::rec_full;
use crate::recorder::{self, FPS_CHOICES, Format, Job};
use crate::settings;
use crate::shot;
use crate::windows::{open_notes_window, put_in_pixels};

/// The frame's windows' labels start with this (the window-state plugin and the capability file
/// know it by this).
pub const PREFIX: &str = "rec-";
const TOP: &str = "rec-top";
const BOTTOM: &str = "rec-bottom";
const LEFT: &str = "rec-left";
const RIGHT: &str = "rec-right";
/// The top and bottom of the border of a whole screen; made when Full screen is first chosen.
const NORTH: &str = "rec-north";
const SOUTH: &str = "rec-south";
/// The four of the frame, then the two that only Full screen has.
const LABELS: [&str; 6] = [TOP, BOTTOM, LEFT, RIGHT, NORTH, SOUTH];
/// How many of them are the frame's.
const FRAME_PARTS: usize = 4;

/// The page that all of them show; it reads its window's label to know which part it is.
const PAGE: &str = "rec.html";
/// The name the event that tells the pages what is going on goes by.
const EVENT: &str = "rec-state";

/// Sizes in logical pixels (one on a Mac point; on Windows scaled by the screen).
pub const HEADER: f64 = 34.0;
/// The bar with its choices in two rows. Under a clear area too narrow for two it has more: see
/// [`tall_bar`].
pub const BAR: f64 = 80.0;
pub const SIDE: f64 = 6.0;
/// A clear area narrower than this has the tall bar. `rec.css` breaks at the same width: the bar
/// is the area and the two strips, 512 wide.
const TWO_ROWS_FROM: f64 = 500.0;
const SMALLEST_WIDTH: f64 = 240.0;
const SMALLEST_HEIGHT: f64 = 100.0;
const FIRST_SIZE: (u32, u32) = (640, 360);
/// What is left off each side of the area: on Windows a window's rounded edge could otherwise
/// leave a line of the frame in the picture.
const INSET: i32 = if cfg!(windows) { 1 } else { 0 };

/// Record waits this long, so that the mouse can leave the button (spec 19.2).
const START_AFTER: Duration = Duration::from_secs(1);
/// How long a quit waits for a recording to let go of its file.
const QUIT_WAITS: Duration = Duration::from_secs(3);

/// How often the pages are told the time and the size.
const TELL_EVERY: Duration = Duration::from_millis(400);

/// An area of the desktop in `xcap`'s unit: points on a Mac, pixels on Windows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Frame {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

/// A screen: its place and size in the same unit.
pub type Screen = (i32, i32, u32, u32);

/// How far the frame may go, in units, for a screen and `ui` units to a logical pixel.
struct Limits {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
    smallest: (i32, i32),
}

fn units(logical: f64, ui: f64) -> i32 {
    (logical * ui).round() as i32
}

/// Whether Sound is offered: the system's sound can be taken here, and an MP4 can be made.
fn can_sound() -> bool {
    audio::available() && mp4enc::available()
}

/// The bar of a narrow frame: three rows, or four where there is Sound, which then has a row of
/// its own. The height is the same for a GIF, so that the frame does not move when the format
/// changes.
pub fn tall_bar() -> f64 {
    if can_sound() { 146.0 } else { 114.0 }
}

/// How high the bar is, in logical pixels, under a clear area `width` units wide.
pub fn bar_height(width: u32, ui: f64) -> f64 {
    if f64::from(width) < TWO_ROWS_FROM * ui - 0.5 {
        tall_bar()
    } else {
        BAR
    }
}

impl Limits {
    /// The clear area stays far enough from each edge for the header, the bar and the strips,
    /// which are all on the same screen. The bar's height depends on the area's `width`.
    fn of(screen: Screen, ui: f64, width: u32) -> Limits {
        let (sx, sy, sw, sh) = (screen.0, screen.1, screen.2 as i32, screen.3 as i32);
        Limits {
            left: sx + units(SIDE, ui),
            top: sy + units(HEADER, ui),
            right: sx + sw - units(SIDE, ui),
            bottom: sy + sh - units(bar_height(width, ui), ui),
            smallest: (units(SMALLEST_WIDTH, ui), units(SMALLEST_HEIGHT, ui)),
        }
    }
}

/// The frame made to fit the screen and the smallest size. A screen too small for the smallest
/// size wins over it, so nothing here can panic.
pub fn fitted(frame: Frame, screen: Screen, ui: f64) -> Frame {
    // The width first: the bar under a narrow area is higher, which leaves less room.
    let lim = Limits::of(screen, ui, frame.w);
    let w = (frame.w as i32)
        .max(lim.smallest.0)
        .min((lim.right - lim.left).max(1));
    let lim = Limits::of(screen, ui, w as u32);
    let h = (frame.h as i32)
        .max(lim.smallest.1)
        .min((lim.bottom - lim.top).max(1));
    let x = frame.x.min(lim.right - w).max(lim.left);
    let y = frame.y.min(lim.bottom - h).max(lim.top);
    Frame {
        x,
        y,
        w: w as u32,
        h: h as u32,
    }
}

/// A frame of `size` (logical pixels) in the middle of the screen.
pub fn centred(screen: Screen, size: (u32, u32), ui: f64) -> Frame {
    let (w, h) = (units(f64::from(size.0), ui), units(f64::from(size.1), ui));
    let x = screen.0 + (screen.2 as i32 - w) / 2;
    let y = screen.1 + (screen.3 as i32 - h) / 2;
    fitted(
        Frame {
            x,
            y,
            w: w.max(1) as u32,
            h: h.max(1) as u32,
        },
        screen,
        ui,
    )
}

/// The frame after a drag of the header: the same size, `dx` and `dy` further, kept on the screen.
pub fn moved(frame: Frame, dx: i32, dy: i32, screen: Screen, ui: f64) -> Frame {
    fitted(
        Frame {
            x: frame.x.saturating_add(dx),
            y: frame.y.saturating_add(dy),
            ..frame
        },
        screen,
        ui,
    )
}

/// The frame after a drag of an edge or a corner: `edge` has `n`, `s`, `e` and `w` in it for the
/// sides that move. An edge stops at the screen and at the smallest size.
pub fn resized(frame: Frame, edge: &str, dx: i32, dy: i32, screen: Screen, ui: f64) -> Frame {
    let lim = Limits::of(screen, ui, frame.w);
    let (mut left, mut top) = (frame.x, frame.y);
    let (mut right, mut bottom) = (frame.x + frame.w as i32, frame.y + frame.h as i32);
    if edge.contains('w') {
        left = left
            .saturating_add(dx)
            .max(lim.left)
            .min(right - lim.smallest.0);
    }
    if edge.contains('e') {
        right = right
            .saturating_add(dx)
            .min(lim.right)
            .max(left + lim.smallest.0);
    }
    // How far down the area may go, for the width it has now.
    let lim = Limits::of(screen, ui, (right - left).max(1) as u32);
    if edge.contains('n') {
        top = top
            .saturating_add(dy)
            .max(lim.top)
            .min(bottom - lim.smallest.1);
    }
    if edge.contains('s') {
        bottom = bottom
            .saturating_add(dy)
            .min(lim.bottom)
            .max(top + lim.smallest.1);
    }
    fitted(
        Frame {
            x: left,
            y: top,
            w: (right - left).max(1) as u32,
            h: (bottom - top).max(1) as u32,
        },
        screen,
        ui,
    )
}

/// What the frame covers (spec 19.1): any area, one ratio of width to height that it keeps while
/// it is resized, or a whole screen (MP4 only). Portrait ratios are not offered.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Shape {
    #[default]
    Free,
    Square,
    FourThree,
    ThreeTwo,
    Full,
}

impl Shape {
    /// The name the settings file and the pages know it by.
    pub fn name(self) -> &'static str {
        match self {
            Shape::Free => "free",
            Shape::Square => "1:1",
            Shape::FourThree => "4:3",
            Shape::ThreeTwo => "3:2",
            Shape::Full => "full",
        }
    }

    pub fn named(name: &str) -> Option<Shape> {
        [
            Shape::Free,
            Shape::Square,
            Shape::FourThree,
            Shape::ThreeTwo,
            Shape::Full,
        ]
        .into_iter()
        .find(|shape| shape.name() == name)
    }

    /// The shape for a format: Full screen is offered for an MP4 only, so it is Free for a GIF.
    pub fn for_format(self, format: Format) -> Shape {
        match (self, format) {
            (Shape::Full, Format::Gif) => Shape::Free,
            _ => self,
        }
    }

    /// Width and height of the ratio; none when free or a whole screen.
    fn ratio(self) -> Option<(i64, i64)> {
        match self {
            Shape::Free | Shape::Full => None,
            Shape::Square => Some((1, 1)),
            Shape::FourThree => Some((4, 3)),
            Shape::ThreeTwo => Some((3, 2)),
        }
    }
}

/// The frame made to the shape, after a resize by `edge` (`dx`, `dy` units) or, with an empty
/// `edge`, when the shape is chosen (the width is kept). A side that is dragged sets the other
/// one; a corner follows the way the pointer moved more. The size stays inside the screen and
/// above the smallest, and the side that was not dragged stays where it was.
pub fn shaped(
    frame: Frame,
    edge: &str,
    (dx, dy): (i32, i32),
    shape: Shape,
    screen: Screen,
    ui: f64,
) -> Frame {
    let Some((a, b)) = shape.ratio() else {
        return frame;
    };
    let lim = Limits::of(screen, ui, frame.w);
    let room = (
        i64::from((lim.right - lim.left).max(1)),
        i64::from((lim.bottom - lim.top).max(1)),
    );
    let smallest = (i64::from(lim.smallest.0), i64::from(lim.smallest.1));
    let (w, h) = (i64::from(frame.w), i64::from(frame.h));
    // The widths that give a height the screen and the smallest size allow.
    let least = smallest.0.max((smallest.1 * a + b - 1) / b);
    let most = room.0.min(room.1 * a / b);
    let side = edge.contains('e') || edge.contains('w');
    let upright = edge.contains('n') || edge.contains('s');
    let by_height = match (side, upright) {
        (false, true) => true,
        (true, true) => i64::from(dy).abs() * a > i64::from(dx).abs() * b,
        _ => false,
    };
    let wanted = if by_height { h * a / b } else { w };
    let width = if least > most {
        most.max(1)
    } else {
        wanted.clamp(least, most)
    };
    let height = ((width * b + a / 2) / a).max(1);
    let x = if edge.contains('w') {
        frame.x + frame.w as i32 - width as i32
    } else {
        frame.x
    };
    let y = if edge.contains('n') {
        frame.y + frame.h as i32 - height as i32
    } else {
        frame.y
    };
    fitted(
        Frame {
            x,
            y,
            w: width as u32,
            h: height as u32,
        },
        screen,
        ui,
    )
}

/// A screen with the number of its units that make a logical pixel (1 on a Mac, its own scale on
/// Windows).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Display {
    pub screen: Screen,
    pub ui: f64,
}

/// The smallest area that holds every screen: a frame dragged across screens may be anywhere in it
/// until it is dropped.
pub fn union(displays: &[Display]) -> Option<Screen> {
    let first = displays.first()?.screen;
    let (mut left, mut top) = (first.0, first.1);
    let (mut right, mut bottom) = (first.0 + first.2 as i32, first.1 + first.3 as i32);
    for d in displays {
        left = left.min(d.screen.0);
        top = top.min(d.screen.1);
        right = right.max(d.screen.0 + d.screen.2 as i32);
        bottom = bottom.max(d.screen.1 + d.screen.3 as i32);
    }
    Some((left, top, (right - left) as u32, (bottom - top) as u32))
}

/// How much of the frame's clear area lies on the screen, in square units.
fn overlap(frame: Frame, screen: Screen) -> i64 {
    let across = (frame.x + frame.w as i32).min(screen.0 + screen.2 as i32) - frame.x.max(screen.0);
    let down = (frame.y + frame.h as i32).min(screen.1 + screen.3 as i32) - frame.y.max(screen.1);
    i64::from(across.max(0)) * i64::from(down.max(0))
}

/// The frame dropped where it is: it goes entirely onto the screen that holds most of it (the
/// nearest one if it is on none), with the same size in logical pixels. Gives that screen's
/// number in `displays`. `ui` is the scale the frame was in.
pub fn settled(frame: Frame, displays: &[Display], ui: f64) -> Option<(Frame, usize)> {
    let centre = |f: Frame| {
        (
            f64::from(f.x) + f64::from(f.w) / 2.0,
            f64::from(f.y) + f64::from(f.h) / 2.0,
        )
    };
    let (cx, cy) = centre(frame);
    let distance = |d: &Display| {
        let (sx, sy) = (
            f64::from(d.screen.0) + f64::from(d.screen.2) / 2.0,
            f64::from(d.screen.1) + f64::from(d.screen.3) / 2.0,
        );
        ((cx - sx).powi(2) + (cy - sy).powi(2)) as i64
    };
    let best = (0..displays.len()).max_by_key(|&i| {
        (
            overlap(frame, displays[i].screen),
            // The nearer wins a tie, and a frame on no screen.
            -distance(&displays[i]),
        )
    })?;
    let display = displays[best];
    let scale = if ui > 0.0 { display.ui / ui } else { 1.0 };
    let scaled = Frame {
        w: (f64::from(frame.w) * scale).round().max(1.0) as u32,
        h: (f64::from(frame.h) * scale).round().max(1.0) as u32,
        ..frame
    };
    Some((fitted(scaled, display.screen, display.ui), best))
}

/// How far a dragged window, its corner now at `corner`, is to go on this move, and where the
/// pointer holds it, in units of the screen. `said` is the way the page saw the pointer go.
/// Windows gives the system's `pointer` too: the page's numbers jump where screens of different
/// scaling meet, so after the drag's first move, which tells where the window is held, the
/// pointer itself is followed.
pub fn followed(
    corner: (i32, i32),
    said: (i32, i32),
    pointer: Option<(i32, i32)>,
    grab: Option<(i32, i32)>,
) -> ((i32, i32), Option<(i32, i32)>) {
    match (pointer, grab) {
        (None, _) => (said, None),
        (Some(at), Some(grab)) => (
            (at.0 - grab.0 - corner.0, at.1 - grab.1 - corner.1),
            Some(grab),
        ),
        (Some(at), None) => (
            said,
            Some((at.0 - corner.0 - said.0, at.1 - corner.1 - said.1)),
        ),
    }
}

/// Where the four windows go for a frame, in the order of `LABELS`: the header above the clear
/// area, the bar below it, a strip at each side. None of them is over the clear area.
pub fn placed(frame: Frame, ui: f64) -> [Rect; 4] {
    let (header, bar, side) = (
        units(HEADER, ui) as u32,
        units(bar_height(frame.w, ui), ui) as u32,
        units(SIDE, ui),
    );
    let across = frame.w + 2 * side as u32;
    [
        Rect {
            x: frame.x - side,
            y: frame.y - header as i32,
            w: across,
            h: header,
        },
        Rect {
            x: frame.x - side,
            y: frame.y + frame.h as i32,
            w: across,
            h: bar,
        },
        Rect {
            x: frame.x - side,
            y: frame.y,
            w: side as u32,
            h: frame.h,
        },
        Rect {
            x: frame.x + frame.w as i32,
            y: frame.y,
            w: side as u32,
            h: frame.h,
        },
    ]
}

/// What is recorded, from the screen's own top left corner. On Windows one pixel is left off
/// each side: a window's rounded edge could otherwise leave a line of the frame in the picture.
pub fn region_of(frame: Frame, screen: Screen, inset: i32) -> Option<(u32, u32, u32, u32)> {
    let x = frame.x - screen.0 + inset;
    let y = frame.y - screen.1 + inset;
    let w = frame.w as i32 - 2 * inset;
    let h = frame.h as i32 - 2 * inset;
    (x >= 0 && y >= 0 && w > 0 && h > 0).then_some((x as u32, y as u32, w as u32, h as u32))
}

/// The size of the pictures the file will have: the area in the screen's real pixels (`scale`
/// of them to a unit), less `inset` on each side, within the format's limit for the quality.
pub fn file_size(
    frame: Frame,
    scale: f64,
    inset: i32,
    format: Format,
    quality: Quality,
) -> (u32, u32) {
    let pixels = |units: u32| {
        let kept = units.saturating_sub(2 * inset as u32).max(1);
        (f64::from(kept) * scale).round() as u32
    };
    format.working_size(pixels(frame.w), pixels(frame.h), quality)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Closed,
    /// The frame is open and can be moved, resized and closed.
    Open,
    Starting,
    Recording,
    /// The recording is held; the frame stays as it is until Resume or Stop.
    Paused,
    Saving,
}

/// What the pages are told: enough to draw the three parts, nothing of the recording itself.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct View {
    pub phase: &'static str,
    /// The choices of the bar (frames a second, the quality's name, the format's name).
    pub fps: u32,
    pub quality: &'static str,
    pub format: &'static str,
    /// What the frame covers: "free", "1:1", "4:3", "3:2" or "full" (a whole screen).
    pub shape: &'static str,
    /// The screens' sizes in pixels, from the left, and which one the recorder is on.
    pub screens: Vec<(u32, u32)>,
    pub screen: usize,
    /// This computer can make an MP4, so the bar offers it.
    pub mp4: bool,
    /// Sound is chosen for an MP4; and whether it can be had here, so the bar offers it.
    pub sound: bool,
    #[serde(rename = "canSound")]
    pub can_sound: bool,
    /// The size of the clear area, in the unit of the screen.
    pub width: u32,
    pub height: u32,
    /// The size of the pictures in the file, in pixels.
    #[serde(rename = "fileWidth")]
    pub file_width: u32,
    #[serde(rename = "fileHeight")]
    pub file_height: u32,
    pub ms: u64,
    /// About how many bytes the GIF will be.
    pub bytes: u64,
    /// Said in the bar while the GIF is made: the recording ended early (the disk is nearly full).
    pub notice: Option<String>,
    /// While saving: how far the file is made, from 0 to 1.
    pub progress: f64,
    /// What went wrong, for the bar; the frame is open again.
    pub error: Option<String>,
}

#[derive(Default)]
struct Inner {
    phase: Phase,
    frame: Frame,
    screen: Screen,
    /// Units to a logical pixel: 1 on a Mac, the screen's scale on Windows.
    ui: f64,
    /// Every screen, so that the frame can be dragged from one to another.
    displays: Vec<Display>,
    /// The pixels of a picture to a unit of each screen: 2 on a Retina Mac; Windows counts in
    /// pixels, so 1 there.
    pixels: Vec<(Screen, f64)>,
    /// Where the frame was when it was paused: Resume restarts the capture if it moved.
    held_at: Option<(Frame, Screen)>,
    /// The size to open with next time, in logical pixels.
    size: Option<(u32, u32)>,
    /// The choices of the bar, kept in the settings.
    fps: u32,
    quality: Quality,
    format: Format,
    shape: Shape,
    /// Kept while the format is a GIF, which records none (`Job::records_sound`).
    sound: bool,
    /// Full screen: the top left corner of the panel, or of the small control, and the units to
    /// a logical pixel of the screen it is on.
    control_at: (i32, i32),
    control_ui: f64,
    /// Windows, during a drag: where on the dragged window the pointer holds it.
    grab: Option<(i32, i32)>,
    placed: [Option<Rect>; 6],
    ms: u64,
    bytes: u64,
    notice: Option<String>,
    progress: f64,
    error: Option<String>,
}

impl Inner {
    fn full(&self) -> bool {
        self.shape == Shape::Full
    }

    /// What is left off each side of the area: nothing of a whole screen, where no window of the
    /// frame lies beside it.
    fn inset(&self) -> i32 {
        if self.full() { 0 } else { INSET }
    }

    /// The whole of the screen is the area, and the panel is in its middle.
    fn cover_screen(&mut self) {
        let (x, y, w, h) = self.screen;
        self.frame = Frame { x, y, w, h };
        self.grab = None;
        self.control_ui = self.ui;
        self.control_at = rec_full::middle(
            self.screen,
            rec_full::panel_size(self.displays.len(), self.ui),
        );
    }

    /// Full screen is left: the frame comes back in the middle of the screen, at its last size.
    fn uncover_screen(&mut self) {
        let size = self.size.unwrap_or(FIRST_SIZE);
        self.frame = centred(self.screen, size, self.ui);
    }

    /// The panel or the control being dragged takes the size of the screen the pointer is on, so
    /// that it is whole there before it is let go; the pointer stays on the same spot of it.
    fn rescale_under(&mut self, pointer: (i32, i32)) {
        let holds = |(x, y, w, h): Screen| {
            (x..x + w as i32).contains(&pointer.0) && (y..y + h as i32).contains(&pointer.1)
        };
        let (Some(grab), Some(display)) =
            (self.grab, self.displays.iter().find(|d| holds(d.screen)))
        else {
            return;
        };
        let by = display.ui / self.control_ui;
        if (by - 1.0).abs() < 0.001 {
            return;
        }
        let scaled = |v: i32| (f64::from(v) * by).round() as i32;
        let grab = (scaled(grab.0), scaled(grab.1));
        self.grab = Some(grab);
        self.control_ui = display.ui;
        self.control_at = (pointer.0 - grab.0, pointer.1 - grab.1);
    }

    /// The panel or the control was dragged `by` units, the pointer now at `pointer` (Windows),
    /// and `last` let go: it then goes onto one screen. Before Record that screen is the one to be
    /// recorded.
    fn move_control(&mut self, by: (i32, i32), pointer: Option<(i32, i32)>, last: bool) {
        let area = union(&self.displays).unwrap_or(self.screen);
        let open = self.phase == Phase::Open;
        let size = |ui: f64, screens: usize| {
            if open {
                rec_full::panel_size(screens, ui)
            } else {
                rec_full::control_size(ui)
            }
        };
        let screens = self.displays.len();
        self.control_at = (
            self.control_at.0.saturating_add(by.0),
            self.control_at.1.saturating_add(by.1),
        );
        if let Some(pointer) = pointer {
            self.rescale_under(pointer);
        }
        let (w, h) = size(self.control_ui, screens);
        self.control_at = rec_full::inside(self.control_at, (w, h), area);
        if !last {
            return;
        }
        let (x, y) = self.control_at;
        let dropped = settled(Frame { x, y, w, h }, &self.displays, self.control_ui);
        let Some((_, index)) = dropped else {
            return;
        };
        let display = self.displays[index];
        self.control_ui = display.ui;
        self.control_at =
            rec_full::inside(self.control_at, size(display.ui, screens), display.screen);
        if open && display.screen != self.screen {
            self.screen = display.screen;
            self.ui = display.ui;
            self.frame = Frame {
                x: display.screen.0,
                y: display.screen.1,
                w: display.screen.2,
                h: display.screen.3,
            };
        }
    }

    /// Where each window goes, in the order of `LABELS`; `None` is a window that is not shown.
    fn arrangement(&self) -> [Option<Rect>; 6] {
        if !self.full() {
            let [top, bar, left, right] = placed(self.frame, self.ui);
            return [Some(top), Some(bar), Some(left), Some(right), None, None];
        }
        let [left, right, north, south] = rec_full::border(self.screen, self.ui);
        let (top, bar) = if matches!(self.phase, Phase::Closed | Phase::Open) {
            let [top, bar] = rec_full::panel(self.control_at, self.displays.len(), self.control_ui);
            (Some(top), bar)
        } else {
            let (x, y) = self.control_at;
            let (w, h) = rec_full::control_size(self.control_ui);
            (None, Rect { x, y, w, h })
        };
        [
            top,
            Some(bar),
            Some(left),
            Some(right),
            Some(north),
            Some(south),
        ]
    }

    /// Drops the frame on the screen that holds most of it.
    fn settle(&mut self) {
        if let Some((frame, index)) = settled(self.frame, &self.displays, self.ui) {
            let display = self.displays[index];
            self.frame = frame;
            self.screen = display.screen;
            self.ui = display.ui;
        }
    }

    fn view(&self) -> View {
        let scale = self
            .pixels
            .iter()
            .find(|(screen, _)| *screen == self.screen)
            .map_or(1.0, |(_, scale)| *scale);
        let (file_width, file_height) =
            file_size(self.frame, scale, self.inset(), self.format, self.quality);
        let pixels = |screen: Screen| {
            let scale = self
                .pixels
                .iter()
                .find(|(other, _)| *other == screen)
                .map_or(1.0, |(_, scale)| *scale);
            (
                (f64::from(screen.2) * scale).round() as u32,
                (f64::from(screen.3) * scale).round() as u32,
            )
        };
        View {
            phase: match self.phase {
                Phase::Closed | Phase::Open => "ready",
                Phase::Starting => "starting",
                Phase::Recording => "recording",
                Phase::Paused => "paused",
                Phase::Saving => "saving",
            },
            fps: self.fps,
            quality: self.quality.name(),
            format: self.format.name(),
            shape: self.shape.name(),
            screens: self.displays.iter().map(|d| pixels(d.screen)).collect(),
            screen: self
                .displays
                .iter()
                .position(|d| d.screen == self.screen)
                .unwrap_or(0),
            mp4: mp4enc::available(),
            sound: self.sound,
            can_sound: can_sound(),
            width: self.frame.w,
            height: self.frame.h,
            file_width,
            file_height,
            ms: self.ms,
            bytes: self.bytes,
            notice: self.notice.clone(),
            progress: self.progress,
            error: self.error.clone(),
        }
    }
}

/// The recording's state, managed by the app.
#[derive(Default)]
pub struct Rec {
    inner: Mutex<Inner>,
    /// What the recording thread is told: Stop (also when the app quits) and Pause, and how much
    /// it has recorded.
    control: recorder::Control,
}

impl Rec {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Ends a recording that is going on and throws it away, for the app's quit (spec 19.2): the
    /// recording thread is told to stop and given a moment to drop its file (Windows cannot
    /// delete an open one), then every file of a recording that is left is removed.
    pub fn discard(&self) {
        self.lock().phase = Phase::Closed;
        self.control.stop.store(true, Ordering::SeqCst);
        wait_until_let_go(&self.control.running, QUIT_WAITS);
        sweep_leftovers();
    }

    fn reset_control(&self) {
        self.control.stop.store(false, Ordering::Relaxed);
        self.control.pause.store(false, Ordering::Relaxed);
        self.control.recorded_ms.store(0, Ordering::Relaxed);
        self.control.set_retarget(None);
    }
}

/// Tells every page how things are.
fn announce(app: &AppHandle) {
    let view = app.state::<Rec>().lock().view();
    // Windows: while the frame is ready, a click on any part of it takes the keyboard, so that
    // Esc closes it; from Record on a click takes none from the app that is being recorded.
    #[cfg(windows)]
    for label in &LABELS[..FRAME_PARTS] {
        if let Some(window) = app.get_webview_window(label) {
            let _ = window.set_focusable(view.phase == "ready");
        }
    }
    let _ = app.emit(EVENT, view);
}

/// **Record** was clicked, so the keyboard is the frame's: it goes to the window under the
/// middle of the clear area, `(x, y)` in pixels, which is what is about to be recorded.
#[cfg(windows)]
fn give_keyboard_back((x, y): (i32, i32)) {
    use ::windows::Win32::Foundation::{HWND, POINT};
    use ::windows::Win32::System::Threading::GetCurrentProcessId;
    use ::windows::Win32::UI::WindowsAndMessaging::{
        GA_ROOT, GetAncestor, GetForegroundWindow, GetWindowThreadProcessId, SetForegroundWindow,
        WindowFromPoint,
    };
    let ours = |window: HWND| {
        let mut process = 0;
        // SAFETY: `process` lives through the call; a window that is gone gives 0.
        unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
        // SAFETY: it has no arguments.
        process == unsafe { GetCurrentProcessId() }
    };
    // SAFETY: these take and give window handles by value and no pointers; a handle that is
    // gone or null is refused by the call that gets it.
    unsafe {
        if !ours(GetForegroundWindow()) {
            return;
        }
        let under = GetAncestor(WindowFromPoint(POINT { x, y }), GA_ROOT);
        if !under.is_invalid() && !ours(under) {
            let _ = SetForegroundWindow(under);
        }
    }
}

/// A window with its place and size, in the way each system counts: a Mac in points (logical),
/// Windows in pixels (physical).
fn put(window: &WebviewWindow, rect: Rect, old: Option<Rect>) {
    let size_changed = old.is_none_or(|o| (o.w, o.h) != (rect.w, rect.h));
    let place_changed = old.is_none_or(|o| (o.x, o.y) != (rect.x, rect.y));
    // The size first: on macOS a change of size keeps the bottom edge.
    if cfg!(target_os = "macos") {
        if size_changed {
            let _ = window.set_size(LogicalSize::new(f64::from(rect.w), f64::from(rect.h)));
        }
        if place_changed {
            let _ = window.set_position(LogicalPosition::new(f64::from(rect.x), f64::from(rect.y)));
        }
    } else if size_changed || place_changed {
        put_in_pixels(window, (rect.x, rect.y, rect.w, rect.h));
    }
}

/// Moves the windows to where the frame, or the full screen's panel or control, says.
fn place_all(app: &AppHandle, rec: &Rec) {
    let mut inner = rec.lock();
    let rects = inner.arrangement();
    for (i, label) in LABELS.iter().enumerate() {
        let Some(rect) = rects[i] else {
            continue;
        };
        if let Some(window) = app.get_webview_window(label) {
            put(&window, rect, inner.placed[i]);
            inner.placed[i] = Some(rect);
        }
    }
}

/// The windows made to fit the choice: the two more that the border of a whole screen has, and,
/// for a whole screen, all of them kept out of the picture and the border letting clicks through.
/// (A Mac leaves the app's windows out of a recording by itself.)
fn dress(app: &AppHandle) -> Result<(), String> {
    let full = app.state::<Rec>().lock().full();
    for label in LABELS {
        let window = match app.get_webview_window(label) {
            Some(window) => window,
            None if full => open_part(app, label)?,
            None => continue,
        };
        let _ = window.set_content_protected(full);
        if label != TOP && label != BOTTOM {
            let _ = window.set_ignore_cursor_events(full);
        }
    }
    Ok(())
}

fn open_part(app: &AppHandle, label: &str) -> Result<WebviewWindow, String> {
    let builder = WebviewWindowBuilder::new(app, label, WebviewUrl::App(PAGE.into()))
        .title("Screen recorder")
        .decorations(false)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .shadow(false)
        // The header is given the focus when the frame opens, so that Esc closes it. Windows:
        // each part takes it on a click too, while the frame is ready (see `announce`). Mac:
        // only the header can, until another app is used; see `handle_event`.
        .focused(false)
        .focusable((cfg!(windows) && label != NORTH && label != SOUTH) || label == TOP)
        .accept_first_mouse(true)
        .visible_on_all_workspaces(true)
        .visible(false);
    // Owned by the header, the other parts are not windows of their own in Alt+Tab.
    #[cfg(windows)]
    let builder = match app.get_webview_window(TOP) {
        Some(top) if label != TOP => builder.owner(&top).map_err(|error| error.to_string())?,
        _ => builder,
    };
    builder.build().map_err(|error| error.to_string())
}

/// What the pointer watcher needs to know of the frame (`rec_pointer`).
#[cfg(target_os = "macos")]
fn pointer_look(app: &AppHandle) -> crate::rec_pointer::Look {
    let rec = app.state::<Rec>();
    let inner = rec.lock();
    match inner.phase {
        Phase::Closed => crate::rec_pointer::Look::Gone,
        Phase::Open if !inner.full() => crate::rec_pointer::Look::Open {
            frame: inner.frame,
            ui: inner.ui,
        },
        _ => crate::rec_pointer::Look::Fixed,
    }
}

/// Shows the windows that have a place, or hides them all (for the Save dialog). One that is as
/// it should be is left alone: showing it again could take the keyboard.
fn show_all(app: &AppHandle, shown: bool) {
    // The lock is let go before the windows are asked: their answers come from the main thread.
    let rects = app.state::<Rec>().lock().arrangement();
    for (label, rect) in LABELS.iter().zip(rects) {
        if let Some(window) = app.get_webview_window(label) {
            let wanted = shown && rect.is_some();
            if window.is_visible().is_ok_and(|visible| visible == wanted) {
                continue;
            }
            let _ = if wanted { window.show() } else { window.hide() };
            if wanted {
                capture::above_menu_bar(&window);
                capture::over_full_screen_apps(&window);
            }
        }
    }
}

/// The frame goes, the claim on the screen is given up, and My desk comes back.
fn close_all(app: &AppHandle) {
    let rec = app.state::<Rec>();
    {
        let mut inner = rec.lock();
        if inner.phase == Phase::Closed {
            return;
        }
        // What was chosen and the size are kept for next time.
        settings::store(app).set_recording(
            app,
            inner.fps,
            inner.quality.name(),
            inner.format.name(),
            inner.shape.name(),
            inner.size,
        );
        *inner = Inner::default();
    }
    release_stop_keys(app);
    rec.reset_control();
    for label in LABELS {
        if let Some(window) = app.get_webview_window(label) {
            let _ = window.destroy();
        }
    }
    app.state::<Shots>().end();
    open_notes_window(app);
}

/// What `rec_open` tells the page.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum Opened {
    Ready,
    /// The permission is missing (Mac); the page says what to do.
    Denied,
    /// A capture or a recording is already going on.
    Busy,
    Failed,
}

/// From the film button in My desk: checks the permission, hides My desk, and opens the frame in
/// the middle of the screen My desk is on.
#[tauri::command]
pub async fn rec_open(
    app: AppHandle,
    window: Window,
    shots: State<'_, Shots>,
    rec: State<'_, Rec>,
) -> Result<Opened, String> {
    if !shots.begin() {
        return Ok(Opened::Busy);
    }
    if !access::allowed() {
        access::ask();
        shots.end();
        return Ok(Opened::Denied);
    }
    let pixels: Vec<(Screen, f64)> = Monitor::all()
        .map(|all| {
            all.iter()
                .filter_map(|monitor| {
                    let screen = (
                        monitor.x().ok()?,
                        monitor.y().ok()?,
                        monitor.width().ok()?,
                        monitor.height().ok()?,
                    );
                    let scale = if cfg!(target_os = "macos") {
                        f64::from(monitor.scale_factor().ok()?).max(1.0)
                    } else {
                        1.0
                    };
                    Some((screen, scale))
                })
                .collect()
        })
        .unwrap_or_default();
    let found = (|| {
        let (at, size, scale) = (
            window.outer_position().ok()?,
            window.outer_size().ok()?,
            window.scale_factor().ok()?,
        );
        let point = capture::middle(
            (at.x, at.y),
            (size.width, size.height),
            scale,
            cfg!(target_os = "macos"),
        );
        let monitor = Monitor::from_point(point.0, point.1).ok()?;
        let screen = (
            monitor.x().ok()?,
            monitor.y().ok()?,
            monitor.width().ok()?,
            monitor.height().ok()?,
        );
        let ui = if cfg!(target_os = "macos") {
            1.0
        } else {
            f64::from(monitor.scale_factor().ok()?).max(1.0)
        };
        Some((screen, ui))
    })();
    let displays: Vec<Display> = Monitor::all()
        .map(|all| {
            all.iter()
                .filter_map(|monitor| {
                    Some(Display {
                        screen: (
                            monitor.x().ok()?,
                            monitor.y().ok()?,
                            monitor.width().ok()?,
                            monitor.height().ok()?,
                        ),
                        ui: if cfg!(target_os = "macos") {
                            1.0
                        } else {
                            f64::from(monitor.scale_factor().ok()?).max(1.0)
                        },
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let Some((screen, ui)) = found else {
        eprintln!("recording: the window's place is not known");
        shots.end();
        return Ok(Opened::Failed);
    };
    {
        let kept = settings::store(&app).get();
        let size = kept.rec_size.unwrap_or(FIRST_SIZE);
        // An MP4 kept in the settings of a computer that cannot make one is a GIF.
        let format = Format::named(&kept.rec_format)
            .filter(|format| *format != Format::Mp4 || mp4enc::available())
            .unwrap_or_default();
        let shape = Shape::named(&kept.rec_shape)
            .unwrap_or_default()
            .for_format(format);
        let mut inner = rec.lock();
        *inner = Inner {
            phase: Phase::Open,
            frame: shaped(centred(screen, size, ui), "", (0, 0), shape, screen, ui),
            screen,
            ui,
            displays: if displays.iter().any(|d| d.screen == screen) {
                rec_full::ordered(displays)
            } else {
                vec![Display { screen, ui }]
            },
            pixels,
            size: kept.rec_size,
            fps: format.fit_fps(kept.rec_fps),
            quality: Quality::named(&kept.rec_quality).unwrap_or_default(),
            shape,
            format,
            sound: kept.rec_sound,
            ..Inner::default()
        };
        if inner.full() {
            inner.cover_screen();
        }
    }
    for label in &LABELS[..FRAME_PARTS] {
        if let Err(error) = open_part(&app, label) {
            eprintln!("recording: the frame did not open: {error}");
            close_all(&app);
            return Ok(Opened::Failed);
        }
    }
    if let Err(error) = dress(&app) {
        eprintln!("recording: the border did not open: {error}");
        close_all(&app);
        return Ok(Opened::Failed);
    }
    place_all(&app, &rec);
    show_all(&app, true);
    #[cfg(target_os = "macos")]
    crate::rec_pointer::watch(app.clone(), {
        let app = app.clone();
        move || pointer_look(&app)
    });
    // My desk is not in the picture; the second before Record gives it time to leave.
    let _ = window.hide();
    // Opened by mistake, it goes with Esc: the header has the keyboard.
    if let Some(top) = app.get_webview_window(TOP) {
        let _ = top.set_focus();
    }
    Ok(Opened::Ready)
}

/// The pages ask how things are, when they open.
#[tauri::command]
pub async fn rec_status(rec: State<'_, Rec>) -> Result<View, String> {
    Ok(rec.lock().view())
}

/// The header was dragged: `dx` and `dy` are how far the pointer went, in logical pixels. The
/// frame may be anywhere on the desktop while it is dragged; `last` says it was dropped, and it
/// then goes entirely onto one screen. Also while paused, when the capture goes on from the new
/// place at Resume; not while recording.
#[tauri::command]
pub async fn rec_move(
    app: AppHandle,
    rec: State<'_, Rec>,
    dx: f64,
    dy: f64,
    last: bool,
) -> Result<(), String> {
    // Asked before the lock is taken: the answer comes from the main thread.
    let pointer = cfg!(windows)
        .then(|| app.cursor_position().ok())
        .flatten()
        .map(|at| (at.x.round() as i32, at.y.round() as i32));
    {
        let mut inner = rec.lock();
        // A whole screen: the panel or the control moves, also while recording.
        let may = if inner.full() {
            inner.phase != Phase::Closed
        } else {
            matches!(inner.phase, Phase::Open | Phase::Paused)
        };
        if !may || !dx.is_finite() || !dy.is_finite() {
            return Ok(());
        }
        let (ui, corner) = if inner.full() {
            (inner.control_ui, inner.control_at)
        } else {
            (inner.ui, (inner.frame.x, inner.frame.y))
        };
        let said = (units(dx, ui), units(dy, ui));
        let (by, grab) = followed(corner, said, pointer, inner.grab);
        inner.grab = grab;
        if inner.full() {
            inner.move_control(by, pointer, last);
        } else {
            let area = union(&inner.displays).unwrap_or(inner.screen);
            inner.frame = moved(inner.frame, by.0, by.1, area, ui);
            if last {
                inner.settle();
            }
        }
        if last {
            inner.grab = None;
        }
    }
    place_all(&app, &rec);
    if last {
        announce(&app);
    }
    Ok(())
}

/// An edge or a corner was dragged (`edge` is some of `n`, `s`, `e`, `w`).
#[tauri::command]
pub async fn rec_resize(
    app: AppHandle,
    rec: State<'_, Rec>,
    edge: String,
    dx: f64,
    dy: f64,
) -> Result<(), String> {
    {
        let mut inner = rec.lock();
        if inner.phase != Phase::Open || inner.full() || !dx.is_finite() || !dy.is_finite() {
            return Ok(());
        }
        let ui = inner.ui;
        let (dx, dy) = (units(dx, ui), units(dy, ui));
        let free = resized(inner.frame, &edge, dx, dy, inner.screen, ui);
        inner.frame = shaped(free, &edge, (dx, dy), inner.shape, inner.screen, ui);
        let (w, h) = (inner.frame.w, inner.frame.h);
        inner.size = Some((
            (f64::from(w) / ui).round() as u32,
            (f64::from(h) / ui).round() as u32,
        ));
    }
    place_all(&app, &rec);
    announce(&app);
    Ok(())
}

/// The choices of the bar, before Record: frames a second, the names of the quality, the
/// format and the shape, and whether an MP4 gets the computer's sound.
#[tauri::command]
pub async fn rec_set(
    app: AppHandle,
    rec: State<'_, Rec>,
    fps: u32,
    quality: String,
    format: String,
    shape: String,
    sound: bool,
) -> Result<(), String> {
    let (Some(quality), Some(format), Some(shape), true) = (
        Quality::named(&quality),
        Format::named(&format),
        Shape::named(&shape),
        FPS_CHOICES.contains(&fps),
    ) else {
        return Err("not a choice of the bar".into());
    };
    if format == Format::Mp4 && !mp4enc::available() {
        return Err("this computer cannot make an MP4".into());
    }
    let mut took_screen = false;
    // A rate the format does not offer becomes the nearest one it does (5 in an MP4, 30 in a GIF).
    let fps = format.fit_fps(fps);
    {
        let mut inner = rec.lock();
        if inner.phase != Phase::Open {
            return Err("the frame is not ready".into());
        }
        inner.fps = fps;
        inner.quality = quality;
        inner.format = format;
        inner.sound = sound;
        settings::store(&app).set_recording_sound(&app, sound);
        let shape = shape.for_format(format);
        let was_full = inner.full();
        if shape == Shape::Full && !was_full {
            // A frame left across two screens is dropped on one of them first.
            inner.settle();
        }
        inner.shape = shape;
        if inner.full() {
            if !was_full {
                inner.cover_screen();
                took_screen = true;
            }
        } else {
            if was_full {
                inner.uncover_screen();
            }
            // A shape chosen sets the frame to it, keeping the width; the size is kept for next
            // time.
            let (screen, ui) = (inner.screen, inner.ui);
            inner.frame = shaped(inner.frame, "", (0, 0), shape, screen, ui);
            let (w, h) = (inner.frame.w, inner.frame.h);
            inner.size = Some((
                (f64::from(w) / ui).round() as u32,
                (f64::from(h) / ui).round() as u32,
            ));
        }
        let size = inner.size;
        settings::store(&app).set_recording(
            &app,
            fps,
            quality.name(),
            format.name(),
            shape.name(),
            size,
        );
    }
    // A shape chosen moves and resizes the windows; a whole screen changes which are shown.
    dress(&app)?;
    place_all(&app, &rec);
    show_all(&app, true);
    // Windows: a part of the border takes the keyboard as it is shown; Esc stays the recorder's.
    if took_screen && let Some(top) = app.get_webview_window(TOP) {
        let _ = top.set_focus();
    }
    announce(&app);
    Ok(())
}

/// A screen was chosen by its number, before Record, for a whole screen.
#[tauri::command]
pub async fn rec_screen(app: AppHandle, rec: State<'_, Rec>, index: usize) -> Result<(), String> {
    {
        let mut inner = rec.lock();
        if inner.phase != Phase::Open || !inner.full() {
            return Ok(());
        }
        let Some(display) = inner.displays.get(index).copied() else {
            return Err("no such screen".into());
        };
        inner.screen = display.screen;
        inner.ui = display.ui;
        inner.cover_screen();
    }
    place_all(&app, &rec);
    announce(&app);
    Ok(())
}

/// **OK** under a message of something that went wrong: the choices come back.
#[tauri::command]
pub async fn rec_dismiss(app: AppHandle, rec: State<'_, Rec>) -> Result<(), String> {
    {
        let mut inner = rec.lock();
        if inner.phase != Phase::Open {
            return Ok(());
        }
        inner.error = None;
    }
    announce(&app);
    Ok(())
}

/// **Record**: after a second the recording starts; at **Stop**, or after the format's longest
/// time, the file is made and the Save dialog opens. `name` is what the dialog starts with, without the extension.
#[tauri::command]
pub async fn rec_start(app: AppHandle, rec: State<'_, Rec>, name: String) -> Result<(), String> {
    let (frame, screen, fps, quality, format, sound, inset, full) = {
        let mut inner = rec.lock();
        if inner.phase != Phase::Open {
            return Err("the frame is not ready".into());
        }
        if inner.full() {
            // The panel gives way to the small control.
            inner.control_ui = inner.ui;
            inner.control_at = rec_full::below(inner.screen, inner.ui);
        } else {
            // A frame left across two screens is dropped on one of them first.
            inner.settle();
        }
        inner.phase = Phase::Starting;
        inner.grab = None;
        inner.ms = 0;
        inner.bytes = 0;
        inner.notice = None;
        inner.progress = 0.0;
        inner.error = None;
        (
            inner.frame,
            inner.screen,
            inner.fps,
            inner.quality,
            inner.format,
            inner.sound && can_sound(),
            inner.inset(),
            inner.full(),
        )
    };
    rec.reset_control();
    place_all(&app, &rec);
    show_all(&app, true);
    // A full screen app may cover the control: the keys stop the recording too.
    if full {
        take_stop_keys(&app);
    }
    // In a whole screen the panel was in the middle and may not have gone yet: a point above it.
    #[cfg(windows)]
    give_keyboard_back((
        frame.x + frame.w as i32 / 2,
        frame.y + frame.h as i32 / if full { 4 } else { 2 },
    ));
    announce(&app);
    if !disk::enough_to_start(disk::free_bytes(&std::env::temp_dir())) {
        return fail(
            &app,
            &format!(
                "There is not enough room on the disk to record: {} MB must be free.",
                disk::START_NEEDS / (1024 * 1024)
            ),
        );
    }
    let Some(region) = region_of(frame, screen, inset) else {
        return fail(&app, "The frame is too small to record.");
    };
    let job = Job {
        on_monitor: (frame.x + frame.w as i32 / 2, frame.y + frame.h as i32 / 2),
        region,
        fps,
        quality,
        format,
        sound,
    };
    tauri::async_runtime::spawn(run(app, job, shot::safe_name(&name)));
    Ok(())
}

/// The keys that stop a recording of a whole screen: Ctrl+Shift+R, or Cmd+Ctrl+R on a Mac, as
/// the ones that open the recorder from My desk.
fn stop_keys() -> Shortcut {
    let held = if cfg!(target_os = "macos") {
        Modifiers::SUPER | Modifiers::CONTROL
    } else {
        Modifiers::CONTROL | Modifiers::SHIFT
    };
    Shortcut::new(Some(held), Code::KeyR)
}

/// Takes them for the length of the recording, from every program. Another program may have them:
/// the control still stops.
fn take_stop_keys(app: &AppHandle) {
    let taken = app
        .global_shortcut()
        .on_shortcut(stop_keys(), |app, _, event| {
            let rec = app.state::<Rec>();
            if event.state == ShortcutState::Pressed
                && matches!(rec.lock().phase, Phase::Recording | Phase::Paused)
            {
                rec.control.stop.store(true, Ordering::Relaxed);
            }
        });
    if taken.is_err() {
        eprintln!("recording: the stop keys are taken by another program");
    }
}

fn release_stop_keys(app: &AppHandle) {
    if app.global_shortcut().is_registered(stop_keys()) {
        let _ = app.global_shortcut().unregister(stop_keys());
    }
}

/// **Stop**.
#[tauri::command]
pub async fn rec_stop(rec: State<'_, Rec>) -> Result<(), String> {
    if matches!(rec.lock().phase, Phase::Recording | Phase::Paused) {
        rec.control.stop.store(true, Ordering::Relaxed);
    }
    Ok(())
}

/// **Pause**: the frames stop and the clock stands still; the frame stays locked.
#[tauri::command]
pub async fn rec_pause(app: AppHandle, rec: State<'_, Rec>) -> Result<(), String> {
    {
        let mut inner = rec.lock();
        if inner.phase != Phase::Recording {
            return Ok(());
        }
        inner.phase = Phase::Paused;
        inner.held_at = Some((inner.frame, inner.screen));
        rec.control.pause.store(true, Ordering::Relaxed);
    }
    announce(&app);
    Ok(())
}

/// **Resume**: the recording goes on into the same file, from where the screen is now.
#[tauri::command]
pub async fn rec_resume(app: AppHandle, rec: State<'_, Rec>) -> Result<(), String> {
    {
        let mut inner = rec.lock();
        if inner.phase != Phase::Paused {
            return Ok(());
        }
        // The frame may have been moved while paused: the capture then goes on from there.
        if inner.held_at != Some((inner.frame, inner.screen)) {
            let frame = inner.frame;
            let inset = inner.inset();
            let Some(region) = region_of(frame, inner.screen, inset) else {
                return Err("The frame is not on the screen.".into());
            };
            rec.control.set_retarget(Some(recorder::Target {
                on_monitor: (frame.x + frame.w as i32 / 2, frame.y + frame.h as i32 / 2),
                region,
            }));
        }
        inner.held_at = None;
        inner.phase = Phase::Recording;
        rec.control.pause.store(false, Ordering::Relaxed);
    }
    announce(&app);
    Ok(())
}

/// The **x** of the header: only while nothing is being recorded or saved.
#[tauri::command]
pub async fn rec_close(app: AppHandle, rec: State<'_, Rec>) -> Result<(), String> {
    if rec.lock().phase != Phase::Open {
        return Err("a recording is going on".into());
    }
    close_all(&app);
    Ok(())
}

/// Back to a frame that can be used, with `text` in its bar. Always an `Err` for the caller to
/// return; a page that is told by the event shows the text.
fn fail(app: &AppHandle, text: &str) -> Result<(), String> {
    let rec = app.state::<Rec>();
    {
        let mut inner = rec.lock();
        if inner.phase == Phase::Closed {
            return Err(text.to_string());
        }
        inner.phase = Phase::Open;
        inner.error = Some(text.to_string());
        if inner.full() {
            inner.cover_screen();
        }
    }
    release_stop_keys(app);
    place_all(app, &rec);
    show_all(app, true);
    announce(app);
    Err(text.to_string())
}

/// A file in the temporary folder that goes when this does.
struct Temp(PathBuf);

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn temp_name(extension: &str) -> PathBuf {
    std::env::temp_dir().join(format!("{TEMP_PREFIX}{}.{extension}", uuid::Uuid::new_v4()))
}

/// What the files of a recording in the temporary folder start with.
pub const TEMP_PREFIX: &str = "desktop-toolkit-rec-";

/// Waits until `running` is false, at most `limit`; says whether it is.
fn wait_until_let_go(running: &std::sync::atomic::AtomicBool, limit: Duration) -> bool {
    let until = Instant::now() + limit;
    while running.load(Ordering::SeqCst) {
        if Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}

/// Files of recordings that a quit or a crash left behind: removed when the app starts and
/// when it quits.
pub fn sweep_leftovers() {
    sweep_in(&std::env::temp_dir());
}

fn sweep_in(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with(TEMP_PREFIX) {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// The whole run, after Record: the second, the recording, the file, the dialog.
async fn run(app: AppHandle, job: Job, name: String) {
    // Until the GIF is made the frames are in a file that a quit has to wait for.
    let state = app.state::<Rec>();
    let holding = recorder::Running::start(&state.control.running);
    tokio::time::sleep(START_AFTER).await;
    {
        let rec = app.state::<Rec>();
        let mut inner = rec.lock();
        if inner.phase != Phase::Starting {
            return;
        }
        inner.phase = Phase::Recording;
    }
    announce(&app);

    // The clock of the bar is the recorder's, which counts recorded time and not the time paused:
    // a still screen sends no frames to count by.
    {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                tokio::time::sleep(TELL_EVERY).await;
                {
                    let rec = app.state::<Rec>();
                    let mut inner = rec.lock();
                    if !matches!(inner.phase, Phase::Recording | Phase::Paused) {
                        break;
                    }
                    inner.ms = rec.control.recorded_ms.load(Ordering::Relaxed);
                }
                announce(&app);
            }
        });
    }
    let recorded = {
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let rec = app.state::<Rec>();
            recorder::record(&job, &rec.control, |ms, pixels, size| {
                rec.lock().bytes = match job.format {
                    Format::Gif => gifenc::estimated_bytes(pixels, job.quality),
                    Format::Mp4 => {
                        let sound = if job.records_sound() {
                            audio::encoded_bytes(ms)
                        } else {
                            0
                        };
                        mp4enc::estimated_bytes(ms, size, job.fps, job.quality) + sound
                    }
                };
            })
        })
        .await
    };
    release_stop_keys(&app);
    let recording = match recorded {
        Ok(Ok(recording)) => recording,
        Ok(Err(error)) => {
            let _ = fail(&app, &message(&error));
            return;
        }
        Err(_) => {
            let _ = fail(&app, "The recording stopped.");
            return;
        }
    };
    let quitting = app.state::<Rec>().lock().phase == Phase::Closed;
    if quitting {
        return;
    }
    {
        let rec = app.state::<Rec>();
        let mut inner = rec.lock();
        inner.phase = Phase::Saving;
        inner.ms = recording
            .end_ms
            .min(job.format.longest().as_millis() as u64);
        inner.progress = 0.0;
        inner.notice = recording
            .cut_short
            .then(|| format!("Disk nearly full: stopped at {}.", clock(inner.ms)));
    }
    announce(&app);

    let made = {
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || make_file(&app, &job, recording))
    }
    .await;
    drop(holding);
    let file = match made {
        Ok(Ok(file)) => file,
        Ok(Err(error)) => {
            let _ = fail(&app, &message(&error));
            return;
        }
        Err(_) => {
            let _ = fail(&app, "The file could not be made.");
            return;
        }
    };

    // The frame steps aside, so that it does not cover the dialog.
    show_all(&app, false);
    let saved = {
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || save_dialog(&app, &file, &name, job.format))
    }
    .await;
    match saved {
        Ok(Ok(path)) => {
            close_all(&app);
            // My desk says it, with links that need no path (spec 19.5a).
            if let Some(path) = path {
                crate::saved::tell(&app, path);
            }
        }
        Ok(Err(error)) => {
            let _ = fail(&app, &message(&error));
        }
        Err(_) => {
            let _ = fail(&app, "The file could not be saved.");
        }
    }
}

/// A time as the bar shows it: minutes and seconds.
fn clock(ms: u64) -> String {
    format!("{:02}:{:02}", ms / 60_000, ms / 1000 % 60)
}

/// What the bar says for an error text.
fn message(error: &str) -> String {
    if error.len() > 120 {
        "The recording failed.".to_string()
    } else {
        error.to_string()
    }
}

/// Makes the file of a recording (a GIF or an MP4) in a temporary file, telling the pages how far
/// it is.
fn make_file(app: &AppHandle, job: &Job, recording: recorder::Recording) -> Result<Temp, String> {
    let recorder::Recording {
        mut spool,
        end_ms,
        colours,
        mut sound,
        ..
    } = recording;
    let (width, height) = spool.size();
    let delays = spool.delays(end_ms, job.fps);
    let file = Temp(temp_name(job.format.name()));
    let mut told = Instant::now();
    let progress = |done: usize, all: usize| {
        let rec = app.state::<Rec>();
        rec.lock().progress = done as f64 / all.max(1) as f64;
        if told.elapsed() >= TELL_EVERY {
            told = Instant::now();
            announce(app);
        }
    };
    let load = |i: usize, buffer: &mut Vec<u8>| spool.read(i, buffer);
    match job.format {
        Format::Gif => {
            // A GIF cannot say which colours it holds: a wide-gamut screen's pixels are made sRGB.
            let mut load = load;
            let load = |i: usize, buffer: &mut Vec<u8>| {
                load(i, buffer)?;
                if colours == mp4enc::Colours::DisplayP3 {
                    gamut::display_p3_to_srgb(buffer);
                }
                Ok(())
            };
            let out = fs::File::create(&file.0).map_err(|error| disk::io_text(&error))?;
            gifenc::encode(
                std::io::BufWriter::new(out),
                width,
                height,
                job.quality,
                &delays,
                load,
                progress,
            )
            .map_err(|error| error.text())?;
        }
        Format::Mp4 => {
            mp4enc::encode(
                &file.0,
                width,
                height,
                job.fps,
                job.quality,
                colours,
                &delays,
                load,
                progress,
                sound.as_mut(),
            )?;
        }
    }
    Ok(file)
}

/// The Save dialog; the file goes where it says. Cancel keeps nothing.
fn save_dialog(
    app: &AppHandle,
    file: &Temp,
    name: &str,
    format: Format,
) -> Result<Option<PathBuf>, String> {
    let extension = format.name();
    let proposed = format!("{}.{extension}", name.trim_end_matches(".png"));
    // A recording that ended early says so here too: the bar may be gone by now.
    let title = match app.state::<Rec>().lock().notice.clone() {
        Some(notice) => format!("Save recording ({notice})"),
        None => "Save recording".to_string(),
    };
    let mut dialog = app
        .dialog()
        .file()
        .set_title(title)
        .set_file_name(proposed)
        .add_filter(
            match format {
                Format::Gif => "GIF picture",
                Format::Mp4 => "MP4 video",
            },
            &[extension],
        );
    if let Some(folder) = crate::saved::start_folder(app) {
        dialog = dialog.set_directory(folder);
    }
    let Some(chosen) = dialog.blocking_save_file() else {
        return Ok(None);
    };
    let mut path = chosen.into_path().map_err(|error| error.to_string())?;
    if path.extension().is_none() {
        path.set_extension(extension);
    }
    move_file(&file.0, &path).map_err(|error| disk::io_text(&error))?;
    Ok(Some(path))
}

/// A rename, or a copy where the two places are on different disks.
fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    fs::copy(from, to).map(|_| ())
}

/// Called for every window event: a part of the frame that goes in another way than by
/// `rec_close` closes the frame, as long as nothing is being recorded. A header that loses the
/// focus takes none again, so that the app being recorded keeps it from then on.
pub fn handle_event(window: &Window, event: &WindowEvent) {
    // Mac: a click on the header takes the focus only until the first time it is lost.
    #[cfg(not(windows))]
    if window.label() == TOP && matches!(event, WindowEvent::Focused(false)) {
        let _ = window.set_focusable(false);
    }
    if window.label().starts_with(PREFIX) && matches!(event, WindowEvent::Destroyed) {
        let app = window.app_handle();
        if app.state::<Rec>().lock().phase == Phase::Open {
            close_all(app);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quit_waits_for_a_recording_to_let_go_of_its_file() {
        use std::sync::atomic::AtomicBool;
        let running = AtomicBool::new(false);
        assert!(wait_until_let_go(&running, Duration::from_millis(10)));
        std::thread::scope(|scope| {
            let hold = recorder::Running::start(&running);
            scope.spawn(move || {
                std::thread::sleep(Duration::from_millis(100));
                drop(hold);
            });
            assert!(running.load(Ordering::SeqCst));
            assert!(wait_until_let_go(&running, Duration::from_secs(5)));
        });
        // One that never lets go is not waited for for ever.
        running.store(true, Ordering::SeqCst);
        assert!(!wait_until_let_go(&running, Duration::from_millis(60)));
    }

    #[test]
    fn the_sweep_removes_the_files_of_recordings_and_no_others() {
        let dir = std::env::temp_dir().join(format!("{TEMP_PREFIX}sweep-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&dir).unwrap();
        let (raw, gif, other) = (
            dir.join(format!("{TEMP_PREFIX}1.raw")),
            dir.join(format!("{TEMP_PREFIX}2.gif")),
            dir.join("notes.txt"),
        );
        for file in [&raw, &gif, &other] {
            fs::write(file, b"x").unwrap();
        }
        sweep_in(&dir);
        assert!(!raw.exists() && !gif.exists() && other.exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_clock_of_the_notice_is_minutes_and_seconds() {
        assert_eq!(clock(0), "00:00");
        assert_eq!(clock(41_900), "00:41");
        assert_eq!(clock(60_000), "01:00");
    }

    const SCREEN: Screen = (0, 0, 1440, 900);

    fn frame(x: i32, y: i32, w: u32, h: u32) -> Frame {
        Frame { x, y, w, h }
    }

    fn ratio_of(f: Frame) -> f64 {
        f64::from(f.w) / f64::from(f.h)
    }

    #[test]
    fn a_drag_on_windows_follows_the_pointer_after_its_first_move() {
        // A Mac: what the page saw is what counts.
        assert_eq!(followed((100, 100), (5, -3), None, None), ((5, -3), None));
        // The first move says where the window is held.
        let (by, grab) = followed((100, 100), (10, 0), Some((150, 120)), None);
        assert_eq!((by, grab), ((10, 0), Some((40, 20))));
        // Then the pointer counts, however far off the page's numbers are.
        let (by, _) = followed((110, 100), (999, -185), Some((250, 120)), grab);
        assert_eq!(by, (100, 0));
    }

    #[test]
    fn a_panel_dragged_to_another_scale_takes_its_size_under_the_pointer() {
        let mut inner = Inner {
            phase: Phase::Open,
            shape: Shape::Full,
            displays: vec![
                Display {
                    screen: (0, 0, 2560, 1600),
                    ui: 1.5,
                },
                Display {
                    screen: (2560, 0, 1920, 1080),
                    ui: 1.0,
                },
            ],
            screen: (0, 0, 2560, 1600),
            ui: 1.5,
            control_at: (2500, 300),
            control_ui: 1.5,
            grab: Some((300, 30)),
            ..Inner::default()
        };
        // The pointer crosses to the screen at 100 %, the drag not over.
        inner.move_control((300, 0), Some((3100, 330)), false);
        assert_eq!(inner.control_ui, 1.0);
        assert_eq!(inner.grab, Some((200, 20)));
        assert_eq!(inner.control_at, (2900, 310));
        // Still the screen being recorded: that changes at the drop.
        assert_eq!(inner.screen, (0, 0, 2560, 1600));
        inner.move_control((0, 0), Some((3100, 330)), true);
        assert_eq!(inner.screen, (2560, 0, 1920, 1080));
    }

    #[test]
    fn a_whole_screen_is_for_an_mp4_only() {
        assert_eq!(Shape::Full.for_format(Format::Mp4), Shape::Full);
        assert_eq!(Shape::Full.for_format(Format::Gif), Shape::Free);
        assert_eq!(Shape::Square.for_format(Format::Gif), Shape::Square);
    }

    #[test]
    fn the_shapes_are_known_by_their_names() {
        for shape in ["free", "1:1", "4:3", "3:2", "full"] {
            assert_eq!(Shape::named(shape).unwrap().name(), shape);
        }
        assert_eq!(Shape::named("9:16"), None);
        // A shape that is no longer offered, kept in the settings, is free.
        assert_eq!(Shape::named("16:9"), None);
        assert_eq!(Shape::default(), Shape::Free);
    }

    #[test]
    fn a_free_frame_is_left_as_it_is() {
        let f = frame(400, 270, 640, 300);
        assert_eq!(shaped(f, "", (0, 0), Shape::Free, SCREEN, 1.0), f);
        assert_eq!(shaped(f, "se", (9, 9), Shape::Free, SCREEN, 1.0), f);
    }

    #[test]
    fn choosing_a_shape_keeps_the_width_and_the_corner() {
        let f = frame(400, 270, 640, 300);
        let g = shaped(f, "", (0, 0), Shape::ThreeTwo, SCREEN, 1.0);
        assert_eq!((g.x, g.y, g.w, g.h), (400, 270, 640, 427));
        let g = shaped(f, "", (0, 0), Shape::FourThree, SCREEN, 1.0);
        assert_eq!((g.w, g.h), (640, 480));
        let g = shaped(f, "", (0, 0), Shape::Square, SCREEN, 1.0);
        assert_eq!((g.w, g.h), (640, 640));
    }

    #[test]
    fn a_shape_too_tall_for_the_screen_is_made_smaller_not_cut() {
        // Room: 786 high on this screen (900 less the header and the bar).
        let f = frame(300, 100, 1000, 400);
        let g = shaped(f, "", (0, 0), Shape::Square, SCREEN, 1.0);
        assert_eq!((g.w, g.h), (786, 786));
        assert!(g.y + g.h as i32 <= 900 - 80);
    }

    #[test]
    fn a_shape_never_goes_under_the_smallest_width() {
        let f = frame(400, 270, 240, 120);
        let g = shaped(f, "", (0, 0), Shape::ThreeTwo, SCREEN, 1.0);
        assert_eq!((g.w, g.h), (240, 160));
    }

    #[test]
    fn dragging_a_side_sets_the_other_one_and_keeps_the_far_side() {
        let f = frame(400, 270, 640, 360);
        let free = resized(f, "e", 80, 0, SCREEN, 1.0);
        let g = shaped(free, "e", (80, 0), Shape::ThreeTwo, SCREEN, 1.0);
        assert_eq!((g.x, g.y, g.w, g.h), (400, 270, 720, 480));
        let free = resized(f, "s", 0, 90, SCREEN, 1.0);
        let g = shaped(free, "s", (0, 90), Shape::ThreeTwo, SCREEN, 1.0);
        assert_eq!((g.x, g.y, g.h), (400, 270, 450));
        assert!((ratio_of(g) - 3.0 / 2.0).abs() < 0.01);
        // From the left or the top the opposite side stays.
        let free = resized(f, "w", -80, 0, SCREEN, 1.0);
        let g = shaped(free, "w", (-80, 0), Shape::ThreeTwo, SCREEN, 1.0);
        assert_eq!(g.x + g.w as i32, 400 + 640);
        let free = resized(f, "n", 0, -90, SCREEN, 1.0);
        let g = shaped(free, "n", (0, -90), Shape::ThreeTwo, SCREEN, 1.0);
        assert_eq!(g.y + g.h as i32, 270 + 360);
    }

    #[test]
    fn a_corner_follows_the_longer_move_and_can_shrink() {
        let f = frame(400, 270, 640, 360);
        let free = resized(f, "se", -80, 0, SCREEN, 1.0);
        let g = shaped(free, "se", (-80, 0), Shape::ThreeTwo, SCREEN, 1.0);
        assert_eq!(g.w, 560);
        let free = resized(f, "se", 0, 90, SCREEN, 1.0);
        let g = shaped(free, "se", (0, 90), Shape::ThreeTwo, SCREEN, 1.0);
        assert_eq!(g.h, 450);
        let free = resized(f, "nw", -80, -10, SCREEN, 1.0);
        let g = shaped(free, "nw", (-80, -10), Shape::ThreeTwo, SCREEN, 1.0);
        assert_eq!((g.x + g.w as i32, g.y + g.h as i32), (1040, 630));
    }

    #[test]
    fn a_shaped_frame_in_a_scaled_screen_keeps_its_ratio() {
        let screen = (0, 0, 3840, 2160);
        let f = frame(800, 500, 1280, 700);
        let g = shaped(f, "", (0, 0), Shape::ThreeTwo, screen, 2.0);
        assert_eq!((g.w, g.h), (1280, 853));
    }

    #[test]
    fn a_new_frame_is_in_the_middle_of_the_screen() {
        let f = centred(SCREEN, (640, 360), 1.0);
        assert_eq!(f, frame(400, 270, 640, 360));
    }

    #[test]
    fn a_frame_on_a_second_screen_stays_there() {
        let screen = (-1920, 100, 1920, 1080);
        let f = centred(screen, (640, 360), 1.0);
        assert!(f.x >= -1920 && f.x + f.w as i32 <= 0);
        assert!(f.y >= 100 && f.y + f.h as i32 <= 1180);
    }

    #[test]
    fn the_size_is_in_the_units_of_the_screen() {
        let f = centred((0, 0, 3840, 2160), (640, 360), 2.0);
        assert_eq!((f.w, f.h), (1280, 720));
    }

    #[test]
    fn a_drag_cannot_take_the_frame_off_the_screen() {
        let f = frame(400, 270, 640, 360);
        let left = moved(f, -5000, 0, SCREEN, 1.0);
        assert_eq!(left.x, 6);
        let right = moved(f, 5000, 0, SCREEN, 1.0);
        assert_eq!(right.x + right.w as i32, 1440 - 6);
        let up = moved(f, 0, -5000, SCREEN, 1.0);
        assert_eq!(up.y, 34);
        let down = moved(f, 0, 5000, SCREEN, 1.0);
        assert_eq!(down.y + down.h as i32, 900 - 80);
        assert_eq!((down.w, down.h), (640, 360));
    }

    #[test]
    fn a_drag_of_the_header_keeps_the_size() {
        let f = frame(400, 270, 640, 360);
        let g = moved(f, 25, -10, SCREEN, 1.0);
        assert_eq!(g, frame(425, 260, 640, 360));
    }

    #[test]
    fn an_edge_moves_only_its_side() {
        let f = frame(400, 270, 640, 360);
        assert_eq!(
            resized(f, "e", 40, 99, SCREEN, 1.0),
            frame(400, 270, 680, 360)
        );
        assert_eq!(
            resized(f, "w", -40, 99, SCREEN, 1.0),
            frame(360, 270, 680, 360)
        );
        assert_eq!(
            resized(f, "s", 99, 20, SCREEN, 1.0),
            frame(400, 270, 640, 380)
        );
        assert_eq!(
            resized(f, "n", 99, -20, SCREEN, 1.0),
            frame(400, 250, 640, 380)
        );
    }

    #[test]
    fn a_corner_moves_two_sides() {
        let f = frame(400, 270, 640, 360);
        assert_eq!(
            resized(f, "se", 10, 20, SCREEN, 1.0),
            frame(400, 270, 650, 380)
        );
        assert_eq!(
            resized(f, "nw", -10, -20, SCREEN, 1.0),
            frame(390, 250, 650, 380)
        );
    }

    #[test]
    fn the_frame_stops_at_its_smallest_size_and_the_far_side_stays() {
        let f = frame(400, 270, 640, 360);
        let g = resized(f, "w", 5000, 0, SCREEN, 1.0);
        assert_eq!((g.w, g.x + g.w as i32), (240, 1040));
        let g = resized(f, "e", -5000, 0, SCREEN, 1.0);
        assert_eq!((g.w, g.x), (240, 400));
        let g = resized(f, "n", 0, 5000, SCREEN, 1.0);
        assert_eq!((g.h, g.y + g.h as i32), (100, 630));
        let g = resized(f, "s", 0, -5000, SCREEN, 1.0);
        assert_eq!((g.h, g.y), (100, 270));
    }

    #[test]
    fn the_frame_stops_at_the_edges_of_the_screen() {
        let f = frame(400, 270, 640, 360);
        let g = resized(f, "e", 5000, 0, SCREEN, 1.0);
        assert_eq!(g.x + g.w as i32, 1440 - 6);
        let g = resized(f, "s", 0, 5000, SCREEN, 1.0);
        assert_eq!(g.y + g.h as i32, 900 - 80);
        let g = resized(f, "nw", -5000, -5000, SCREEN, 1.0);
        assert_eq!((g.x, g.y), (6, 34));
    }

    #[test]
    fn a_screen_too_small_for_the_smallest_frame_does_not_panic() {
        let f = fitted(frame(0, 0, 10, 10), (0, 0, 300, 200), 1.0);
        assert!(f.w >= 1 && f.h >= 1);
        let _ = resized(f, "nwse", 100, 100, (0, 0, 300, 200), 1.0);
        let _ = moved(f, i32::MAX, i32::MIN, (0, 0, 300, 200), 1.0);
    }

    #[test]
    fn the_four_windows_surround_the_clear_area_and_never_cover_it() {
        let f = frame(400, 270, 640, 360);
        let [top, bottom, left, right] = placed(f, 1.0);
        let area = (f.x, f.y, f.x + f.w as i32, f.y + f.h as i32);
        for r in [top, bottom, left, right] {
            let (rx2, ry2) = (r.x + r.w as i32, r.y + r.h as i32);
            let overlaps = r.x < area.2 && rx2 > area.0 && r.y < area.3 && ry2 > area.1;
            assert!(!overlaps, "{r:?} is over the clear area");
        }
        assert_eq!(top.y + top.h as i32, f.y);
        assert_eq!(bottom.y, f.y + f.h as i32);
        assert_eq!(left.x + left.w as i32, f.x);
        assert_eq!(right.x, f.x + f.w as i32);
        // The four make one closed border: the header and the bar are as wide as the strips
        // and the area together.
        assert_eq!(top.w, f.w + 12);
        assert_eq!(bottom.w, f.w + 12);
        assert_eq!((left.h, right.h), (f.h, f.h));
    }

    #[test]
    fn the_windows_are_sized_by_the_screens_scale() {
        let [top, bottom, left, _] = placed(frame(600, 600, 960, 540), 1.5);
        assert_eq!((top.h, bottom.h, left.w), (51, 120, 9));
    }

    #[test]
    fn a_narrow_frame_has_a_higher_bar_and_room_for_it() {
        assert_eq!(bar_height(500, 1.0), BAR);
        assert_eq!(bar_height(499, 1.0), tall_bar());
        assert_eq!(bar_height(750, 1.5), BAR);
        assert_eq!(bar_height(360, 1.5), tall_bar());
        let narrow = moved(frame(400, 270, 240, 360), 0, 5000, SCREEN, 1.0);
        let bar = tall_bar() as u32;
        assert_eq!(narrow.y + narrow.h as i32, 900 - bar as i32);
        assert_eq!(placed(narrow, 1.0)[1].h, bar);
        // Made narrow at the bottom of the screen, the frame goes up to make room.
        let low = frame(400, 900 - 80 - 360, 640, 360);
        let g = resized(low, "e", -500, 0, SCREEN, 1.0);
        assert_eq!((g.w, g.y + g.h as i32), (240, 900 - bar as i32));
    }

    #[test]
    fn the_size_in_the_file_is_the_areas_pixels_made_smaller() {
        let area = frame(0, 0, 1200, 800);
        // A Retina screen: points to pixels first, then the format's limit for the quality.
        assert_eq!(
            file_size(area, 2.0, 0, Format::Mp4, Quality::High),
            (2400, 1600)
        );
        assert_eq!(
            file_size(area, 1.0, 0, Format::Gif, Quality::Medium),
            (1000, 667)
        );
        // Under the limit the file has the area's own pixels, less the inset.
        assert_eq!(
            file_size(frame(0, 0, 642, 529), 1.0, 1, Format::Gif, Quality::Medium),
            (640, 527)
        );
        assert_eq!(
            file_size(area, 1.0, 1, Format::Gif, Quality::High),
            (1000, 666)
        );
    }

    #[test]
    fn the_region_is_counted_from_the_screens_corner() {
        let f = frame(-1520, 370, 640, 360);
        assert_eq!(
            region_of(f, (-1920, 100, 1920, 1080), 0),
            Some((400, 270, 640, 360))
        );
    }

    #[test]
    fn the_region_can_be_one_pixel_inside() {
        let f = frame(400, 270, 640, 360);
        assert_eq!(
            region_of(f, (0, 0, 1440, 900), 1),
            Some((401, 271, 638, 358))
        );
    }

    #[test]
    fn a_region_outside_the_screen_is_none() {
        assert_eq!(
            region_of(frame(-10, 0, 100, 100), (0, 0, 1440, 900), 0),
            None
        );
        assert_eq!(region_of(frame(10, 10, 2, 2), (0, 0, 1440, 900), 1), None);
    }

    fn two_screens() -> Vec<Display> {
        vec![
            Display {
                screen: (0, 0, 1440, 900),
                ui: 1.0,
            },
            Display {
                screen: (1440, 0, 1920, 1080),
                ui: 1.0,
            },
        ]
    }

    #[test]
    fn the_union_of_two_screens_holds_both() {
        assert_eq!(union(&two_screens()), Some((0, 0, 3360, 1080)));
        assert_eq!(union(&[]), None);
        let below = [
            Display {
                screen: (0, 0, 100, 100),
                ui: 1.0,
            },
            Display {
                screen: (-50, 100, 100, 100),
                ui: 1.0,
            },
        ];
        assert_eq!(union(&below), Some((-50, 0, 150, 200)));
    }

    #[test]
    fn a_frame_dragged_across_two_screens_may_straddle_them() {
        let screens = two_screens();
        let area = union(&screens).unwrap();
        let f = frame(1200, 270, 640, 360);
        let g = moved(f, 100, 0, area, 1.0);
        assert_eq!(g.x, 1300);
        // It stops at the edge of the whole desktop, not of the first screen.
        let h = moved(f, 9000, 0, area, 1.0);
        assert_eq!(h.x + h.w as i32, 3360 - 6);
    }

    #[test]
    fn a_frame_dropped_across_two_screens_goes_to_the_one_with_more_of_it() {
        let screens = two_screens();
        // 440 px on the first screen, 200 on the second.
        let (f, index) = settled(frame(1000, 270, 640, 360), &screens, 1.0).unwrap();
        assert_eq!(index, 0);
        assert_eq!(f.x + f.w as i32, 1440 - 6);
        // 200 px on the first, 440 on the second.
        let (f, index) = settled(frame(1240, 270, 640, 360), &screens, 1.0).unwrap();
        assert_eq!(index, 1);
        assert_eq!(f.x, 1440 + 6);
        assert_eq!((f.w, f.h), (640, 360));
    }

    #[test]
    fn a_frame_on_no_screen_goes_to_the_nearest() {
        let screens = [
            Display {
                screen: (0, 0, 1000, 800),
                ui: 1.0,
            },
            Display {
                screen: (1500, 0, 1000, 800),
                ui: 1.0,
            },
        ];
        let (_, index) = settled(frame(1000, 270, 480, 300), &screens, 1.0).unwrap();
        assert_eq!(index, 0);
        let (_, index) = settled(frame(1020, 270, 480, 300), &screens, 1.0).unwrap();
        assert_eq!(index, 1);
    }

    #[test]
    fn the_size_in_logical_pixels_is_kept_on_a_screen_of_another_scale() {
        let screens = [
            Display {
                screen: (0, 0, 1920, 1080),
                ui: 1.0,
            },
            Display {
                screen: (1920, 0, 2880, 1620),
                ui: 1.5,
            },
        ];
        let (f, index) = settled(frame(2200, 300, 640, 360), &screens, 1.0).unwrap();
        assert_eq!(index, 1);
        assert_eq!((f.w, f.h), (960, 540));
        // And back.
        let (f, index) = settled(frame(100, 300, 960, 540), &screens, 1.5).unwrap();
        assert_eq!(index, 0);
        assert_eq!((f.w, f.h), (640, 360));
    }

    #[test]
    fn dropping_changes_nothing_for_one_screen() {
        let one = [Display {
            screen: SCREEN,
            ui: 1.0,
        }];
        let f = frame(400, 270, 640, 360);
        assert_eq!(settled(f, &one, 1.0), Some((f, 0)));
        assert_eq!(settled(f, &[], 1.0), None);
    }

    #[test]
    fn the_view_says_ready_until_record() {
        let mut inner = Inner {
            phase: Phase::Open,
            frame: frame(0, 0, 640, 360),
            ..Inner::default()
        };
        assert_eq!(inner.view().phase, "ready");
        assert_eq!((inner.view().width, inner.view().height), (640, 360));
        inner.phase = Phase::Starting;
        assert_eq!(inner.view().phase, "starting");
        inner.phase = Phase::Recording;
        assert_eq!(inner.view().phase, "recording");
        inner.phase = Phase::Saving;
        assert_eq!(inner.view().phase, "saving");
    }

    #[test]
    fn a_long_error_is_not_put_in_the_bar() {
        assert_eq!(message("no picture"), "no picture");
        assert_eq!(message(&"x".repeat(300)), "The recording failed.");
    }

    #[test]
    fn a_temporary_file_goes_with_its_guard() {
        let path = temp_name("gif");
        fs::write(&path, b"x").unwrap();
        assert!(path.exists());
        drop(Temp(path.clone()));
        assert!(!path.exists());
    }

    #[test]
    fn a_file_is_moved_with_its_content() {
        let from = temp_name("gif");
        let to = temp_name("gif");
        fs::write(&from, b"GIF89a").unwrap();
        move_file(&from, &to).unwrap();
        assert_eq!(fs::read(&to).unwrap(), b"GIF89a");
        assert!(!from.exists());
        let _ = fs::remove_file(&to);
    }
}
