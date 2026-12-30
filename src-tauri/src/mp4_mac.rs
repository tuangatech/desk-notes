//! The Mac's encoder: AVAssetWriter (H.264 by VideoToolbox, in the system). Frames are given as
//! BGRA pixel buffers with the time each starts, so a recording that stood still or was paused
//! keeps its timing. The computer's sound, when there is some, is a second track (AAC, in the
//! system too). Part of `mp4enc.rs`.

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
    AVFileTypeMPEG4, AVMediaTypeAudio, AVMediaTypeVideo, AVVideoAverageBitRateKey, AVVideoCodecKey,
    AVVideoCodecTypeH264, AVVideoColorPrimaries_ITU_R_709_2, AVVideoColorPrimaries_P3_D65,
    AVVideoColorPrimariesKey, AVVideoColorPropertiesKey, AVVideoCompressionPropertiesKey,
    AVVideoExpectedSourceFrameRateKey, AVVideoHeightKey, AVVideoMaxKeyFrameIntervalKey,
    AVVideoProfileLevelH264HighAutoLevel, AVVideoProfileLevelKey, AVVideoTransferFunction_IEC_sRGB,
    AVVideoTransferFunctionKey, AVVideoWidthKey, AVVideoYCbCrMatrix_ITU_R_709_2,
    AVVideoYCbCrMatrixKey,
};
use objc2_avf_audio::{AVEncoderBitRateKey, AVFormatIDKey, AVNumberOfChannelsKey, AVSampleRateKey};
use objc2_core_audio_types::{
    AudioStreamBasicDescription, kAudioFormatFlagIsPacked, kAudioFormatFlagIsSignedInteger,
    kAudioFormatLinearPCM, kAudioFormatMPEG4AAC,
};
use objc2_core_foundation::CFRetained;
use objc2_core_media::{
    CMAudioFormatDescription, CMAudioFormatDescriptionCreate,
    CMAudioSampleBufferCreateReadyWithPacketDescriptions, CMBlockBuffer, CMSampleBuffer, CMTime,
    CMTimeFlags, kCMBlockBufferAssureMemoryNowFlag,
};
use objc2_core_video::{
    CVPixelBuffer, CVPixelBufferCreate, CVPixelBufferGetBaseAddress, CVPixelBufferGetBytesPerRow,
    CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress,
    kCVPixelFormatType_32BGRA,
};
use objc2_foundation::{NSDictionary, NSNumber, NSString, NSURL};

use super::{Clip, Colours};
use crate::audio::{self, SoundSpool};

/// How long the encoder may take to say it is ready for the next picture, or to finish.
const WAIT: Duration = Duration::from_secs(60);
/// How much sound is given to the writer at a time: half a second.
const SOUND_PIECE: u64 = audio::RATE / 2;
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

/// What the writer is told about the sound: AAC, 48 kHz stereo, 128 kbit/s.
fn sound_settings() -> Result<Retained<NSDictionary<NSString, AnyObject>>, String> {
    let missing = || "the system has no AAC encoder".to_string();
    unsafe {
        Ok(NSDictionary::from_retained_objects(
            &[
                AVFormatIDKey.ok_or_else(missing)?,
                AVSampleRateKey.ok_or_else(missing)?,
                AVNumberOfChannelsKey.ok_or_else(missing)?,
                AVEncoderBitRateKey.ok_or_else(missing)?,
            ],
            &[
                number(i64::from(kAudioFormatMPEG4AAC)),
                number(audio::RATE as i64),
                number(2),
                number(audio::AAC_BYTES_A_SECOND as i64 * 8),
            ],
        ))
    }
}

/// How the spool's samples are laid out: 16-bit, left and right side by side.
fn samples_format() -> Result<CFRetained<CMAudioFormatDescription>, String> {
    let mut layout = AudioStreamBasicDescription {
        mSampleRate: audio::RATE as f64,
        mFormatID: kAudioFormatLinearPCM,
        mFormatFlags: kAudioFormatFlagIsSignedInteger | kAudioFormatFlagIsPacked,
        mBytesPerPacket: audio::FRAME_BYTES as u32,
        mFramesPerPacket: 1,
        mBytesPerFrame: audio::FRAME_BYTES as u32,
        mChannelsPerFrame: 2,
        mBitsPerChannel: 16,
        mReserved: 0,
    };
    let mut made: *const CMAudioFormatDescription = std::ptr::null();
    // SAFETY: no channel layout and no extra data are given; the result is ours.
    unsafe {
        let status = CMAudioFormatDescriptionCreate(
            None,
            NonNull::from(&mut layout),
            0,
            std::ptr::null(),
            0,
            std::ptr::null(),
            None,
            NonNull::from(&mut made),
        );
        NonNull::new(made.cast_mut())
            .filter(|_| status == 0)
            .map(|made| CFRetained::from_raw(made))
            .ok_or_else(|| format!("the sound could not be described ({status})"))
    }
}

/// A piece of the spool as the writer wants it, starting at frame `from`.
fn sample_buffer(
    samples: &mut [u8],
    from: u64,
    format: &CMAudioFormatDescription,
) -> Result<CFRetained<CMSampleBuffer>, String> {
    let failed = |status: i32| format!("a piece of sound could not be made ({status})");
    let length = samples.len();
    let bytes = NonNull::new(samples.as_mut_ptr().cast()).ok_or_else(|| failed(0))?;
    let start = CMTime {
        value: from as i64,
        timescale: audio::RATE as i32,
        flags: CMTimeFlags::Valid,
        epoch: 0,
    };
    // SAFETY: the block gets memory of its own, of the length of the samples, which are copied
    // into it; what is made is ours.
    unsafe {
        let mut block: *mut CMBlockBuffer = std::ptr::null_mut();
        let status = CMBlockBuffer::create_with_memory_block(
            None,
            std::ptr::null_mut(),
            length,
            None,
            std::ptr::null(),
            0,
            length,
            kCMBlockBufferAssureMemoryNowFlag,
            NonNull::from(&mut block),
        );
        let block = NonNull::new(block)
            .filter(|_| status == 0)
            .map(|block| CFRetained::from_raw(block))
            .ok_or_else(|| failed(status))?;
        let status = CMBlockBuffer::replace_data_bytes(bytes, &block, 0, length);
        if status != 0 {
            return Err(failed(status));
        }
        let mut made: *mut CMSampleBuffer = std::ptr::null_mut();
        let status = CMAudioSampleBufferCreateReadyWithPacketDescriptions(
            None,
            &block,
            format,
            (length / audio::FRAME_BYTES) as _,
            start,
            std::ptr::null(),
            NonNull::from(&mut made),
        );
        NonNull::new(made)
            .filter(|_| status == 0)
            .map(|made| CFRetained::from_raw(made))
            .ok_or_else(|| failed(status))
    }
}

/// The sound being written: its track, and how far it has got.
struct Track<'a> {
    spool: &'a mut SoundSpool,
    input: Retained<AVAssetWriterInput>,
    format: CFRetained<CMAudioFormatDescription>,
    piece: Vec<u8>,
    /// The next frame of the spool.
    from: u64,
}

impl Track<'_> {
    fn left(&self) -> bool {
        self.from < self.spool.len()
    }

    fn ready(&self) -> bool {
        self.left() && unsafe { self.input.isReadyForMoreMediaData() }
    }

    /// Appends the next piece; after the last the track is closed, so that the writer no longer
    /// waits for it. `false` when the writer refuses it.
    fn append(&mut self) -> Result<bool, String> {
        self.spool
            .read(self.from, SOUND_PIECE, &mut self.piece)
            .map_err(|error| crate::disk::io_text(&error))?;
        let buffer = sample_buffer(&mut self.piece, self.from, &self.format)?;
        if !unsafe { self.input.appendSampleBuffer(&buffer) } {
            return Ok(false);
        }
        self.from += (self.piece.len() / audio::FRAME_BYTES) as u64;
        if !self.left() {
            unsafe { self.input.markAsFinished() };
        }
        Ok(true)
    }
}

pub fn encode(
    path: &Path,
    clip: &Clip,
    mut load: impl FnMut(usize, &mut Vec<u8>) -> io::Result<()>,
    mut progress: impl FnMut(usize, usize),
    sound: Option<&mut SoundSpool>,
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
        let mut track = match sound.filter(|sound| sound.len() > 0) {
            Some(spool) => {
                let media = AVMediaTypeAudio.ok_or("the system has no sound writer")?;
                let settings = sound_settings()?;
                let input = AVAssetWriterInput::assetWriterInputWithMediaType_outputSettings(
                    media,
                    Some(&settings),
                );
                input.setExpectsMediaDataInRealTime(false);
                if !writer.canAddInput(&input) {
                    return Err("the writer takes no sound".to_string());
                }
                writer.addInput(&input);
                Some(Track {
                    spool,
                    input,
                    format: samples_format()?,
                    piece: Vec::new(),
                    from: 0,
                })
            }
            None => None,
        };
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

        // The two tracks are written in order of time. The writer may not be ready for the one
        // that is due while it waits for the other, so neither is waited for alone: a still
        // screen's one long picture would hold the sound back for ever.
        let mut rgba = Vec::new();
        let mut next = 0;
        let mut waited = Instant::now();
        loop {
            let pictures_left = next < count;
            let sound_left = track.as_ref().is_some_and(Track::left);
            if !pictures_left && !sound_left {
                break;
            }
            let picture_due = pictures_left
                && track.as_ref().is_none_or(|track| {
                    !track.left() || clip.starts[next] <= track.from * 1000 / audio::RATE
                });
            let picture_ready = pictures_left && input.isReadyForMoreMediaData();
            let sound_ready = track.as_ref().is_some_and(Track::ready);
            if picture_ready && (picture_due || !sound_ready) {
                load(next, &mut rgba).map_err(|error| crate::disk::io_text(&error))?;
                let buffer = pixel_buffer(clip.width, clip.height, &rgba)?;
                if !adaptor.appendPixelBuffer_withPresentationTime(&buffer, time(clip.starts[next]))
                {
                    writer.cancelWriting();
                    return Err(failure("a picture could not be written"));
                }
                next += 1;
                if next == count {
                    input.markAsFinished();
                }
                progress(next, count);
            } else if let Some(track) = track.as_mut().filter(|_| sound_ready) {
                if !track.append()? {
                    writer.cancelWriting();
                    return Err(failure("the sound could not be written"));
                }
            } else {
                if waited.elapsed() > WAIT || writer.status() == AVAssetWriterStatus::Failed {
                    writer.cancelWriting();
                    return Err(failure("the encoder stopped"));
                }
                std::thread::sleep(Duration::from_millis(2));
                continue;
            }
            waited = Instant::now();
        }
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

    /// Seconds of a 440 Hz tone, as the spool holds them.
    fn tone(seconds: u64) -> SoundSpool {
        let samples: Vec<u8> = (0..seconds * audio::RATE)
            .flat_map(|i| {
                let t = i as f64 / audio::RATE as f64;
                let level = ((t * 440.0 * std::f64::consts::TAU).sin() * 8000.0) as i16;
                [level.to_le_bytes(), level.to_le_bytes()].concat()
            })
            .collect();
        let mut sound = SoundSpool::create().unwrap();
        sound.add(0, &samples).unwrap();
        sound
    }

    /// How long the file says it is, from its `mvhd` box.
    fn length_ms(bytes: &[u8]) -> u64 {
        let at = bytes.windows(4).position(|part| part == b"mvhd").unwrap() + 4;
        let number = |from: usize, len: usize| {
            bytes[at + from..at + from + len]
                .iter()
                .fold(0u64, |n, &byte| n << 8 | u64::from(byte))
        };
        // After the version and flags: two dates, the units in a second, the length.
        let (scale, length) = if bytes[at] == 0 {
            (number(12, 4), number(16, 4))
        } else {
            (number(20, 4), number(24, 8))
        };
        length * 1000 / scale
    }

    /// A still screen is one long picture, and a picture may come long after the one before it:
    /// the sound between must not be held back, or the writer and the app wait for each other.
    #[test]
    fn a_clip_with_sound_has_a_sound_track_and_one_without_has_none() {
        let cases: [(&[u32], bool); 4] = [
            (&[20_000], true),
            (&[125, 15_000, 125], true),
            (&[125; 40], true),
            (&[125; 8], false),
        ];
        for (delays, with_sound) in cases {
            let end_ms: u64 = delays.iter().map(|&d| u64::from(d)).sum();
            let clip = Clip {
                width: 128,
                height: 96,
                bitrate: 200_000,
                quality: crate::gifenc::Quality::Medium,
                colours: Colours::Srgb,
                fps: 8,
                starts: super::super::starts(delays),
                end_ms,
            };
            let mut sound = with_sound.then(|| tone(end_ms / 1000));
            if let Some(sound) = sound.as_mut() {
                sound.finish(end_ms);
            }
            let path = std::env::temp_dir()
                .join(format!("desktop-toolkit-test-{}.mp4", uuid::Uuid::new_v4()));
            let made = encode(
                &path,
                &clip,
                |_, buffer| {
                    buffer.clear();
                    buffer.resize(128 * 96 * 4, 200);
                    Ok(())
                },
                |_, _| {},
                sound.as_mut(),
            );
            let bytes = std::fs::read(&path).unwrap_or_default();
            let _ = std::fs::remove_file(&path);
            made.unwrap();
            assert_eq!(bytes.windows(4).any(|part| part == b"mp4a"), with_sound);
            // The encoder's own start and end may add a little.
            let length = length_ms(&bytes);
            assert!(
                length.abs_diff(end_ms) <= 100,
                "{length} ms for {end_ms} ms"
            );
        }
    }

    #[test]
    fn a_picture_of_the_wrong_size_is_refused() {
        assert!(pixel_buffer(4, 4, &[0; 10]).is_err());
        assert!(pixel_buffer(4, 4, &[0; 64]).is_ok());
    }
}
