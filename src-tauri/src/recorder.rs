//! Screen recording, the part that has no window (spec 19, technical design 21.3): frames from
//! `xcap` are made the size of the file, the pointer is drawn where the system leaves it out
//! (Windows), a frame like the one before is dropped, and the rest is kept in a temporary file
//! until `gifenc` makes the GIF at the end. Nothing here is logged but numbers.

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use xcap::image::{RgbaImage, imageops};
use xcap::{CaptureRegion, Monitor, VideoRecorderOptions};

use crate::gifenc::{self, Quality};

/// The frame rates the bar offers (spec 19.1), and the one it starts with.
pub const FPS_CHOICES: [u32; 4] = [5, 8, 10, 15];
pub const FPS_DEFAULT: u32 = 8;

/// The longest recording (spec 19.2).
pub const LONGEST: Duration = Duration::from_secs(60);

/// What to record. The region is in `xcap`'s monitor units (points on a Mac, pixels on
/// Windows), from the monitor's own top left corner.
#[derive(Debug, Clone, Copy)]
pub struct Job {
    /// A point on the monitor to record, as `capture.rs` finds a screen.
    pub on_monitor: (i32, i32),
    pub region: (u32, u32, u32, u32),
    pub fps: u32,
    pub quality: Quality,
}

/// The frames kept so far, in a temporary file: all of one size, one after the other, so that
/// one is read at its place. Deleted when this is dropped.
pub struct Spool {
    file: File,
    path: PathBuf,
    width: u32,
    height: u32,
    /// When each kept frame came, in milliseconds from the first.
    times: Vec<u64>,
}

impl Spool {
    pub fn create(width: u32, height: u32) -> io::Result<Spool> {
        let path = std::env::temp_dir().join(format!(
            "{}{}.raw",
            crate::rec::TEMP_PREFIX,
            uuid::Uuid::new_v4()
        ));
        let file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path)?;
        Ok(Spool {
            file,
            path,
            width,
            height,
            times: Vec::new(),
        })
    }

    #[cfg(test)]
    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    pub fn len(&self) -> usize {
        self.times.len()
    }

    fn frame_bytes(&self) -> u64 {
        u64::from(self.width) * u64::from(self.height) * 4
    }

    pub fn append(&mut self, rgba: &[u8], at_ms: u64) -> io::Result<()> {
        if rgba.len() as u64 != self.frame_bytes() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "a frame of the wrong size",
            ));
        }
        self.file.seek(SeekFrom::End(0))?;
        self.file.write_all(rgba)?;
        self.times.push(at_ms);
        Ok(())
    }

    pub fn read(&mut self, index: usize, into: &mut Vec<u8>) -> io::Result<()> {
        into.resize(self.frame_bytes() as usize, 0);
        self.file
            .seek(SeekFrom::Start(index as u64 * self.frame_bytes()))?;
        self.file.read_exact(into)
    }

    /// How long each kept frame is shown: until the next one, the last one until `end_ms`
    /// (and at least one frame's time, `1000 / fps`).
    pub fn delays(&self, end_ms: u64, fps: u32) -> Vec<u32> {
        delays_from(&self.times, end_ms, fps)
    }
}

impl Drop for Spool {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

pub fn delays_from(times: &[u64], end_ms: u64, fps: u32) -> Vec<u32> {
    let one = 1000 / fps.max(1);
    times
        .iter()
        .enumerate()
        .map(|(i, &t)| {
            let next = times.get(i + 1).copied().unwrap_or(end_ms);
            (next.saturating_sub(t) as u32).max(if i + 1 == times.len() { one } else { 1 })
        })
        .collect()
}

/// What `record` ended with.
// `received` and `busy_ms` are numbers for the debug start and the tests.
#[cfg_attr(not(debug_assertions), allow(dead_code))]
pub struct Recording {
    pub spool: Spool,
    /// Frames `xcap` gave, kept or not.
    pub received: usize,
    /// When the last one came, in milliseconds from the first.
    pub end_ms: u64,
    /// Time spent making frames ready (scaling and comparing), in milliseconds.
    pub busy_ms: u64,
}

/// Records until `stop` is set or [`LONGEST`] has passed. `tick(milliseconds, kept)` is called
/// for each frame that comes.
pub fn record(
    job: &Job,
    stop: &AtomicBool,
    mut tick: impl FnMut(u64, usize),
) -> Result<Recording, String> {
    let monitor =
        Monitor::from_point(job.on_monitor.0, job.on_monitor.1).map_err(|e| e.to_string())?;
    let (x, y, w, h) = job.region;
    let options = VideoRecorderOptions::default()
        .fps(job.fps)
        .region(CaptureRegion {
            x,
            y,
            width: w,
            height: h,
        })
        .captures_cursor(true)
        .channel_capacity(4);
    // The system sends a frame only when something on the screen changes, so a still screen
    // gives one frame and then none: the end is the clock's, not the last frame's.
    let created = std::time::Instant::now();
    let (recorder, frames) = monitor
        .video_recorder_with_options(options)
        .map_err(|e| e.to_string())?;
    recorder.start().map_err(|e| e.to_string())?;

    let outcome = (|| {
        let mut spool: Option<Spool> = None;
        let mut last = Vec::new();
        let (mut first, mut end_ms, mut received) = (None::<Duration>, 0u64, 0usize);
        let mut busy = Duration::ZERO;
        loop {
            // Time on the recorder's clock since the first frame, which is also when the film starts.
            let clock = created.elapsed().saturating_sub(first.unwrap_or_default());
            if stop.load(Ordering::Relaxed) || clock >= LONGEST {
                end_ms = end_ms.max(clock.as_millis() as u64);
                break;
            }
            let frame = match frames.recv_timeout(Duration::from_millis(100)) {
                Ok(frame) => frame,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            };
            let began = std::time::Instant::now();
            received += 1;
            let started = *first.get_or_insert(frame.timestamp);
            let at_ms = frame.timestamp.saturating_sub(started).as_millis() as u64;
            end_ms = end_ms.max(at_ms);
            if frame.raw.is_empty() {
                return Err("This screen shows more colours than a GIF can (HDR).".to_string());
            }
            let image = RgbaImage::from_raw(frame.width, frame.height, frame.raw)
                .ok_or_else(|| "a frame of the wrong size".to_string())?;
            let mut image = image;
            if let Some(at) = pointer_in(&monitor, job.region) {
                let scale = monitor.scale_factor().unwrap_or(1.0);
                draw_pointer(&mut image, at.0, at.1, scale.round().max(1.0) as u32);
            }
            let (ww, wh) = gifenc::working_size(image.width(), image.height(), job.quality);
            let ready = if (ww, wh) == (image.width(), image.height()) {
                image
            } else {
                imageops::resize(&image, ww, wh, imageops::FilterType::Triangle)
            };
            if spool.is_none() {
                spool = Some(Spool::create(ww, wh).map_err(|e| e.to_string())?);
            }
            let Some(kept) = spool.as_mut() else { continue };
            let (sw, sh) = kept.size();
            let rgba = if ready.dimensions() == (sw, sh) {
                ready.into_raw()
            } else {
                imageops::resize(&ready, sw, sh, imageops::FilterType::Triangle).into_raw()
            };
            if kept.len() == 0 || !gifenc::same_frame(&last, &rgba) {
                kept.append(&rgba, at_ms).map_err(|e| e.to_string())?;
                last = rgba;
            }
            busy += began.elapsed();
            tick(at_ms, kept.len());
        }
        let spool = spool.ok_or_else(|| "nothing was recorded".to_string())?;
        Ok(Recording {
            spool,
            received,
            end_ms,
            busy_ms: busy.as_millis() as u64,
        })
    })();
    let _ = recorder.stop();
    outcome
}

/// Where the pointer is in the picture of the region, in the picture's pixels. Only Windows
/// asks: `xcap` leaves the pointer out there, and a Mac draws it into the frames.
#[cfg(windows)]
fn pointer_in(monitor: &Monitor, region: (u32, u32, u32, u32)) -> Option<(i32, i32)> {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let mut at = POINT::default();
    unsafe { GetCursorPos(&mut at).ok()? };
    Some((
        at.x - monitor.x().ok()? - region.0 as i32,
        at.y - monitor.y().ok()? - region.1 as i32,
    ))
}

#[cfg(not(windows))]
fn pointer_in(_monitor: &Monitor, _region: (u32, u32, u32, u32)) -> Option<(i32, i32)> {
    None
}

/// The arrow: `X` black, `.` white, its tip at the top left.
const ARROW: [&str; 17] = [
    "X",
    "XX",
    "X.X",
    "X..X",
    "X...X",
    "X....X",
    "X.....X",
    "X......X",
    "X.......X",
    "X........X",
    "X.....XXXXX",
    "X..X..X",
    "X.X X..X",
    "XX  X..X",
    "X    X..X",
    "     X..X",
    "      XX",
];

/// Draws the arrow with its tip at (`x`, `y`), `scale` times as big. Any part outside the
/// picture is left out.
pub fn draw_pointer(image: &mut RgbaImage, x: i32, y: i32, scale: u32) {
    let scale = scale.max(1) as i32;
    for (row, line) in ARROW.iter().enumerate() {
        for (col, c) in line.chars().enumerate() {
            let colour = match c {
                'X' => [0, 0, 0, 255],
                '.' => [255, 255, 255, 255],
                _ => continue,
            };
            for dy in 0..scale {
                for dx in 0..scale {
                    let (px, py) = (x + col as i32 * scale + dx, y + row as i32 * scale + dy);
                    if px >= 0
                        && py >= 0
                        && (px as u32) < image.width()
                        && (py as u32) < image.height()
                    {
                        image.put_pixel(px as u32, py as u32, xcap::image::Rgba(colour));
                    }
                }
            }
        }
    }
}

/// A debug build started with `DESKNOTES_REC_DEBUG=<path without an extension>` records, 3
/// seconds after it starts, the middle of the main screen for 5 seconds, writes the GIF as
/// `<path>-<quality>.gif` and, to measure the compression against, `<path>-plain.gif`, prints
/// the numbers and quits. Also `DESKNOTES_REC_SECONDS`, `_FPS`, `_QUALITY` (low, medium,
/// high), `_SIZE` (`640x360`, in screen units) and `_WAIT`. Not in a release build.
#[cfg(debug_assertions)]
pub fn debug_from_env(app: &tauri::AppHandle) {
    let Ok(prefix) = std::env::var("DESKNOTES_REC_DEBUG") else {
        return;
    };
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(error) = debug_run(&prefix) {
            eprintln!("rec debug: {error}");
        }
        app.exit(0);
    });
}

#[cfg(debug_assertions)]
fn debug_run(prefix: &str) -> Result<(), String> {
    fn number(name: &str, default: u64) -> u64 {
        std::env::var(name)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    }
    if !crate::capture::access::allowed() {
        crate::capture::access::ask();
        return Err("no Screen Recording permission".into());
    }
    let quality = match std::env::var("DESKNOTES_REC_QUALITY").as_deref() {
        Ok("low") => Quality::Low,
        Ok("high") => Quality::High,
        _ => Quality::Medium,
    };
    let (sw, sh) = std::env::var("DESKNOTES_REC_SIZE")
        .ok()
        .and_then(|v| {
            let (a, b) = v.split_once('x')?;
            Some((a.parse::<u32>().ok()?, b.parse::<u32>().ok()?))
        })
        .unwrap_or((640, 360));
    let fps = number("DESKNOTES_REC_FPS", 8) as u32;
    std::thread::sleep(Duration::from_secs(number("DESKNOTES_REC_WAIT", 3)));

    let monitor = Monitor::all()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|m| m.is_primary().unwrap_or(false))
        .ok_or("no main screen")?;
    let (mw, mh) = (
        monitor.width().map_err(|e| e.to_string())?,
        monitor.height().map_err(|e| e.to_string())?,
    );
    let (w, h) = (sw.min(mw), sh.min(mh));
    let job = Job {
        on_monitor: (
            monitor.x().map_err(|e| e.to_string())? + 1,
            monitor.y().map_err(|e| e.to_string())? + 1,
        ),
        region: ((mw - w) / 2, (mh - h) / 2, w, h),
        fps,
        quality,
    };
    let stop = AtomicBool::new(false);
    let seconds = number("DESKNOTES_REC_SECONDS", 5);
    let mut recording = std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_secs(seconds));
            stop.store(true, Ordering::Relaxed);
        });
        record(&job, &stop, |_, _| {})
    })?;
    let (width, height) = recording.spool.size();
    let delays = recording.spool.delays(recording.end_ms, fps);
    eprintln!(
        "rec debug: {} s, {} frames received ({:.1} a second), {} kept, picture {}x{}, {} ms of work",
        recording.end_ms / 1000,
        recording.received,
        recording.received as f64 * 1000.0 / recording.end_ms.max(1) as f64,
        recording.spool.len(),
        width,
        height,
        recording.busy_ms,
    );

    if std::env::var("DESKNOTES_REC_KEEP").is_ok() {
        // The frames and their delays, for `measure_a_kept_clip` below.
        let mut raw =
            io::BufWriter::new(File::create(format!("{prefix}.raw")).map_err(|e| e.to_string())?);
        let mut buf = Vec::new();
        for i in 0..recording.spool.len() {
            recording
                .spool
                .read(i, &mut buf)
                .map_err(|e| e.to_string())?;
            raw.write_all(&buf).map_err(|e| e.to_string())?;
        }
        raw.flush().map_err(|e| e.to_string())?;
        let list: Vec<String> = delays.iter().map(u32::to_string).collect();
        fs::write(
            format!("{prefix}.txt"),
            format!("{width} {height} {fps} {}", list.join(" ")),
        )
        .map_err(|e| e.to_string())?;
    }

    let name = match quality {
        Quality::Low => "low",
        Quality::Medium => "medium",
        Quality::High => "high",
    };
    let began = std::time::Instant::now();
    let file = File::create(format!("{prefix}-{name}.gif")).map_err(|e| e.to_string())?;
    let stats = gifenc::encode(
        io::BufWriter::new(file),
        width,
        height,
        quality,
        &delays,
        |i, buf| recording.spool.read(i, buf),
        |_, _| {},
    )
    .map_err(|e| e.to_string())?;
    eprintln!(
        "rec debug: compressed {name}: {} frames written of {}, {} bytes, {} ms",
        stats.written,
        stats.given,
        stats.bytes,
        began.elapsed().as_millis()
    );

    let began = std::time::Instant::now();
    let file = File::create(format!("{prefix}-plain.gif")).map_err(|e| e.to_string())?;
    let bytes = gifenc::encode_plain(
        io::BufWriter::new(file),
        width,
        height,
        &delays,
        |i, buf| recording.spool.read(i, buf),
    )
    .map_err(|e| e.to_string())?;
    eprintln!(
        "rec debug: plain (a palette for each whole frame): {} frames, {bytes} bytes, {} ms",
        delays.len(),
        began.elapsed().as_millis()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Run by hand on a clip kept by a debug start (`DESKNOTES_REC_KEEP=1`):
    /// `DESKNOTES_REC_RAW=<prefix> cargo test --release measure_a_kept_clip -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn measure_a_kept_clip() {
        let Ok(prefix) = std::env::var("DESKNOTES_REC_RAW") else {
            return;
        };
        let head = fs::read_to_string(format!("{prefix}.txt")).unwrap();
        let mut numbers = head.split_whitespace().map(|n| n.parse::<u32>().unwrap());
        let (w, h, _fps) = (
            numbers.next().unwrap(),
            numbers.next().unwrap(),
            numbers.next().unwrap(),
        );
        let delays: Vec<u32> = numbers.collect();
        let raw = fs::read(format!("{prefix}.raw")).unwrap();
        let size = (w * h * 4) as usize;
        let load = |i: usize, buf: &mut Vec<u8>| {
            buf.clear();
            buf.extend_from_slice(&raw[i * size..(i + 1) * size]);
            Ok(())
        };
        let plain = gifenc::encode_plain(io::sink(), w, h, &delays, load).unwrap();
        eprintln!(
            "frames {} of {w}x{h}; plain (a palette for each frame, whole frames): {plain} bytes",
            delays.len()
        );
        for quality in [Quality::Low, Quality::Medium, Quality::High] {
            for only_changes in [false, true] {
                let began = std::time::Instant::now();
                // With `DESKNOTES_REC_WRITE` set the clips are kept, to look at them.
                let out: Box<dyn Write> = if std::env::var("DESKNOTES_REC_WRITE").is_ok() {
                    let name = format!(
                        "{prefix}-{quality:?}{}.gif",
                        if only_changes { "" } else { "-whole" }
                    );
                    Box::new(File::create(name).unwrap())
                } else {
                    Box::new(io::sink())
                };
                let stats =
                    gifenc::encode_with(out, w, h, quality, only_changes, &delays, load, |_, _| {})
                        .unwrap();
                eprintln!(
                    "{quality:?} {} colours, {}: {} frames, {} bytes ({:.0} % of plain), {} ms",
                    quality.colours(),
                    if only_changes {
                        "changed box only"
                    } else {
                        "whole frames"
                    },
                    stats.written,
                    stats.bytes,
                    stats.bytes as f64 * 100.0 / plain as f64,
                    began.elapsed().as_millis()
                );
            }
        }
    }

    #[test]
    fn each_frame_is_shown_until_the_next_and_the_last_for_a_frames_time() {
        assert_eq!(delays_from(&[0, 120, 500], 700, 8), vec![120, 380, 200]);
        // A last frame at the very end still has the time of one frame.
        assert_eq!(delays_from(&[0, 100], 100, 8), vec![100, 125]);
        assert_eq!(delays_from(&[], 100, 8), Vec::<u32>::new());
    }

    #[test]
    fn the_spool_gives_back_each_frame_and_its_file_goes_with_it() {
        let mut spool = Spool::create(2, 1).unwrap();
        let path = spool.path().to_path_buf();
        spool.append(&[1, 2, 3, 4, 5, 6, 7, 8], 0).unwrap();
        spool.append(&[9, 10, 11, 12, 13, 14, 15, 16], 125).unwrap();
        assert!(spool.append(&[1, 2, 3], 250).is_err());
        let mut buf = Vec::new();
        spool.read(1, &mut buf).unwrap();
        assert_eq!(buf, [9, 10, 11, 12, 13, 14, 15, 16]);
        spool.read(0, &mut buf).unwrap();
        assert_eq!(buf, [1, 2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(spool.len(), 2);
        assert!(path.exists());
        drop(spool);
        assert!(!path.exists());
    }

    #[test]
    fn the_arrow_is_drawn_from_its_tip_and_not_outside_the_picture() {
        let mut image = RgbaImage::from_pixel(30, 30, xcap::image::Rgba([7, 7, 7, 255]));
        draw_pointer(&mut image, 10, 10, 1);
        assert_eq!(
            image.get_pixel(10, 10).0,
            [0, 0, 0, 255],
            "the tip is black"
        );
        assert_eq!(
            image.get_pixel(11, 12).0,
            [255, 255, 255, 255],
            "inside it is white"
        );
        assert_eq!(
            image.get_pixel(9, 9).0,
            [7, 7, 7, 255],
            "nothing before the tip"
        );
        // Partly off the picture, wholly off it, and twice as big: none of them panics.
        draw_pointer(&mut image, 25, 25, 2);
        draw_pointer(&mut image, -50, -50, 1);
        draw_pointer(&mut image, 100, 100, 3);
        assert_eq!(image.get_pixel(0, 0).0, [7, 7, 7, 255]);
    }

    #[test]
    fn a_bigger_arrow_covers_a_block_of_pixels_for_each_one() {
        let mut image = RgbaImage::from_pixel(40, 40, xcap::image::Rgba([7, 7, 7, 255]));
        draw_pointer(&mut image, 5, 5, 2);
        for (x, y) in [(5, 5), (6, 5), (5, 6), (6, 6)] {
            assert_eq!(image.get_pixel(x, y).0, [0, 0, 0, 255]);
        }
    }
}
