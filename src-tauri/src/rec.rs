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
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, PhysicalPosition, PhysicalSize,
    State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Window, WindowEvent,
};
use tauri_plugin_dialog::DialogExt;
use xcap::Monitor;

use crate::capture::{self, Shots, access};
use crate::gifenc::{self, Quality};
use crate::recorder::{self, FPS_CHOICES, Job, LONGEST};
use crate::settings;
use crate::shot;
use crate::windows::open_notes_window;

/// The four windows' labels start with this (the window-state plugin and the capability file
/// know it by this).
pub const PREFIX: &str = "rec-";
const TOP: &str = "rec-top";
const BOTTOM: &str = "rec-bottom";
const LEFT: &str = "rec-left";
const RIGHT: &str = "rec-right";
const LABELS: [&str; 4] = [TOP, BOTTOM, LEFT, RIGHT];

/// The page that all four show; it reads its window's label to know which part it is.
const PAGE: &str = "rec.html";
/// The name the event that tells the pages what is going on goes by.
const EVENT: &str = "rec-state";

/// Sizes in logical pixels (one on a Mac point; on Windows scaled by the screen).
const HEADER: f64 = 34.0;
const BAR: f64 = 48.0;
const SIDE: f64 = 4.0;
const SMALLEST_WIDTH: f64 = 480.0;
const SMALLEST_HEIGHT: f64 = 100.0;
const FIRST_SIZE: (u32, u32) = (640, 360);

/// Record waits this long, so that the mouse can leave the button (spec 19.2).
const START_AFTER: Duration = Duration::from_secs(1);
/// How often the pages are told the time and the number of frames.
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

impl Limits {
    /// The clear area stays far enough from each edge for the header, the bar and the strips,
    /// which are all on the same screen.
    fn of(screen: Screen, ui: f64) -> Limits {
        let (sx, sy, sw, sh) = (screen.0, screen.1, screen.2 as i32, screen.3 as i32);
        Limits {
            left: sx + units(SIDE, ui),
            top: sy + units(HEADER, ui),
            right: sx + sw - units(SIDE, ui),
            bottom: sy + sh - units(BAR, ui),
            smallest: (units(SMALLEST_WIDTH, ui), units(SMALLEST_HEIGHT, ui)),
        }
    }
}

/// The frame made to fit the screen and the smallest size. A screen too small for the smallest
/// size wins over it, so nothing here can panic.
pub fn fitted(frame: Frame, screen: Screen, ui: f64) -> Frame {
    let lim = Limits::of(screen, ui);
    let room = ((lim.right - lim.left).max(1), (lim.bottom - lim.top).max(1));
    let w = (frame.w as i32).max(lim.smallest.0).min(room.0);
    let h = (frame.h as i32).max(lim.smallest.1).min(room.1);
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
    let lim = Limits::of(screen, ui);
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

/// Where the four windows go for a frame, in the order of `LABELS`: the header above the clear
/// area, the bar below it, a strip at each side. None of them is over the clear area.
pub fn placed(frame: Frame, ui: f64) -> [Rect; 4] {
    let (header, bar, side) = (
        units(HEADER, ui) as u32,
        units(BAR, ui) as u32,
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Closed,
    /// The frame is open and can be moved, resized and closed.
    Open,
    Starting,
    Recording,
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
    /// The size of the clear area, in the unit of the screen.
    pub width: u32,
    pub height: u32,
    pub ms: u64,
    pub frames: usize,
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
    /// The size to open with next time, in logical pixels.
    size: Option<(u32, u32)>,
    /// The choices of the bar, kept in the settings.
    fps: u32,
    quality: Quality,
    placed: [Option<Rect>; 4],
    ms: u64,
    frames: usize,
    progress: f64,
    error: Option<String>,
}

impl Inner {
    fn view(&self) -> View {
        View {
            phase: match self.phase {
                Phase::Closed | Phase::Open => "ready",
                Phase::Starting => "starting",
                Phase::Recording => "recording",
                Phase::Saving => "saving",
            },
            fps: self.fps,
            quality: self.quality.name(),
            format: "gif",
            width: self.frame.w,
            height: self.frame.h,
            ms: self.ms,
            frames: self.frames,
            progress: self.progress,
            error: self.error.clone(),
        }
    }
}

/// The recording's state, managed by the app.
#[derive(Default)]
pub struct Rec {
    inner: Mutex<Inner>,
    /// Set by Stop (and when the app quits) to end the recording.
    stop: AtomicBool,
}

impl Rec {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Ends a recording that is going on, for the app's quit.
    pub fn discard(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Tells every page how things are.
fn announce(app: &AppHandle) {
    let view = app.state::<Rec>().lock().view();
    let _ = app.emit(EVENT, view);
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
    } else {
        if size_changed {
            let _ = window.set_size(PhysicalSize::new(rect.w, rect.h));
        }
        if place_changed {
            let _ = window.set_position(PhysicalPosition::new(rect.x, rect.y));
        }
    }
}

/// Moves the four windows to where `frame` says.
fn place_all(app: &AppHandle, rec: &Rec) {
    let mut inner = rec.lock();
    let rects = placed(inner.frame, inner.ui);
    for (i, label) in LABELS.iter().enumerate() {
        if let Some(window) = app.get_webview_window(label) {
            put(&window, rects[i], inner.placed[i]);
            inner.placed[i] = Some(rects[i]);
        }
    }
}

fn open_part(app: &AppHandle, label: &str) -> Result<WebviewWindow, String> {
    WebviewWindowBuilder::new(app, label, WebviewUrl::App(PAGE.into()))
        .title("Screen recorder")
        .decorations(false)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .shadow(false)
        // The app being recorded keeps the focus as long as it can.
        .focused(false)
        .accept_first_mouse(true)
        .visible_on_all_workspaces(true)
        .visible(false)
        .build()
        .map_err(|error| error.to_string())
}

/// Shows the four windows together, or hides them (for the Save dialog).
fn show_all(app: &AppHandle, shown: bool) {
    for label in LABELS {
        if let Some(window) = app.get_webview_window(label) {
            let _ = if shown { window.show() } else { window.hide() };
            if shown {
                capture::above_menu_bar(&window);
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
        settings::store(app).set_recording(app, inner.fps, inner.quality.name(), inner.size);
        *inner = Inner::default();
    }
    rec.stop.store(false, Ordering::Relaxed);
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
    let Some((screen, ui)) = found else {
        eprintln!("recording: the window's place is not known");
        shots.end();
        return Ok(Opened::Failed);
    };
    {
        let kept = settings::store(&app).get();
        let size = kept.rec_size.unwrap_or(FIRST_SIZE);
        *rec.lock() = Inner {
            phase: Phase::Open,
            frame: centred(screen, size, ui),
            screen,
            ui,
            size: kept.rec_size,
            fps: kept.rec_fps,
            quality: Quality::named(&kept.rec_quality).unwrap_or_default(),
            ..Inner::default()
        };
    }
    for label in LABELS {
        if let Err(error) = open_part(&app, label) {
            eprintln!("recording: the frame did not open: {error}");
            close_all(&app);
            return Ok(Opened::Failed);
        }
    }
    place_all(&app, &rec);
    show_all(&app, true);
    // My desk is not in the picture; the second before Record gives it time to leave.
    let _ = window.hide();
    Ok(Opened::Ready)
}

/// The pages ask how things are, when they open.
#[tauri::command]
pub async fn rec_status(rec: State<'_, Rec>) -> Result<View, String> {
    Ok(rec.lock().view())
}

/// The header was dragged: `dx` and `dy` are how far the pointer went, in logical pixels.
#[tauri::command]
pub async fn rec_move(app: AppHandle, rec: State<'_, Rec>, dx: f64, dy: f64) -> Result<(), String> {
    {
        let mut inner = rec.lock();
        if inner.phase != Phase::Open || !dx.is_finite() || !dy.is_finite() {
            return Ok(());
        }
        let ui = inner.ui;
        inner.frame = moved(inner.frame, units(dx, ui), units(dy, ui), inner.screen, ui);
    }
    place_all(&app, &rec);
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
        if inner.phase != Phase::Open || !dx.is_finite() || !dy.is_finite() {
            return Ok(());
        }
        let ui = inner.ui;
        inner.frame = resized(
            inner.frame,
            &edge,
            units(dx, ui),
            units(dy, ui),
            inner.screen,
            ui,
        );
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

/// The choices of the bar, before Record: frames a second and the quality's name.
#[tauri::command]
pub async fn rec_set(
    app: AppHandle,
    rec: State<'_, Rec>,
    fps: u32,
    quality: String,
) -> Result<(), String> {
    let (Some(quality), true) = (Quality::named(&quality), FPS_CHOICES.contains(&fps)) else {
        return Err("not a choice of the bar".into());
    };
    {
        let mut inner = rec.lock();
        if inner.phase != Phase::Open {
            return Err("the frame is not ready".into());
        }
        inner.fps = fps;
        inner.quality = quality;
        settings::store(&app).set_recording(&app, fps, quality.name(), None);
    }
    announce(&app);
    Ok(())
}

/// **Record**: after a second the recording starts; at **Stop**, or after 60 seconds, the file is
/// made and the Save dialog opens. `name` is what the dialog starts with, without the `.gif`.
#[tauri::command]
pub async fn rec_start(app: AppHandle, rec: State<'_, Rec>, name: String) -> Result<(), String> {
    let (frame, screen, fps, quality) = {
        let mut inner = rec.lock();
        if inner.phase != Phase::Open {
            return Err("the frame is not ready".into());
        }
        inner.phase = Phase::Starting;
        inner.ms = 0;
        inner.frames = 0;
        inner.progress = 0.0;
        inner.error = None;
        (inner.frame, inner.screen, inner.fps, inner.quality)
    };
    rec.stop.store(false, Ordering::Relaxed);
    announce(&app);
    let inset = i32::from(cfg!(windows));
    let Some(region) = region_of(frame, screen, inset) else {
        return fail(&app, "The frame is too small to record.");
    };
    let job = Job {
        on_monitor: (frame.x + frame.w as i32 / 2, frame.y + frame.h as i32 / 2),
        region,
        fps,
        quality,
    };
    tauri::async_runtime::spawn(run(app, job, shot::safe_name(&name)));
    Ok(())
}

/// **Stop**.
#[tauri::command]
pub async fn rec_stop(rec: State<'_, Rec>) -> Result<(), String> {
    if rec.lock().phase == Phase::Recording {
        rec.stop.store(true, Ordering::Relaxed);
    }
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
    }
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

/// Files of recordings that a quit or a crash left behind: removed when the app starts.
pub fn sweep_leftovers() {
    let Ok(entries) = fs::read_dir(std::env::temp_dir()) else {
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

    // The clock of the bar is the wall clock: a still screen sends no frames to count by.
    let began = Instant::now();
    {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                tokio::time::sleep(TELL_EVERY).await;
                {
                    let rec = app.state::<Rec>();
                    let mut inner = rec.lock();
                    if inner.phase != Phase::Recording {
                        break;
                    }
                    inner.ms = began.elapsed().as_millis() as u64;
                }
                announce(&app);
            }
        });
    }
    let recorded = {
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || {
            let rec = app.state::<Rec>();
            recorder::record(&job, &rec.stop, |_, kept| rec.lock().frames = kept)
        })
        .await
    };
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
        inner.ms = inner
            .ms
            .max(recording.end_ms.min(LONGEST.as_millis() as u64));
        inner.progress = 0.0;
    }
    announce(&app);

    let made = {
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || make_gif(&app, &job, recording))
    }
    .await;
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
        tauri::async_runtime::spawn_blocking(move || save_dialog(&app, &file, &name))
    }
    .await;
    match saved {
        Ok(Ok(_)) => close_all(&app),
        Ok(Err(error)) => {
            let _ = fail(&app, &message(&error));
        }
        Err(_) => {
            let _ = fail(&app, "The file could not be saved.");
        }
    }
}

/// What the bar says for an error text.
fn message(error: &str) -> String {
    if error.len() > 120 {
        "The recording failed.".to_string()
    } else {
        error.to_string()
    }
}

/// Makes the GIF of a recording in a temporary file, telling the pages how far it is.
fn make_gif(app: &AppHandle, job: &Job, recording: recorder::Recording) -> Result<Temp, String> {
    let recorder::Recording {
        mut spool, end_ms, ..
    } = recording;
    let (width, height) = spool.size();
    let delays = spool.delays(end_ms, job.fps);
    let file = Temp(temp_name("gif"));
    let out = fs::File::create(&file.0).map_err(|error| error.to_string())?;
    let mut told = Instant::now();
    gifenc::encode(
        std::io::BufWriter::new(out),
        width,
        height,
        job.quality,
        &delays,
        |i, buffer| spool.read(i, buffer),
        |done, all| {
            let rec = app.state::<Rec>();
            rec.lock().progress = done as f64 / all.max(1) as f64;
            if told.elapsed() >= TELL_EVERY {
                told = Instant::now();
                announce(app);
            }
        },
    )
    .map_err(|error| error.to_string())?;
    Ok(file)
}

/// The Save dialog; the file goes where it says. Cancel keeps nothing.
fn save_dialog(app: &AppHandle, file: &Temp, name: &str) -> Result<bool, String> {
    let proposed = format!("{}.gif", name.trim_end_matches(".png"));
    let mut dialog = app
        .dialog()
        .file()
        .set_title("Save recording")
        .set_file_name(proposed)
        .add_filter("GIF picture", &["gif"]);
    if let Ok(pictures) = app.path().picture_dir() {
        dialog = dialog.set_directory(pictures);
    }
    let Some(chosen) = dialog.blocking_save_file() else {
        return Ok(false);
    };
    let mut path = chosen.into_path().map_err(|error| error.to_string())?;
    if path.extension().is_none() {
        path.set_extension("gif");
    }
    move_file(&file.0, &path).map_err(|error| error.to_string())?;
    Ok(true)
}

/// A rename, or a copy where the two places are on different disks.
fn move_file(from: &Path, to: &Path) -> std::io::Result<()> {
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    fs::copy(from, to).map(|_| ())
}

/// Called for every window event: a part of the frame that goes in another way than by
/// `rec_close` closes the frame, as long as nothing is being recorded.
pub fn handle_event(window: &Window, event: &WindowEvent) {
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

    const SCREEN: Screen = (0, 0, 1440, 900);

    fn frame(x: i32, y: i32, w: u32, h: u32) -> Frame {
        Frame { x, y, w, h }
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
        assert_eq!(left.x, 4);
        let right = moved(f, 5000, 0, SCREEN, 1.0);
        assert_eq!(right.x + right.w as i32, 1440 - 4);
        let up = moved(f, 0, -5000, SCREEN, 1.0);
        assert_eq!(up.y, 34);
        let down = moved(f, 0, 5000, SCREEN, 1.0);
        assert_eq!(down.y + down.h as i32, 900 - 48);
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
        assert_eq!((g.w, g.x + g.w as i32), (480, 1040));
        let g = resized(f, "e", -5000, 0, SCREEN, 1.0);
        assert_eq!((g.w, g.x), (480, 400));
        let g = resized(f, "n", 0, 5000, SCREEN, 1.0);
        assert_eq!((g.h, g.y + g.h as i32), (100, 630));
        let g = resized(f, "s", 0, -5000, SCREEN, 1.0);
        assert_eq!((g.h, g.y), (100, 270));
    }

    #[test]
    fn the_frame_stops_at_the_edges_of_the_screen() {
        let f = frame(400, 270, 640, 360);
        let g = resized(f, "e", 5000, 0, SCREEN, 1.0);
        assert_eq!(g.x + g.w as i32, 1440 - 4);
        let g = resized(f, "s", 0, 5000, SCREEN, 1.0);
        assert_eq!(g.y + g.h as i32, 900 - 48);
        let g = resized(f, "nw", -5000, -5000, SCREEN, 1.0);
        assert_eq!((g.x, g.y), (4, 34));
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
        assert_eq!(top.w, f.w + 8);
        assert_eq!(bottom.w, f.w + 8);
        assert_eq!((left.h, right.h), (f.h, f.h));
    }

    #[test]
    fn the_windows_are_sized_by_the_screens_scale() {
        let [top, bottom, left, _] = placed(frame(600, 600, 960, 540), 1.5);
        assert_eq!((top.h, bottom.h, left.w), (51, 72, 6));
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
