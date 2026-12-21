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
    AVVideoCodecTypeH264, AVVideoCompressionPropertiesKey, AVVideoExpectedSourceFrameRateKey,
    AVVideoHeightKey, AVVideoMaxKeyFrameIntervalKey, AVVideoProfileLevelH264HighAutoLevel,
    AVVideoProfileLevelKey, AVVideoWidthKey,
};
use objc2_core_media::{CMTime, CMTimeFlags};
use objc2_core_video::{
    CVPixelBuffer, CVPixelBufferCreate, CVPixelBufferGetBaseAddress, CVPixelBufferGetBytesPerRow,
    CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress,
    kCVPixelFormatType_32BGRA,
};
use objc2_foundation::{NSDictionary, NSNumber, NSString, NSURL};

use super::Clip;

/// How long the encoder may take to say it is ready for the next picture, or to finish.
const WAIT: Duration = Duration::from_secs(60);
/// A key frame this often, in seconds, so that a player can jump about.
const KEY_FRAME_SECONDS: i32 = 10;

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
        Ok(NSDictionary::from_retained_objects(
            &[
                AVVideoCodecKey.ok_or_else(missing)?,
                AVVideoWidthKey.ok_or_else(missing)?,
                AVVideoHeightKey.ok_or_else(missing)?,
                AVVideoCompressionPropertiesKey.ok_or_else(missing)?,
            ],
            &[
                AVVideoCodecTypeH264.ok_or_else(missing)?.retain().into(),
                number(i64::from(clip.width)),
                number(i64::from(clip.height)),
                properties.into(),
            ],
        ))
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
