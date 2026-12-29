//! Screen recording, the part that has no window (spec 19, technical design 21.3): frames from
//! `xcap` are made the size of the file, the pointer is drawn where the system leaves it out
//! (Windows), a frame like the one before is dropped, and the rest is kept in a temporary file
//! until `gifenc` makes the GIF at the end. Nothing here is logged but numbers.

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use xcap::image::{RgbaImage, imageops};
use xcap::{CaptureRegion, Monitor, VideoRecorderOptions};

use crate::audio::{self, SoundSpool};
use crate::disk;
use crate::gifenc::{self, Quality};

/// The frame rates the bar offers (spec 19.1), and the one it starts with.
/// Every rate that can be kept in the settings; each format offers some of them
/// ([`Format::fps_choices`]).
pub const FPS_CHOICES: [u32; 5] = [5, 8, 10, 15, 30];
pub const FPS_DEFAULT: u32 = 8;

/// The file the recording is made into (spec 19.1).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Format {
    #[default]
    Gif,
    Mp4,
}

impl Format {
    /// The frame rates the bar offers for this format (spec 19.1). A GIF stays at 15 at most
    /// (it is big, and its delays are in hundredths of a second); an MP4 is cheap enough for 30,
    /// and 5 saves it almost nothing, as a still screen costs next to nothing in it.
    pub fn fps_choices(self) -> &'static [u32] {
        match self {
            Format::Gif => &[5, 8, 10, 15],
            Format::Mp4 => &[8, 10, 15, 30],
        }
    }

    /// `fps` if this format offers it, else the nearest rate it does (5 becomes 8 in an MP4, 30
    /// becomes 15 in a GIF), so a choice survives a change of format.
    pub fn fit_fps(self, fps: u32) -> u32 {
        let choices = self.fps_choices();
        if choices.contains(&fps) {
            return fps;
        }
        choices
            .iter()
            .copied()
            .min_by_key(|choice| choice.abs_diff(fps))
            .unwrap_or(FPS_DEFAULT)
    }

    /// How long a recording of this format may be.
    pub fn longest(self) -> Duration {
        match self {
            Format::Gif => LONGEST_GIF,
            Format::Mp4 => LONGEST_MP4,
        }
    }

    /// The name the settings file and the pages know it by; also the file's extension.
    pub fn name(self) -> &'static str {
        match self {
            Format::Gif => "gif",
            Format::Mp4 => "mp4",
        }
    }

    pub fn named(name: &str) -> Option<Format> {
        [Format::Gif, Format::Mp4]
            .into_iter()
            .find(|format| format.name() == name)
    }

    /// The size of the pictures kept: each format's own rule for a quality.
    pub fn working_size(self, width: u32, height: u32, quality: Quality) -> (u32, u32) {
        match self {
            Format::Gif => gifenc::working_size(width, height, quality),
            Format::Mp4 => crate::mp4enc::working_size(width, height, quality),
        }
    }
}

/// How a picture is made smaller: CatmullRom keeps the edges of text sharper than the soft
/// Triangle that a GIF had until 2026-12-23 (and an MP4 until the same day).
const SHRINK: imageops::FilterType = imageops::FilterType::CatmullRom;

/// Whether a picture of size `from` differs from the working size `to` only by the last row
/// and the last column (an MP4's width and height must be even, so a capture of 1437 by 807 is
/// kept at 1436 by 806). Such a picture is cropped: a resize would cost 10 ms a frame at that
/// size, and would soften the text by resampling the whole picture a fraction of a pixel off.
fn is_odd_edge(from: (u32, u32), to: (u32, u32)) -> bool {
    to.0 <= from.0 && to.1 <= from.1 && from.0 - to.0 <= 1 && from.1 - to.1 <= 1
}

/// The longest recording of a GIF, and of an MP4, whose file is much smaller (spec 19.2).
pub const LONGEST_GIF: Duration = Duration::from_secs(60);
pub const LONGEST_MP4: Duration = Duration::from_secs(120);

/// What to record. The region is in `xcap`'s monitor units (points on a Mac, pixels on
/// Windows), from the monitor's own top left corner.
#[derive(Debug, Clone, Copy)]
pub struct Job {
    /// A point on the monitor to record, as `capture.rs` finds a screen.
    pub on_monitor: (i32, i32),
    pub region: (u32, u32, u32, u32),
    pub fps: u32,
    pub quality: Quality,
    pub format: Format,
    /// The computer's sound is asked for. Only an MP4 gets it: see [`Job::records_sound`].
    pub sound: bool,
}

impl Job {
    /// Whether the computer's sound is recorded. A GIF holds none, so for one the capture of
    /// sound is never started, whatever was asked.
    pub fn records_sound(&self) -> bool {
        self.sound && self.format == Format::Mp4
    }
}

/// The frames kept so far, in a temporary file, one after the other, each packed with LZ4 (a
/// frame that does not get smaller is kept as it is), so that one is read at its place from
/// `ends`. Deleted when this is dropped.
pub struct Spool {
    file: File,
    path: PathBuf,
    width: u32,
    height: u32,
    /// Where each kept frame ends in the file; it starts where the one before ends. A frame of
    /// exactly `frame_bytes` is as it came, a shorter one is packed.
    ends: Vec<u64>,
    /// The packed frame being written or read, kept to be used again.
    packed: Vec<u8>,
    /// When each kept frame came, in milliseconds from the first.
    times: Vec<u64>,
    /// The pixels each kept frame writes: the whole picture for the first, then its changed box.
    areas: Vec<u64>,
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
            ends: Vec::new(),
            packed: Vec::new(),
            times: Vec::new(),
            areas: Vec::new(),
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

    /// The pixels of all the kept frames' changed boxes, for the size the GIF will be about.
    pub fn pixels(&self) -> u64 {
        self.areas.iter().sum()
    }

    fn frame_bytes(&self) -> u64 {
        u64::from(self.width) * u64::from(self.height) * 4
    }

    /// Drops the frames that came after `ms`, but never the first.
    pub fn truncate_after(&mut self, ms: u64) -> io::Result<()> {
        let keep = self
            .times
            .iter()
            .take_while(|&&t| t <= ms)
            .count()
            .max(self.times.len().min(1));
        if keep < self.times.len() {
            self.times.truncate(keep);
            self.areas.truncate(keep);
            self.ends.truncate(keep);
            self.file.set_len(self.ends.last().copied().unwrap_or(0))?;
        }
        Ok(())
    }

    /// Keeps a frame; `area` is the pixels of its changed box.
    pub fn append(&mut self, rgba: &[u8], at_ms: u64, area: u64) -> io::Result<()> {
        if rgba.len() as u64 != self.frame_bytes() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "a frame of the wrong size",
            ));
        }
        // A write that fails halfway (a full disk) leaves no half of a frame behind.
        let start = self.ends.last().copied().unwrap_or(0);
        let packed = lz4_flex::block::compress(rgba);
        let bytes = if packed.len() < rgba.len() {
            &packed[..]
        } else {
            rgba
        };
        self.file.seek(SeekFrom::Start(start))?;
        if let Err(error) = self.file.write_all(bytes) {
            let _ = self.file.set_len(start);
            return Err(error);
        }
        self.ends.push(start + bytes.len() as u64);
        self.times.push(at_ms);
        self.areas.push(area);
        Ok(())
    }

    pub fn read(&mut self, index: usize, into: &mut Vec<u8>) -> io::Result<()> {
        let end = *self
            .ends
            .get(index)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no such frame"))?;
        let start = index.checked_sub(1).map_or(0, |before| self.ends[before]);
        into.resize(self.frame_bytes() as usize, 0);
        self.file.seek(SeekFrom::Start(start))?;
        if end - start == self.frame_bytes() {
            return self.file.read_exact(into);
        }
        self.packed.resize((end - start) as usize, 0);
        self.file.read_exact(&mut self.packed)?;
        match lz4_flex::block::decompress_into(&self.packed, into) {
            Ok(size) if size == into.len() => Ok(()),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "a frame of the recording is damaged",
            )),
        }
    }

    /// How many bytes the kept frames take in the file (packed), for the debug start and the tests.
    #[cfg_attr(not(any(debug_assertions, test)), allow(dead_code))]
    pub fn file_bytes(&self) -> u64 {
        self.ends.last().copied().unwrap_or(0)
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
    /// The recording ended before Stop or the longest time, because the disk is nearly full.
    pub cut_short: bool,
    /// What the pixels are written in (of the screen the recording began on), for an MP4's tags.
    pub colours: crate::mp4enc::Colours,
    /// The computer's sound, as long as the recording; none when it was not asked for.
    pub sound: Option<SoundSpool>,
}

/// What the recording thread is told, and tells: the window sets `stop` and `pause`, the thread
/// writes how much it has recorded.
#[derive(Default)]
pub struct Control {
    pub stop: AtomicBool,
    pub pause: AtomicBool,
    /// Milliseconds recorded so far; time spent paused is not counted.
    pub recorded_ms: AtomicU64,
    /// Whether a recording holds its temporary file (see [`Running`]); the quit waits for it.
    pub running: AtomicBool,
    /// Where to record from at the next Resume, when the frame was moved during the pause.
    pub retarget: Mutex<Option<Target>>,
}

/// A new place to record from, as in a [`Job`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pub on_monitor: (i32, i32),
    pub region: (u32, u32, u32, u32),
}

impl Control {
    pub fn set_retarget(&self, target: Option<Target>) {
        *self.retarget.lock().unwrap_or_else(PoisonError::into_inner) = target;
    }

    fn take_retarget(&self) -> Option<Target> {
        self.retarget
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }
}

/// Says that a recording holds its temporary file, until it is dropped: a quit waits for it, as
/// Windows cannot delete an open file. Made before the first frame and let go once the GIF is
/// made (or the recording is thrown away), so the dialog does not keep a quit waiting.
pub struct Running<'a>(&'a AtomicBool);

impl<'a> Running<'a> {
    pub fn start(flag: &'a AtomicBool) -> Running<'a> {
        flag.store(true, Ordering::SeqCst);
        Running(flag)
    }
}

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// How often the free space of the disk is looked at while recording.
const DISK_CHECK_EVERY: Duration = Duration::from_secs(1);

/// A stretch that ends with a click on Pause or Stop loses its last part: the pointer was on its
/// way to the button then.
pub const TRIM_MS: u64 = 400;

/// The clock of a recording that is paused now and then: wall time, less the time spent paused.
/// The frames of a recording are put on it, so that a pause leaves no gap in the GIF.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Timeline {
    /// Where the clock starts, in milliseconds: not 0 after the capture was restarted elsewhere.
    base: u64,
    /// Wall time spent paused so far, in milliseconds.
    skipped: u64,
    /// When the pause that is going on began (wall time, trim included).
    paused_from: Option<u64>,
    /// The recorded time at which the stretch that is going on began; a trim never goes before it.
    stretch_from: u64,
}

impl Timeline {
    /// A clock that starts at `base` (the capture was restarted, wall time and frames begin anew).
    pub fn rebased(base: u64) -> Timeline {
        Timeline {
            base,
            stretch_from: base,
            ..Timeline::default()
        }
    }

    pub fn is_paused(&self) -> bool {
        self.paused_from.is_some()
    }

    /// The time recorded when the wall clock says `wall`: it stands still while paused.
    pub fn recorded(&self, wall: u64) -> u64 {
        self.base
            + self
                .paused_from
                .unwrap_or(wall)
                .saturating_sub(self.skipped)
    }

    /// A frame that came `at` after the first one, on the recorded clock.
    pub fn frame(&self, at: u64) -> u64 {
        self.base + at.saturating_sub(self.skipped)
    }

    /// Pauses at `wall`, giving up the last `trim` of what was recorded (at most half of it).
    /// Gives the time at which the stretch ends: frames after it are to be dropped.
    pub fn pause(&mut self, wall: u64, trim: u64) -> u64 {
        if self.is_paused() {
            return self.recorded(wall);
        }
        let now = self.recorded(wall);
        let trim = trim.min(now.saturating_sub(self.stretch_from) / 2);
        self.paused_from = Some(wall.saturating_sub(trim));
        now - trim
    }

    pub fn resume(&mut self, wall: u64) {
        if let Some(from) = self.paused_from.take() {
            self.skipped += wall.saturating_sub(from);
            self.stretch_from = self.recorded(wall);
        }
    }
}

/// A frame as `xcap` gave it, kept while paused so that Resume starts from what the screen shows.
type Held = (u32, u32, Vec<u8>);

/// Makes a frame the size of the file, draws the pointer, and keeps it unless it equals the
/// one before.
/// Why a frame could not be added: the disk (the file of the frames) or anything else.
enum Failed {
    Disk(io::Error),
    Other(String),
}

impl Failed {
    fn text(self) -> String {
        match self {
            Failed::Disk(error) => disk::io_text(&error),
            Failed::Other(text) => text,
        }
    }
}

/// What a failed `add_frame` means: a disk that fails after some frames were kept ends the
/// recording there (true), any other failure is an error (the frames are of no use then).
fn absorb(added: Result<(), Failed>, spool: &Option<Spool>) -> Result<bool, String> {
    match added {
        Ok(()) => Ok(false),
        Err(Failed::Disk(_)) if spool.as_ref().is_some_and(|kept| kept.len() > 0) => Ok(true),
        Err(failed) => Err(failed.text()),
    }
}

fn add_frame(
    monitor: &Monitor,
    job: &Job,
    region: (u32, u32, u32, u32),
    spool: &mut Option<Spool>,
    last: &mut Vec<u8>,
    (width, height, raw): Held,
    at_ms: u64,
) -> Result<(), Failed> {
    let mut image = RgbaImage::from_raw(width, height, raw)
        .ok_or_else(|| Failed::Other("a frame of the wrong size".to_string()))?;
    if let Some(at) = pointer_in(monitor, region) {
        let scale = monitor.scale_factor().unwrap_or(1.0);
        draw_pointer(&mut image, at.0, at.1, scale.round().max(1.0) as u32);
    }
    let (ww, wh) = job
        .format
        .working_size(image.width(), image.height(), job.quality);
    let ready = if (ww, wh) == (image.width(), image.height()) {
        image
    } else if is_odd_edge((image.width(), image.height()), (ww, wh)) {
        imageops::crop_imm(&image, 0, 0, ww, wh).to_image()
    } else {
        imageops::resize(&image, ww, wh, SHRINK)
    };
    if spool.is_none() {
        *spool = Some(Spool::create(ww, wh).map_err(Failed::Disk)?);
    }
    let Some(kept) = spool.as_mut() else {
        return Ok(());
    };
    let (sw, sh) = kept.size();
    let rgba = if ready.dimensions() == (sw, sh) {
        ready.into_raw()
    } else {
        imageops::resize(&ready, sw, sh, SHRINK).into_raw()
    };
    if kept.len() == 0 || !gifenc::same_frame(last, &rgba) {
        let area = if kept.len() == 0 {
            u64::from(sw) * u64::from(sh)
        } else {
            gifenc::changed_area(last, &rgba, sw as usize)
        };
        kept.append(&rgba, at_ms, area).map_err(Failed::Disk)?;
        *last = rgba;
    }
    Ok(())
}

/// The capture of one place, started.
struct Capture {
    monitor: Monitor,
    recorder: xcap::VideoRecorder,
    frames: xcap::FrameReceiver,
    region: (u32, u32, u32, u32),
    /// When it started: the clock that `wall` time is counted on.
    created: std::time::Instant,
}

fn open_capture(
    on_monitor: (i32, i32),
    region: (u32, u32, u32, u32),
    fps: u32,
) -> Result<Capture, String> {
    let monitor = Monitor::from_point(on_monitor.0, on_monitor.1).map_err(|e| e.to_string())?;
    let (x, y, width, height) = region;
    let options = VideoRecorderOptions::default()
        .fps(fps)
        .region(CaptureRegion {
            x,
            y,
            width,
            height,
        })
        .captures_cursor(true)
        .channel_capacity(4);
    // The system sends a frame only when something on the screen changes, so a still screen
    // gives one frame and then none: the end is the clock's, not the last frame's.
    let before = std::time::Instant::now();
    let (recorder, frames) = monitor
        .video_recorder_with_options(options)
        .map_err(|e| e.to_string())?;
    // A frame's time is counted from a moment inside that call: on a Mac from its start, on
    // Windows from its end, after the screen is opened (87 ms was measured here). A wrong one
    // puts the sound that much after the pictures, and weakens the trim of Pause and Stop.
    let created = if cfg!(windows) {
        std::time::Instant::now()
    } else {
        before
    };
    recorder.start().map_err(|e| e.to_string())?;
    Ok(Capture {
        monitor,
        recorder,
        frames,
        region,
        created,
    })
}

/// Records until `control.stop` is set or the format's longest recorded time has passed; while
/// `control.pause` is set, frames are let go and the clock stands still. A Resume after the
/// frame was moved (`control.retarget`) goes on from the new place into the same recording.
/// `tick(milliseconds, pixels, size)` (the pixels the kept frames write, and the size of a picture
/// kept, for the size of the file) is called for each frame that is kept or looked at.
pub fn record(
    job: &Job,
    control: &Control,
    mut tick: impl FnMut(u64, u64, (u32, u32)),
) -> Result<Recording, String> {
    let mut capture = open_capture(job.on_monitor, job.region, job.fps)?;
    let colours = crate::mp4enc::colours_of(&capture.monitor);
    let longest = job.format.longest().as_millis() as u64;
    let (pieces, heard) = std::sync::mpsc::channel::<audio::Piece>();
    // A sound that cannot be taken stops the recording before it starts.
    let listening = job
        .records_sound()
        .then(|| audio::start(pieces))
        .transpose()?;

    let outcome = (|| {
        let mut sound = match &listening {
            Some(_) => Some(SoundSpool::create().map_err(|e| disk::io_text(&e))?),
            None => None,
        };
        let mut spool: Option<Spool> = None;
        let mut last = Vec::new();
        let mut timeline = Timeline::default();
        let mut held: Option<Held> = None;
        let (mut first, mut received) = (None::<Duration>, 0usize);
        let mut busy = Duration::ZERO;
        let mut cut_short = false;
        let mut checked = std::time::Instant::now();
        let end_ms;
        loop {
            // Wall time since the first frame, which is also when the film starts.
            let wall = capture
                .created
                .elapsed()
                .saturating_sub(first.unwrap_or_default());
            let wall = wall.as_millis() as u64;
            let recorded = timeline.recorded(wall);
            control.recorded_ms.store(recorded, Ordering::Relaxed);
            // Before Pause or Resume is acted on: these pieces came under the state as it is.
            while let Ok(piece) = heard.try_recv() {
                let Some(first) = first else { continue };
                if timeline.is_paused() {
                    continue;
                }
                let ended = piece
                    .ended
                    .saturating_duration_since(capture.created)
                    .saturating_sub(first);
                let ended = audio::frames_of_ms(timeline.recorded(ended.as_millis() as u64));
                let length = (piece.samples.len() / audio::FRAME_BYTES) as i64;
                if let Some(sound) = sound.as_mut()
                    && sound.add(ended as i64 - length, &piece.samples).is_err()
                {
                    cut_short = true;
                }
            }
            if control.stop.load(Ordering::Relaxed) {
                // From Pause the end is already trimmed; from a run the pointer's walk to Stop goes.
                end_ms = if timeline.is_paused() {
                    recorded
                } else {
                    timeline.pause(wall, TRIM_MS)
                };
                break;
            }
            if recorded >= longest {
                end_ms = longest;
                break;
            }
            // A disk that is nearly full ends the recording here, while the GIF still fits. Only
            // a recording that writes is looked at, once a second.
            if !timeline.is_paused() && spool.is_some() && checked.elapsed() >= DISK_CHECK_EVERY {
                checked = std::time::Instant::now();
                // Not over a sound that could not be written, which ends the recording too.
                cut_short |= disk::is_low(disk::free_bytes(&std::env::temp_dir()));
            }
            if cut_short {
                end_ms = recorded;
                break;
            }
            // A pause waits for the first frame: the two clocks are the same only after it.
            let paused = control.pause.load(Ordering::Relaxed) && first.is_some();
            if paused && !timeline.is_paused() {
                let end = timeline.pause(wall, TRIM_MS);
                if let Some(kept) = spool.as_mut() {
                    kept.truncate_after(end).map_err(|e| e.to_string())?;
                    last.clear();
                }
                if let Some(sound) = sound.as_mut() {
                    sound.cut_to(end).map_err(|e| e.to_string())?;
                }
                held = None;
            } else if !paused && timeline.is_paused() {
                timeline.resume(wall);
                if let Some(target) = control.take_retarget() {
                    // The frame was moved while paused: the capture goes on from there, with a
                    // clock that starts where the stretch before ended.
                    let point = timeline.recorded(wall);
                    let _ = capture.recorder.stop();
                    capture = open_capture(target.on_monitor, target.region, job.fps)?;
                    timeline = Timeline::rebased(point);
                    first = None;
                    held = None;
                } else if let Some(frame) = held.take() {
                    let began = std::time::Instant::now();
                    let at = timeline.recorded(wall);
                    let added = add_frame(
                        &capture.monitor,
                        job,
                        capture.region,
                        &mut spool,
                        &mut last,
                        frame,
                        at,
                    );
                    cut_short = absorb(added, &spool)?;
                    busy += began.elapsed();
                }
            }
            let frame = match capture.frames.recv_timeout(Duration::from_millis(100)) {
                Ok(frame) => frame,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    end_ms = recorded;
                    break;
                }
            };
            received += 1;
            if frame.raw.is_empty() {
                return Err("This screen shows more colours than a GIF can (HDR).".to_string());
            }
            if timeline.is_paused() {
                // Only the newest is kept: it is what the screen shows when Resume is pressed.
                held = Some((frame.width, frame.height, frame.raw));
                continue;
            }
            let began = std::time::Instant::now();
            let started = *first.get_or_insert(frame.timestamp);
            let at_ms = timeline.frame(frame.timestamp.saturating_sub(started).as_millis() as u64);
            let added = add_frame(
                &capture.monitor,
                job,
                capture.region,
                &mut spool,
                &mut last,
                (frame.width, frame.height, frame.raw),
                at_ms,
            );
            cut_short = absorb(added, &spool)?;
            busy += began.elapsed();
            tick(
                at_ms,
                spool.as_ref().map_or(0, Spool::pixels),
                spool.as_ref().map_or((0, 0), Spool::size),
            );
        }
        let mut spool = spool.ok_or_else(|| "nothing was recorded".to_string())?;
        spool.truncate_after(end_ms).map_err(|e| e.to_string())?;
        control.recorded_ms.store(end_ms, Ordering::Relaxed);
        if let Some(sound) = sound.as_mut() {
            sound.finish(end_ms);
        }
        Ok(Recording {
            sound,
            spool,
            received,
            end_ms,
            busy_ms: busy.as_millis() as u64,
            cut_short,
            colours,
        })
    })();
    let _ = capture.recorder.stop();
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
/// high), `_SIZE` (`640x360`, in screen units), `_WAIT` and `_FORMAT` (`mp4`: records at the MP4's picture size
/// and writes `<path>.mp4` in place of the GIFs). Not in a release build.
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
    let format = match std::env::var("DESKNOTES_REC_FORMAT").as_deref() {
        Ok("mp4") => Format::Mp4,
        _ => Format::Gif,
    };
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
        format,
        sound: false,
    };
    let control = Control::default();
    let seconds = number("DESKNOTES_REC_SECONDS", 5);
    let mut recording = std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_secs(seconds));
            control.stop.store(true, Ordering::Relaxed);
        });
        record(&job, &control, |_, _, _| {})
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

    if format == Format::Mp4 {
        let began = std::time::Instant::now();
        let path = std::path::PathBuf::from(format!("{prefix}.mp4"));
        crate::mp4enc::encode(
            &path,
            width,
            height,
            fps,
            quality,
            recording.colours,
            &delays,
            |i, buf| recording.spool.read(i, buf),
            |_, _| {},
            None,
        )?;
        let bytes = fs::metadata(&path).map_err(|e| e.to_string())?.len();
        let ms = recording.end_ms;
        eprintln!(
            "rec debug: mp4 {width}x{height} at {fps}: {bytes} bytes in {} ms of encoding; the bar's guide for {ms} ms: {} bytes; the spool held {} bytes (of {} unpacked)",
            began.elapsed().as_millis(),
            crate::mp4enc::estimated_bytes(ms, (width, height), fps, quality),
            recording.spool.file_bytes(),
            recording.spool.len() as u64 * u64::from(width) * u64::from(height) * 4,
        );
        return Ok(());
    }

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
        |i, buf| {
            recording.spool.read(i, buf)?;
            if recording.colours == crate::mp4enc::Colours::DisplayP3 {
                crate::gamut::display_p3_to_srgb(buf);
            }
            Ok(())
        },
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

    #[test]
    fn a_gif_never_records_the_sound() {
        let job = |format, sound| Job {
            on_monitor: (0, 0),
            region: (0, 0, 4, 4),
            fps: 8,
            quality: Quality::Medium,
            format,
            sound,
        };
        assert!(!job(Format::Gif, true).records_sound());
        assert!(!job(Format::Gif, false).records_sound());
        assert!(!job(Format::Mp4, false).records_sound());
        assert!(job(Format::Mp4, true).records_sound());
    }

    #[test]
    fn an_mp4_may_be_twice_as_long_as_a_gif() {
        assert_eq!(Format::Gif.longest().as_secs(), 60);
        assert_eq!(Format::Mp4.longest().as_secs(), 120);
    }

    #[test]
    fn the_formats_are_known_by_their_names() {
        assert_eq!(Format::named("gif"), Some(Format::Gif));
        assert_eq!(Format::named("mp4"), Some(Format::Mp4));
        assert_eq!(Format::named("avi"), None);
        assert_eq!(Format::default(), Format::Gif);
        assert_eq!(Format::Mp4.name(), "mp4");
    }

    #[test]
    fn each_format_offers_its_own_frame_rates() {
        assert_eq!(Format::Gif.fps_choices(), [5, 8, 10, 15]);
        assert_eq!(Format::Mp4.fps_choices(), [8, 10, 15, 30]);
        // Together they are what the settings may hold, and the first choice is in both.
        for fps in FPS_CHOICES {
            assert!(
                Format::Gif.fps_choices().contains(&fps)
                    || Format::Mp4.fps_choices().contains(&fps)
            );
        }
        assert!(Format::Gif.fps_choices().contains(&FPS_DEFAULT));
        assert!(Format::Mp4.fps_choices().contains(&FPS_DEFAULT));
    }

    #[test]
    fn a_rate_the_format_lacks_becomes_the_nearest() {
        for fps in Format::Gif.fps_choices() {
            assert_eq!(Format::Gif.fit_fps(*fps), *fps);
        }
        for fps in Format::Mp4.fps_choices() {
            assert_eq!(Format::Mp4.fit_fps(*fps), *fps);
        }
        assert_eq!(Format::Mp4.fit_fps(5), 8);
        assert_eq!(Format::Gif.fit_fps(30), 15);
        assert_eq!(Format::Gif.fit_fps(0), 5);
    }

    #[test]
    fn each_format_has_its_own_picture_size() {
        // An odd area: the GIF keeps it, the MP4 is made even.
        assert_eq!(
            Format::Gif.working_size(501, 301, Quality::High),
            (501, 301)
        );
        assert_eq!(
            Format::Mp4.working_size(501, 301, Quality::High),
            (500, 300)
        );
        // Wider than a GIF may be.
        assert_eq!(Format::Gif.working_size(1200, 600, Quality::High).0, 1000);
        assert_eq!(Format::Mp4.working_size(1200, 600, Quality::High).0, 1200);
    }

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
    fn only_a_last_row_or_column_is_cropped_not_resized() {
        assert!(is_odd_edge((1437, 807), (1436, 806)));
        assert!(is_odd_edge((1437, 806), (1436, 806)));
        assert!(is_odd_edge((1436, 807), (1436, 806)));
        // A real shrink, a bigger picture and two pixels off are resized.
        assert!(!is_odd_edge((2800, 1600), (2560, 1462)));
        assert!(!is_odd_edge((1000, 600), (1001, 600)));
        assert!(!is_odd_edge((1438, 808), (1436, 806)));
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
        spool.append(&[1, 2, 3, 4, 5, 6, 7, 8], 0, 2).unwrap();
        spool
            .append(&[9, 10, 11, 12, 13, 14, 15, 16], 125, 1)
            .unwrap();
        assert!(spool.append(&[1, 2, 3], 250, 1).is_err());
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

    /// A picture of 64 × 32 pixels: flat colour (packs well) or noise (does not pack).
    fn picture(seed: u32, noise: bool) -> Vec<u8> {
        let mut state = seed.wrapping_mul(2_654_435_761).wrapping_add(1);
        (0..64 * 32 * 4)
            .map(|i| {
                if noise {
                    state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    (state >> 24) as u8
                } else {
                    (seed as usize + i / 256) as u8
                }
            })
            .collect()
    }

    #[test]
    fn flat_frames_are_packed_noisy_ones_are_not_and_all_come_back_whole() {
        let mut spool = Spool::create(64, 32).unwrap();
        let frames: Vec<Vec<u8>> = (0..6).map(|i| picture(i, i % 3 == 2)).collect();
        for (i, frame) in frames.iter().enumerate() {
            spool.append(frame, i as u64 * 100, 1).unwrap();
        }
        let whole = 6 * 64 * 32 * 4;
        // Four flat frames take a small part of their size, two noisy ones all of it.
        assert!(
            spool.file_bytes() < whole * 4 / 10,
            "{}",
            spool.file_bytes()
        );
        assert!(spool.file_bytes() > 2 * 64 * 32 * 4);
        let mut back = Vec::new();
        // In any order, and again.
        for i in [5, 0, 3, 2, 4, 1, 2] {
            spool.read(i, &mut back).unwrap();
            assert_eq!(back, frames[i], "frame {i}");
        }
        assert!(spool.read(6, &mut back).is_err());
    }

    #[test]
    fn a_cut_spool_goes_on_with_packed_frames_after_the_cut() {
        let mut spool = Spool::create(64, 32).unwrap();
        for i in 0..5u32 {
            spool
                .append(&picture(i, i == 1), u64::from(i) * 100, 1)
                .unwrap();
        }
        let before = spool.file_bytes();
        spool.truncate_after(250).unwrap();
        assert_eq!(spool.len(), 3);
        assert!(spool.file_bytes() < before);
        assert_eq!(
            fs::metadata(spool.path()).unwrap().len(),
            spool.file_bytes()
        );
        spool.append(&picture(9, false), 260, 1).unwrap();
        let mut back = Vec::new();
        spool.read(3, &mut back).unwrap();
        assert_eq!(back, picture(9, false));
        spool.read(1, &mut back).unwrap();
        assert_eq!(back, picture(1, true));
    }

    #[test]
    fn a_damaged_frame_is_an_error() {
        let mut spool = Spool::create(64, 32).unwrap();
        spool.append(&picture(0, false), 0, 1).unwrap();
        // The packed bytes are overwritten with ones that cannot unpack to a whole frame.
        spool.file.seek(SeekFrom::Start(0)).unwrap();
        spool.file.write_all(&[0xFF; 8]).unwrap();
        let mut back = Vec::new();
        assert!(spool.read(0, &mut back).is_err());
    }

    #[test]
    fn a_frame_that_cannot_be_written_is_not_kept() {
        let mut spool = Spool::create(1, 1).unwrap();
        spool.append(&[1, 2, 3, 4], 0, 1).unwrap();
        // The same file opened for reading only: its writes fail, as a full disk's do.
        spool.file = File::open(spool.path()).unwrap();
        assert!(spool.append(&[5, 6, 7, 8], 100, 1).is_err());
        assert_eq!((spool.len(), spool.pixels()), (1, 1));
        let mut back = Vec::new();
        spool.read(0, &mut back).unwrap();
        assert_eq!(back, [1, 2, 3, 4]);
    }

    #[test]
    fn a_disk_that_fails_ends_a_recording_that_has_frames_and_is_an_error_otherwise() {
        let full = || Failed::Disk(io::Error::from(io::ErrorKind::StorageFull));
        let mut none: Option<Spool> = None;
        assert_eq!(absorb(Ok(()), &none), Ok(false));
        assert_eq!(
            absorb(Err(full()), &none),
            Err("The disk is full.".to_string())
        );
        none = Some(Spool::create(1, 1).unwrap());
        assert_eq!(
            absorb(Err(full()), &none),
            Err("The disk is full.".to_string())
        );
        none.as_mut().unwrap().append(&[0; 4], 0, 1).unwrap();
        assert_eq!(absorb(Err(full()), &none), Ok(true));
        assert_eq!(
            absorb(Err(Failed::Other("odd".into())), &none),
            Err("odd".to_string())
        );
    }

    #[test]
    fn frames_after_a_time_are_dropped_and_the_file_goes_on_from_there() {
        let mut spool = Spool::create(1, 1).unwrap();
        for (i, t) in [0u64, 100, 200, 300].into_iter().enumerate() {
            spool.append(&[i as u8; 4], t, 1).unwrap();
        }
        spool.truncate_after(150).unwrap();
        assert_eq!(spool.len(), 2);
        spool.append(&[9; 4], 160, 1).unwrap();
        let mut buf = Vec::new();
        spool.read(2, &mut buf).unwrap();
        assert_eq!(buf, [9; 4]);
        assert_eq!(spool.delays(400, 8), vec![100, 60, 240]);
        // The first frame stays whatever the time.
        spool.truncate_after(0).unwrap();
        assert_eq!(spool.len(), 1);
        spool.truncate_after(0).unwrap();
        assert_eq!(spool.len(), 1);
    }

    #[test]
    fn a_pause_leaves_no_gap_and_the_clock_stands_still_in_it() {
        let mut clock = Timeline::default();
        assert_eq!(clock.recorded(5_000), 5_000);
        // Paused at 5 s, 400 ms of it given up: the stretch ends at 4.6 s.
        assert_eq!(clock.pause(5_000, 400), 4_600);
        assert!(clock.is_paused());
        assert_eq!(clock.recorded(7_000), 4_600);
        assert_eq!(clock.recorded(60_000), 4_600);
        // Resumed 20 s later: the time goes on from where the stretch ended.
        clock.resume(25_000);
        assert!(!clock.is_paused());
        assert_eq!(clock.recorded(25_000), 4_600);
        assert_eq!(clock.recorded(26_000), 5_600);
        // A frame that came 21 s after the first is 1 s into the second stretch.
        assert_eq!(clock.frame(26_000), 5_600);
    }

    #[test]
    fn pauses_add_up_and_the_cap_counts_recorded_time_only() {
        let mut clock = Timeline::default();
        clock.pause(10_000, 0);
        clock.resume(40_000);
        clock.pause(50_000, 0);
        clock.resume(80_000);
        // 10 s, then 10 s, then 10 s: 30 s recorded by wall time 90 s, the 60 s paused not counted.
        assert_eq!(clock.recorded(90_000), 30_000);
        // The cap is reached when the recorded time is, not the wall time.
        assert!(clock.recorded(110_000) < 60_000);
        assert_eq!(clock.recorded(120_000), 60_000);
    }

    #[test]
    fn a_short_stretch_gives_up_at_most_half_of_itself() {
        let mut clock = Timeline::default();
        assert_eq!(clock.pause(500, 400), 250);
        let mut clock = Timeline::default();
        assert_eq!(clock.pause(0, 400), 0);
    }

    #[test]
    fn a_short_second_stretch_never_cuts_into_the_first() {
        let mut clock = Timeline::default();
        assert_eq!(clock.pause(10_000, 400), 9_600);
        clock.resume(30_000);
        // The stretch since Resume is 300 ms long: at most 150 ms of it can go.
        assert_eq!(clock.recorded(30_300), 9_900);
        assert_eq!(clock.pause(30_300, 400), 9_750);
        assert!(clock.pause(30_300, 400) >= 9_600);
    }

    #[test]
    fn a_clock_started_after_a_restart_counts_from_where_the_stretch_before_ended() {
        let mut clock = Timeline::rebased(9_600);
        assert_eq!(clock.recorded(0), 9_600);
        assert_eq!(clock.recorded(1_000), 10_600);
        assert_eq!(clock.frame(1_000), 10_600);
        // The first stretch's frames are not touched by a trim in the new one.
        assert_eq!(clock.pause(300, 400), 9_600 + 150);
        clock.resume(5_300);
        assert_eq!(clock.recorded(5_300), 9_750);
        assert_eq!(clock.frame(5_400), 9_850);
    }

    #[test]
    fn a_new_place_is_handed_over_once() {
        let control = Control::default();
        let target = Target {
            on_monitor: (10, 20),
            region: (1, 2, 3, 4),
        };
        control.set_retarget(Some(target));
        assert_eq!(control.take_retarget(), Some(target));
        assert_eq!(control.take_retarget(), None);
        control.set_retarget(Some(target));
        control.set_retarget(None);
        assert_eq!(control.take_retarget(), None);
    }

    #[test]
    fn pausing_twice_or_resuming_when_not_paused_changes_nothing() {
        let mut clock = Timeline::default();
        clock.resume(1_000);
        assert_eq!(clock, Timeline::default());
        let first = clock.pause(2_000, 400);
        assert_eq!(clock.pause(3_000, 400), first);
        assert_eq!(clock.recorded(9_000), first);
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
