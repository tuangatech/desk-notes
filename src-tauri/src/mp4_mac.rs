//! The Mac's encoder: AVAssetWriter (H.264 by VideoToolbox, in the system). Frames are given as
//! BGRA pixel buffers with the time each starts, so a recording that stood still or was paused
//! keeps its timing. Part of `mp4enc.rs`.

use std::io;
use std::path::Path;
use std::ptr::NonNull;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2::Message;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_av_foundation::{
    AVAssetWriter, AVAssetWriterInput, AVAssetWriterInputPixelBufferAdaptor, AVAssetWriterStatus,
    AVFileTypeMPEG4, AVMediaTypeVideo, AVVideoAverageBitRateKey, AVVideoCodecKey,
    AVVideoCodecTypeH264, AVVideoColorPrimaries_ITU_R_709_2, AVVideoColorPrimaries_P3_D65,
    AVVideoColorPrimariesKey, AVVideoColorPropertiesKey, AVVideoCompressionPropertiesKey,
    AVVideoExpectedSourceFrameRateKey, AVVideoHeightKey, AVVideoMaxKeyFrameIntervalKey,
    AVVideoProfileLevelH264HighAutoLevel, AVVideoProfileLevelKey, AVVideoTransferFunction_IEC_sRGB,
    AVVideoTransferFunctionKey, AVVideoWidthKey, AVVideoYCbCrMatrix_ITU_R_709_2,
    AVVideoYCbCrMatrixKey,
};
use objc2_core_media::{CMTime, CMTimeFlags};
use objc2_core_video::{
    CVPixelBuffer, CVPixelBufferCreate, CVPixelBufferGetBaseAddress, CVPixelBufferGetBytesPerRow,
    CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress,
    kCVPixelFormatType_32BGRA,
};
use objc2_foundation::{NSDictionary, NSNumber, NSString, NSURL};

use super::{Clip, Colours};

/// How long the encoder may take to say it is ready for the next picture, or to finish.
const WAIT: Duration = Duration::from_secs(60);
/// A key frame this often, in seconds, so that a player can jump about.
const KEY_FRAME_SECONDS: i32 = 10;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGDisplayCopyColorSpace(display: u32) -> *const std::ffi::c_void;
    fn CGColorSpaceIsWideGamutRGB(space: *const std::ffi::c_void) -> bool;
    fn CGColorSpaceRelease(space: *const std::ffi::c_void);
}

/// Whether a screen's colours are wider than sRGB (a Mac's built-in screen, a Display P3 one).
pub fn wide_gamut(display: u32) -> bool {
    // SAFETY: the space is a copy this function owns; it is released once, after it is asked.
    unsafe {
        let space = CGDisplayCopyColorSpace(display);
        if space.is_null() {
            return false;
        }
        let wide = CGColorSpaceIsWideGamutRGB(space);
        CGColorSpaceRelease(space);
        wide
    }
}

pub fn available() -> bool {
    // AVFoundation is part of macOS; the constants are looked up by name and are there.
    unsafe { AVFileTypeMPEG4.is_some() && AVVideoCodecTypeH264.is_some() }
}

fn time(ms: u64) -> CMTime {
    CMTime {
        value: ms as i64,
        timescale: 1000,
        flags: CMTimeFlags::Valid,
        epoch: 0,
    }
}

fn number(value: i64) -> Retained<AnyObject> {
    let number = NSNumber::new_i64(value);
    Retained::into_super(Retained::into_super(number)).into()
}

/// How the colours of the pictures are to be read: the primaries of the screen (sRGB's, which
/// BT.709's are the same, or Display P3's), the **sRGB curve** (what a screen's pixels are made with, not BT.709's camera curve)
/// and the BT.709 matrix. Measured on a Mac with a chart of eight colours, read back by
/// AVFoundation: with no tags a picture under 720 lines was read with the BT.601 matrix (red
/// 255,0,0 came back as 229,33,0, green 0,200,0 as 61,234,0) and a larger one with BT.709's
/// curve (grey 128 as 139, green 200 as 207); with these three tags the colours came back
/// within 1 of what was written. `None` when the system lacks a constant: the file is then made
/// untagged, as before.
fn colour_tags(colours: Colours) -> Option<Retained<NSDictionary<NSString, AnyObject>>> {
    unsafe {
        let primaries = match colours {
            Colours::Srgb => AVVideoColorPrimaries_ITU_R_709_2?,
            Colours::DisplayP3 => AVVideoColorPrimaries_P3_D65?,
        };
        Some(NSDictionary::from_retained_objects(
            &[
                AVVideoColorPrimariesKey?,
                AVVideoTransferFunctionKey?,
                AVVideoYCbCrMatrixKey?,
            ],
            &[
                primaries.retain().into(),
                AVVideoTransferFunction_IEC_sRGB?.retain().into(),
                AVVideoYCbCrMatrix_ITU_R_709_2?.retain().into(),
            ],
        ))
    }
}

/// What the writer is told about the video (all keys are the system's own constants).
fn settings(clip: &Clip) -> Result<Retained<NSDictionary<NSString, AnyObject>>, String> {
    let missing = || "the system has no H.264 encoder".to_string();
    unsafe {
        let properties = NSDictionary::from_retained_objects(
            &[
                AVVideoAverageBitRateKey.ok_or_else(missing)?,
                AVVideoProfileLevelKey.ok_or_else(missing)?,
                AVVideoExpectedSourceFrameRateKey.ok_or_else(missing)?,
                AVVideoMaxKeyFrameIntervalKey.ok_or_else(missing)?,
            ],
            &[
                number(clip.bitrate as i64),
                AVVideoProfileLevelH264HighAutoLevel
                    .ok_or_else(missing)?
                    .retain()
                    .into(),
                number(i64::from(clip.fps)),
                number(i64::from(clip.fps) * i64::from(KEY_FRAME_SECONDS)),
            ],
        );
        let mut keys = vec![
            AVVideoCodecKey.ok_or_else(missing)?,
            AVVideoWidthKey.ok_or_else(missing)?,
            AVVideoHeightKey.ok_or_else(missing)?,
            AVVideoCompressionPropertiesKey.ok_or_else(missing)?,
        ];
        let mut values: Vec<Retained<AnyObject>> = vec![
            AVVideoCodecTypeH264.ok_or_else(missing)?.retain().into(),
            number(i64::from(clip.width)),
            number(i64::from(clip.height)),
            properties.into(),
        ];
        if let (Some(key), Some(tags)) = (AVVideoColorPropertiesKey, colour_tags(clip.colours)) {
            keys.push(key);
            values.push(tags.into());
        }
        Ok(NSDictionary::from_retained_objects(&keys, &values))
    }
}

/// A picture as the encoder wants it: BGRA, rows as long as the system likes.
fn pixel_buffer(width: u32, height: u32, rgba: &[u8]) -> Result<Retained<CVPixelBuffer>, String> {
    let (w, h) = (width as usize, height as usize);
    if rgba.len() != w * h * 4 {
        return Err("a picture of the wrong size".to_string());
    }
    unsafe {
        let mut raw: *mut CVPixelBuffer = std::ptr::null_mut();
        let made = CVPixelBufferCreate(
            None,
            w,
            h,
            kCVPixelFormatType_32BGRA,
            None,
            NonNull::from(&mut raw),
        );
        let buffer = Retained::from_raw(raw).filter(|_| made == 0);
        let buffer = buffer.ok_or_else(|| format!("a picture could not be made ({made})"))?;
        let none = CVPixelBufferLockFlags(0);
        CVPixelBufferLockBaseAddress(&buffer, none);
        let base = CVPixelBufferGetBaseAddress(&buffer).cast::<u8>();
        let stride = CVPixelBufferGetBytesPerRow(&buffer);
        if base.is_null() || stride < w * 4 {
            CVPixelBufferUnlockBaseAddress(&buffer, none);
            return Err("a picture could not be reached".to_string());
        }
        for (y, row) in rgba.chunks_exact(w * 4).enumerate() {
            let to = std::slice::from_raw_parts_mut(base.add(y * stride), w * 4);
            let (to, _) = to.as_chunks_mut::<4>();
            let (from, _) = row.as_chunks::<4>();
            for (to, from) in to.iter_mut().zip(from) {
                *to = [from[2], from[1], from[0], from[3]];
            }
        }
        CVPixelBufferUnlockBaseAddress(&buffer, none);
        Ok(buffer)
    }
}

pub fn encode(
    path: &Path,
    clip: &Clip,
    mut load: impl FnMut(usize, &mut Vec<u8>) -> io::Result<()>,
    mut progress: impl FnMut(usize, usize),
    // Step A3 of the technical design 21.17.
    _sound: Option<&mut crate::audio::SoundSpool>,
) -> Result<(), String> {
    // A writer refuses a file that is there already.
    let _ = std::fs::remove_file(path);
    let Some(text) = path.to_str() else {
        return Err("the file's name cannot be used".to_string());
    };
    let count = clip.starts.len();
    unsafe {
        let url = NSURL::fileURLWithPath(&NSString::from_str(text));
        let kind = AVFileTypeMPEG4.ok_or("the system has no MP4 writer")?;
        let writer = AVAssetWriter::assetWriterWithURL_fileType_error(&url, kind)
            .map_err(|error| error.localizedDescription().to_string())?;
        let media = AVMediaTypeVideo.ok_or("the system has no video writer")?;
        let settings = settings(clip)?;
        let input = AVAssetWriterInput::assetWriterInputWithMediaType_outputSettings(
            media,
            Some(&settings),
        );
        input.setExpectsMediaDataInRealTime(false);
        let adaptor = AVAssetWriterInputPixelBufferAdaptor::assetWriterInputPixelBufferAdaptorWithAssetWriterInput_sourcePixelBufferAttributes(&input, None);
        if !writer.canAddInput(&input) {
            return Err("the writer takes no video".to_string());
        }
        writer.addInput(&input);
        let failure = |what: &str| {
            let why = writer
                .error()
                .map(|error| error.localizedDescription().to_string())
                .unwrap_or_default();
            format!("{what}: {why}")
        };
        if !writer.startWriting() {
            return Err(failure("the file could not be started"));
        }
        writer.startSessionAtSourceTime(time(0));

        let mut rgba = Vec::new();
        for (i, &start) in clip.starts.iter().enumerate() {
            load(i, &mut rgba).map_err(|error| crate::disk::io_text(&error))?;
            let buffer = pixel_buffer(clip.width, clip.height, &rgba)?;
            let waited = Instant::now();
            while !input.isReadyForMoreMediaData() {
                if waited.elapsed() > WAIT || writer.status() == AVAssetWriterStatus::Failed {
                    writer.cancelWriting();
                    return Err(failure("the encoder stopped"));
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            if !adaptor.appendPixelBuffer_withPresentationTime(&buffer, time(start)) {
                writer.cancelWriting();
                return Err(failure("a picture could not be written"));
            }
            progress(i + 1, count);
        }
        input.markAsFinished();
        writer.endSessionAtSourceTime(time(clip.end_ms));
        let (done, finished) = mpsc::channel::<()>();
        let block = RcBlock::new(move || {
            let _ = done.send(());
        });
        writer.finishWritingWithCompletionHandler(&block);
        if finished.recv_timeout(WAIT).is_err() {
            writer.cancelWriting();
            return Err("the file was not finished".to_string());
        }
        if writer.status() != AVAssetWriterStatus::Completed {
            return Err(failure("the file could not be finished"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A real file, made by the system's encoder: it is an MP4 (the `ftyp` box first, a `moov`
    /// box in it) of some size, with every picture written.
    #[test]
    fn the_system_writes_an_mp4() {
        let (width, height) = (320u32, 200u32);
        let path =
            std::env::temp_dir().join(format!("desktop-toolkit-test-{}.mp4", uuid::Uuid::new_v4()));
        let delays = [125u32; 12];
        let clip = Clip {
            width,
            height,
            bitrate: 200_000,
            quality: crate::gifenc::Quality::Medium,
            colours: Colours::Srgb,
            fps: 8,
            starts: super::super::starts(&delays),
            end_ms: delays.iter().map(|&d| u64::from(d)).sum(),
        };
        let mut told = 0;
        let made = encode(
            &path,
            &clip,
            |i, buffer| {
                buffer.clear();
                for y in 0..height {
                    for x in 0..width {
                        let on = x / 20 == (i as u32 + y / 20) % 16;
                        buffer.extend_from_slice(if on {
                            &[255, 40, 40, 255]
                        } else {
                            &[240, 240, 240, 255]
                        });
                    }
                }
                Ok(())
            },
            |done, all| {
                told = done;
                assert_eq!(all, 12);
            },
            None,
        );
        let bytes = std::fs::read(&path).unwrap_or_default();
        let _ = std::fs::remove_file(&path);
        made.unwrap();
        assert_eq!(told, 12);
        assert_eq!(&bytes[4..8], b"ftyp");
        assert!(bytes.windows(4).any(|part| part == b"moov"));
        assert!(bytes.len() > 1000);
    }

    #[test]
    fn a_picture_of_the_wrong_size_is_refused() {
        assert!(pixel_buffer(4, 4, &[0; 10]).is_err());
        assert!(pixel_buffer(4, 4, &[0; 64]).is_ok());
    }
}
