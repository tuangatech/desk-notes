//! The MP4 of a screen recording (spec 19.3, technical design 21.15): H.264, and AAC when the
//! computer's sound is recorded (21.17), made by the system's own encoders, so that no codec is
//! shipped and its patent licence is the system's (AVFoundation on a Mac, `mp4_mac.rs`; Media
//! Foundation on Windows, `mp4_win.rs`).
//!
//! What is here and tested without a system: the size of the pictures, the bitrate for a quality,
//! the times of the frames and the estimate of the file. The system's part is in `platform`.

use std::io;
use std::path::Path;

use crate::audio::SoundSpool;
use crate::gifenc::Quality;

/// A picture wider than this is made smaller, at Medium. Wider than the GIF's 1000: an MP4
/// is small, but the recording is kept raw until Stop, so it is not left unlimited.
pub const MAX_WIDTH: u32 = 1280;
/// The same at Low.
pub const MAX_WIDTH_LOW: u32 = 960;
/// The same for High, which keeps the screen's own pixels (a Retina area is twice its points):
/// 2560 keeps a Retina area up to 1280 points wide at its own pixels; a picture of 4K is not
/// tried (a higher H.264 level, and four times the pixels of 1280 again in the temporary file).
pub const MAX_WIDTH_HIGH: u32 = 2560;
/// The least H.264 is asked for, bits a second.
const LEAST_BITRATE: u64 = 100_000;
/// How much of the bitrate the file turns out to be: a screen that mostly stands still takes
/// less than the rate allows (about 0.4 on a scrolling page in the R4 spike). On the owner's
/// recordings: 450 KB estimated at 0.5 and 820 KB made (0.9), then 2.6 MB estimated at 0.9 and
/// 2.9 MB made (1.0). On Windows (Media Foundation) the guide came out 1.0 to 1.5 times the file
/// (143 KB made at 149 KB said; 1.14 MB made at 1.7 MB said). Calibrate on more recordings, a
/// video above all.
const FILE_SHARE: f64 = 1.0;

/// The widest picture a quality keeps.
pub fn max_width(quality: Quality) -> u32 {
    match quality {
        Quality::High => MAX_WIDTH_HIGH,
        Quality::Medium => MAX_WIDTH,
        Quality::Low => MAX_WIDTH_LOW,
    }
}

/// What the pixels of the pictures are written in. A Mac's built-in screen, and others of a
/// wide gamut, give `xcap` pixels in Display P3 (measured: sRGB green 0,200,0 on the built-in
/// screen came out of a recording as 91,197,59 when the file said sRGB), so the file says so;
/// any other screen gives sRGB, and so does Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Colours {
    #[default]
    Srgb,
    DisplayP3,
}

/// The colours of what `monitor` gives.
pub fn colours_of(monitor: &xcap::Monitor) -> Colours {
    match monitor.id() {
        Ok(id) if platform::wide_gamut(id) => Colours::DisplayP3,
        _ => Colours::Srgb,
    }
}

/// The size of the pictures in the file: the area's own, unless it is wider than [`max_width`]
/// (as for a GIF), and **even** each way, which H.264 needs.
pub fn working_size(width: u32, height: u32, quality: Quality) -> (u32, u32) {
    let scale = (f64::from(max_width(quality)) / f64::from(width)).min(1.0);
    let size = |n: u32| (((f64::from(n) * scale).round() as u32) / 2 * 2).max(2);
    (size(width), size(height))
}

/// Bits a second for a quality: bits for each pixel of each frame. A Mac's encoder is asked for
/// it as a ceiling, Windows' is only told it, and the bar's estimate is made from it. A still screen takes less (0.12 is about what a video stream of 1080p at 30 frames a
/// second is given; a page of text moving on a Retina screen used a sixth of it, see the
/// technical design 21.15).
pub fn bitrate(width: u32, height: u32, fps: u32, quality: Quality) -> u64 {
    let per_pixel = match quality {
        Quality::Low => 0.03,
        Quality::Medium => 0.06,
        Quality::High => 0.12,
    };
    let rate = f64::from(width) * f64::from(height) * f64::from(fps) * per_pixel;
    (rate as u64).max(LEAST_BITRATE)
}

/// About how many bytes the file is after `ms` of recording, for the bar.
pub fn estimated_bytes(ms: u64, size: (u32, u32), fps: u32, quality: Quality) -> u64 {
    let bits = bitrate(size.0, size.1, fps, quality) as f64 * ms as f64 / 1000.0;
    (bits / 8.0 * FILE_SHARE) as u64
}

/// When each picture starts, in milliseconds, from how long each is shown.
pub fn starts(delays_ms: &[u32]) -> Vec<u64> {
    let mut at = 0u64;
    delays_ms
        .iter()
        .map(|&delay| {
            let start = at;
            at += u64::from(delay);
            start
        })
        .collect()
}

/// Whether this computer can make an MP4. The bar offers the format only then.
pub fn available() -> bool {
    platform::available()
}

/// Writes the clip to `path`: `delays_ms[i]` is how long picture `i` is shown, and `load(i, buf)`
/// puts it (RGBA, `width` by `height`, both even) in `buf`. `progress(done, all)` follows each.
#[allow(clippy::too_many_arguments)]
pub fn encode(
    path: &Path,
    width: u32,
    height: u32,
    fps: u32,
    quality: Quality,
    colours: Colours,
    delays_ms: &[u32],
    load: impl FnMut(usize, &mut Vec<u8>) -> io::Result<()>,
    progress: impl FnMut(usize, usize),
    sound: Option<&mut SoundSpool>,
) -> Result<(), String> {
    if delays_ms.is_empty() {
        return Err("nothing was recorded".to_string());
    }
    if width < 2 || height < 2 || !width.is_multiple_of(2) || !height.is_multiple_of(2) {
        return Err("the picture is of a size that an MP4 cannot have".to_string());
    }
    let job = Clip {
        width,
        height,
        bitrate: bitrate(width, height, fps, quality),
        quality,
        colours,
        fps,
        starts: starts(delays_ms),
        end_ms: delays_ms.iter().map(|&d| u64::from(d)).sum(),
    };
    platform::encode(path, &job, load, progress, sound)
}

/// What the system's encoder is given.
#[cfg_attr(not(any(target_os = "macos", windows)), allow(dead_code))]
pub struct Clip {
    pub width: u32,
    pub height: u32,
    /// Bits a second: what a Mac's encoder is held under. Windows' is given `quality` instead.
    pub bitrate: u64,
    /// Only Windows looks at it.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub quality: Quality,
    /// Only a Mac has a choice to make; on Windows the pictures are always sRGB.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub colours: Colours,
    pub fps: u32,
    /// When each picture starts, in milliseconds.
    pub starts: Vec<u64>,
    /// When the last one ends.
    pub end_ms: u64,
}

#[cfg(target_os = "macos")]
#[path = "mp4_mac.rs"]
mod platform;

#[cfg(windows)]
#[path = "mp4_win.rs"]
mod platform;

/// Where there is no encoder: no MP4 (Linux is not built for).
#[cfg(not(any(target_os = "macos", windows)))]
mod platform {
    use super::Clip;
    use std::io;
    use std::path::Path;

    pub fn available() -> bool {
        false
    }

    pub fn wide_gamut(_display: u32) -> bool {
        false
    }

    pub fn encode(
        _path: &Path,
        _clip: &Clip,
        _load: impl FnMut(usize, &mut Vec<u8>) -> io::Result<()>,
        _progress: impl FnMut(usize, usize),
        _sound: Option<&mut super::SoundSpool>,
    ) -> Result<(), String> {
        Err("MP4 is not available on this computer".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_size_is_even_and_follows_the_quality() {
        assert_eq!(working_size(1000, 600, Quality::High), (1000, 600));
        assert_eq!(working_size(1000, 600, Quality::Medium), (1000, 600));
        assert_eq!(working_size(1000, 600, Quality::Low), (960, 576));
        // An odd result is made even, down.
        assert_eq!(working_size(1001, 601, Quality::High), (1000, 600));
        assert_eq!(working_size(999, 333, Quality::Medium), (998, 332));
    }

    #[test]
    fn a_wide_area_is_cut_to_the_widest_and_keeps_its_shape() {
        let (w, h) = working_size(3000, 1000, Quality::Medium);
        assert_eq!(w, 1280);
        assert!((1280.0 / f64::from(h) - 3.0).abs() < 0.05);
        let (w, h) = working_size(5120, 2880, Quality::High);
        assert_eq!((w, h), (2560, 1440));
        // Each quality has its own limit.
        assert_eq!(working_size(5120, 2880, Quality::Medium), (1280, 720));
        assert_eq!(working_size(5120, 2880, Quality::Low), (960, 540));
    }

    #[test]
    fn high_keeps_the_pixels_of_a_retina_area_that_the_others_make_smaller() {
        // 1200 by 800 points on a Retina screen: 2400 by 1600 pixels.
        assert_eq!(working_size(2400, 1600, Quality::High), (2400, 1600));
        assert_eq!(working_size(2400, 1600, Quality::Medium), (1280, 852));
        assert_eq!(working_size(2400, 1600, Quality::Low), (960, 640));
        // An area of 1437 by 807 pixels (958 by 538 at 150 %) was 1280 wide; now it is whole.
        assert_eq!(working_size(1437, 807, Quality::High), (1436, 806));
    }

    #[test]
    fn a_tiny_area_keeps_two_pixels_each_way() {
        assert_eq!(working_size(1, 1, Quality::Low), (2, 2));
    }

    #[test]
    fn a_better_quality_asks_for_more_bits() {
        let rate = |q| bitrate(960, 540, 8, q);
        assert!(rate(Quality::Low) < rate(Quality::Medium));
        assert!(rate(Quality::Medium) < rate(Quality::High));
        assert_eq!(bitrate(2, 2, 5, Quality::Low), LEAST_BITRATE);
    }

    #[test]
    fn more_frames_a_second_ask_for_more_bits() {
        assert!(bitrate(960, 540, 15, Quality::Medium) > bitrate(960, 540, 5, Quality::Medium));
    }

    #[test]
    fn the_estimate_grows_with_time() {
        let at = |ms| estimated_bytes(ms, (960, 540), 8, Quality::Medium);
        assert_eq!(at(0), 0);
        assert!(at(10_000) > 0);
        let (a, b) = (at(20_000), at(10_000));
        assert!(a.abs_diff(2 * b) <= 1);
    }

    #[test]
    fn the_starts_are_the_sums_of_the_delays() {
        assert_eq!(starts(&[125, 125, 500, 250]), vec![0, 125, 250, 750]);
        assert!(starts(&[]).is_empty());
    }

    #[test]
    fn nothing_to_write_or_an_odd_size_is_refused_before_the_system_is_asked() {
        let path = std::env::temp_dir().join("never-made.mp4");
        let load = |_: usize, _: &mut Vec<u8>| Ok(());
        assert!(
            encode(
                &path,
                100,
                100,
                8,
                Quality::Low,
                Colours::Srgb,
                &[],
                load,
                |_, _| {},
                None
            )
            .is_err()
        );
        assert!(
            encode(
                &path,
                101,
                100,
                8,
                Quality::Low,
                Colours::Srgb,
                &[125],
                load,
                |_, _| {},
                None
            )
            .is_err()
        );
        assert!(!path.exists());
    }
}
