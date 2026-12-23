//! Windows' encoder: Media Foundation's sink writer with the system's H.264 encoder. Pictures are
//! given as RGB32 samples with the time each starts, so a recording that stood still or was
//! paused keeps its timing. Part of `mp4enc.rs`.

use std::io;
use std::path::Path;
use std::sync::OnceLock;

use windows::Win32::Media::MediaFoundation::{
    CODECAPI_AVEncCommonMaxBitRate, CODECAPI_AVEncCommonMeanBitRate,
    CODECAPI_AVEncCommonRateControlMode, CODECAPI_AVEncMPVDefaultBPictureCount,
    CODECAPI_AVEncMPVGOPSize, IMFAttributes, IMFMediaType, IMFSinkWriter, MF_MT_AVG_BITRATE,
    MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_RATE, MF_MT_FRAME_SIZE, MF_MT_INTERLACE_MODE,
    MF_MT_MAJOR_TYPE, MF_MT_MPEG2_PROFILE, MF_MT_PIXEL_ASPECT_RATIO, MF_MT_SUBTYPE,
    MF_MT_TRANSFER_FUNCTION, MF_MT_VIDEO_NOMINAL_RANGE, MF_MT_VIDEO_PRIMARIES, MF_MT_YUV_MATRIX,
    MF_SINK_WRITER_DISABLE_THROTTLING, MF_VERSION, MFCreateAttributes, MFCreateMediaType,
    MFCreateMemoryBuffer, MFCreateSample, MFCreateSinkWriterFromURL, MFMediaType_Video,
    MFNominalRange_0_255, MFNominalRange_16_235, MFSTARTUP_FULL, MFShutdown, MFStartup,
    MFVideoFormat_H264, MFVideoFormat_RGB32, MFVideoInterlace_Progressive, MFVideoPrimaries_BT709,
    MFVideoTransFunc_sRGB, MFVideoTransferMatrix_BT709,
    eAVEncCommonRateControlMode_PeakConstrainedVBR, eAVEncH264VProfile_High,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::core::{GUID, HSTRING};

use super::Clip;

/// A key frame this often, in seconds, so that a player can jump about.
const KEY_FRAME_SECONDS: u32 = 10;
/// The error of a thread that already has COM in another mode: COM is usable, and is not ours
/// to close.
const RPC_E_CHANGED_MODE: i32 = 0x8001_0106_u32 as i32;

/// Whether this computer can make an MP4: tried once with a real clip (a Windows N edition has
/// no H.264 encoder until the Media Feature Pack is installed), and remembered.
pub fn available() -> bool {
    static CAN: OnceLock<bool> = OnceLock::new();
    *CAN.get_or_init(|| {
        // On a thread of its own, so that no COM mode of the caller matters.
        std::thread::spawn(try_once).join().unwrap_or(false)
    })
}

fn try_once() -> bool {
    let path = std::env::temp_dir().join(format!(
        "desktop-toolkit-probe-{}.mp4",
        uuid::Uuid::new_v4()
    ));
    let clip = Clip {
        width: 128,
        height: 96,
        bitrate: 200_000,
        colours: super::Colours::Srgb,
        fps: 8,
        starts: vec![0, 125],
        end_ms: 250,
    };
    let made = encode(
        &path,
        &clip,
        |_, buffer| {
            buffer.clear();
            buffer.resize(128 * 96 * 4, 200);
            Ok(())
        },
        |_, _| {},
    );
    let _ = std::fs::remove_file(&path);
    made.is_ok()
}

/// COM and Media Foundation for as long as it lives, on the thread that made it.
struct Session {
    com: bool,
}

impl Session {
    fn new() -> Result<Self, String> {
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let com = if hr.is_ok() {
            true
        } else if hr.0 == RPC_E_CHANGED_MODE {
            false
        } else {
            return Err(format!("COM could not be started ({:#x})", hr.0));
        };
        if let Err(error) = unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL) } {
            if com {
                unsafe { CoUninitialize() };
            }
            return Err(format!("Media Foundation could not be started: {error}"));
        }
        Ok(Self { com })
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            let _ = MFShutdown();
            if self.com {
                CoUninitialize();
            }
        }
    }
}

/// Windows gives pixels in sRGB (a screen in HDR mode is not looked at).
pub fn wide_gamut(_display: u32) -> bool {
    false
}

fn text(what: &str, error: windows::core::Error) -> String {
    format!("{what}: {}", error.message().trim())
}

/// Two numbers in one, as Media Foundation keeps a size or a ratio.
fn pair(high: u32, low: u32) -> u64 {
    (u64::from(high) << 32) | u64::from(low)
}

/// The type of a picture, as it goes in (RGB32) or out (H.264): the size, the rate and the shape
/// of the pixels are the same.
fn media_type(clip: &Clip, subtype: GUID) -> Result<IMFMediaType, String> {
    let fail = |error| text("a media type could not be made", error);
    unsafe {
        let kind = MFCreateMediaType().map_err(fail)?;
        kind.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)
            .map_err(fail)?;
        kind.SetGUID(&MF_MT_SUBTYPE, &subtype).map_err(fail)?;
        kind.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)
            .map_err(fail)?;
        kind.SetUINT64(&MF_MT_FRAME_SIZE, pair(clip.width, clip.height))
            .map_err(fail)?;
        kind.SetUINT64(&MF_MT_FRAME_RATE, pair(clip.fps.max(1), 1))
            .map_err(fail)?;
        kind.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, pair(1, 1))
            .map_err(fail)?;
        // What the colours are: the primaries of sRGB (BT.709's are the same) and the sRGB curve
        // that a screen's pixels are made with, so that a player shows them as they were.
        kind.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)
            .map_err(fail)?;
        kind.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_sRGB.0 as u32)
            .map_err(fail)?;
        Ok(kind)
    }
}

/// What the encoder is asked besides the type: a bitrate that is a ceiling (a still screen
/// stays under it), a key frame now and then, and no B-frames. With the B-frames it makes by
/// itself, the pictures of a screen that scrolls come out as old and new on top of each other,
/// at any bitrate.
fn encoder_settings(clip: &Clip) -> Result<IMFAttributes, String> {
    let fail = |error| text("the encoder could not be set", error);
    let bitrate = u32::try_from(clip.bitrate).unwrap_or(u32::MAX);
    unsafe {
        let mut attributes = None;
        MFCreateAttributes(&mut attributes, 5).map_err(fail)?;
        let attributes = attributes.ok_or("the encoder could not be set")?;
        attributes
            .SetUINT32(
                &CODECAPI_AVEncCommonRateControlMode,
                eAVEncCommonRateControlMode_PeakConstrainedVBR.0 as u32,
            )
            .map_err(fail)?;
        attributes
            .SetUINT32(&CODECAPI_AVEncCommonMeanBitRate, bitrate)
            .map_err(fail)?;
        attributes
            .SetUINT32(&CODECAPI_AVEncCommonMaxBitRate, bitrate)
            .map_err(fail)?;
        attributes
            .SetUINT32(
                &CODECAPI_AVEncMPVGOPSize,
                clip.fps.max(1) * KEY_FRAME_SECONDS,
            )
            .map_err(fail)?;
        attributes
            .SetUINT32(&CODECAPI_AVEncMPVDefaultBPictureCount, 0)
            .map_err(fail)?;
        Ok(attributes)
    }
}

/// The writer of the file, with its one video stream, ready for pictures.
fn open(path: &Path, clip: &Clip) -> Result<(IMFSinkWriter, u32), String> {
    let name = path.to_str().ok_or("the file's name cannot be used")?;
    let fail = |error| text("the file could not be started", error);
    unsafe {
        let mut attributes = None;
        MFCreateAttributes(&mut attributes, 1).map_err(fail)?;
        let attributes = attributes.ok_or("the file could not be started")?;
        attributes
            .SetUINT32(&MF_SINK_WRITER_DISABLE_THROTTLING, 1)
            .map_err(fail)?;
        let writer =
            MFCreateSinkWriterFromURL(&HSTRING::from(name), None, &attributes).map_err(fail)?;

        let out = media_type(clip, MFVideoFormat_H264)?;
        let set = |error| text("the encoder refused the video", error);
        out.SetUINT32(
            &MF_MT_AVG_BITRATE,
            u32::try_from(clip.bitrate).unwrap_or(u32::MAX),
        )
        .map_err(set)?;
        out.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)
            .map_err(set)?;
        // The video is made from the RGB pictures with the BT.709 matrix, in the usual range of
        // video; without it a player picks the matrix by the picture's size.
        out.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)
            .map_err(set)?;
        out.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)
            .map_err(set)?;
        let stream = writer.AddStream(&out).map_err(set)?;

        let input = media_type(clip, MFVideoFormat_RGB32)?;
        input
            .SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_0_255.0 as u32)
            .map_err(set)?;
        // A stride above zero says that the rows are given top first.
        input
            .SetUINT32(&MF_MT_DEFAULT_STRIDE, clip.width * 4)
            .map_err(set)?;
        writer
            .SetInputMediaType(stream, &input, &encoder_settings(clip)?)
            .map_err(|error| text("this computer has no H.264 encoder", error))?;
        writer.BeginWriting().map_err(fail)?;
        Ok((writer, stream))
    }
}

/// One picture as a sample: BGRA (RGB32 as Windows has it) with the top row first.
fn sample(
    clip: &Clip,
    rgba: &[u8],
    start_ms: u64,
    next_ms: u64,
) -> Result<windows::Win32::Media::MediaFoundation::IMFSample, String> {
    let (w, h) = (clip.width as usize, clip.height as usize);
    if rgba.len() != w * h * 4 {
        return Err("a picture of the wrong size".to_string());
    }
    let fail = |error| text("a picture could not be made", error);
    let len = w * h * 4;
    unsafe {
        let buffer = MFCreateMemoryBuffer(len as u32).map_err(fail)?;
        let mut at = std::ptr::null_mut();
        buffer.Lock(&mut at, None, None).map_err(fail)?;
        let to = std::slice::from_raw_parts_mut(at, len);
        copy_as_bgra(rgba, to);
        buffer.Unlock().map_err(fail)?;
        buffer.SetCurrentLength(len as u32).map_err(fail)?;
        let sample = MFCreateSample().map_err(fail)?;
        sample.AddBuffer(&buffer).map_err(fail)?;
        // Times are in units of 100 ns.
        sample
            .SetSampleTime((start_ms * 10_000) as i64)
            .map_err(fail)?;
        sample
            .SetSampleDuration((next_ms.saturating_sub(start_ms) * 10_000) as i64)
            .map_err(fail)?;
        Ok(sample)
    }
}

/// RGBA becomes BGRA; the rows stay in their order.
fn copy_as_bgra(rgba: &[u8], to: &mut [u8]) {
    let (from, _) = rgba.as_chunks::<4>();
    let (to, _) = to.as_chunks_mut::<4>();
    for (to, from) in to.iter_mut().zip(from) {
        *to = [from[2], from[1], from[0], from[3]];
    }
}

pub fn encode(
    path: &Path,
    clip: &Clip,
    mut load: impl FnMut(usize, &mut Vec<u8>) -> io::Result<()>,
    mut progress: impl FnMut(usize, usize),
) -> Result<(), String> {
    // A writer replaces a file that is there, but a half-written one should not stay.
    let _ = std::fs::remove_file(path);
    let _session = Session::new()?;
    let count = clip.starts.len();
    let made = (|| {
        let (writer, stream) = open(path, clip)?;
        let mut rgba = Vec::new();
        for (i, &start) in clip.starts.iter().enumerate() {
            load(i, &mut rgba).map_err(|error| crate::disk::io_text(&error))?;
            let next = clip.starts.get(i + 1).copied().unwrap_or(clip.end_ms);
            let picture = sample(clip, &rgba, start, next)?;
            unsafe { writer.WriteSample(stream, &picture) }
                .map_err(|error| text("a picture could not be written", error))?;
            progress(i + 1, count);
        }
        unsafe { writer.Finalize() }.map_err(|error| text("the file could not be finished", error))
    })();
    if made.is_err() {
        let _ = std::fs::remove_file(path);
    }
    made
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A real file, made by the system's encoder: it is an MP4 (the `ftyp` box first, a `moov`
    /// box in it) of some size, with every picture written. Skipped where the computer has no
    /// H.264 encoder (a Windows N edition without its media pack).
    #[test]
    fn the_system_writes_an_mp4() {
        if !available() {
            eprintln!("no H.264 encoder here: skipped");
            return;
        }
        let (width, height) = (320u32, 200u32);
        let path =
            std::env::temp_dir().join(format!("desktop-toolkit-test-{}.mp4", uuid::Uuid::new_v4()));
        let delays = [125u32; 12];
        let clip = Clip {
            width,
            height,
            bitrate: 200_000,
            colours: super::super::Colours::Srgb,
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
        // B-frames would be written with a table of their own order, and spoil the pictures.
        assert!(!bytes.windows(4).any(|part| part == b"ctts"));
        assert!(bytes.len() > 1000);
    }

    #[test]
    fn rows_keep_their_order_and_red_and_blue_are_swapped() {
        // Two rows of one pixel: RGBA top, RGBA bottom.
        let rgba = [1, 2, 3, 255, 10, 20, 30, 255];
        let mut to = [0u8; 8];
        copy_as_bgra(&rgba, &mut to);
        assert_eq!(to, [3, 2, 1, 255, 30, 20, 10, 255]);
    }

    #[test]
    fn a_picture_of_the_wrong_size_is_refused() {
        let clip = Clip {
            width: 4,
            height: 4,
            bitrate: 100_000,
            colours: super::super::Colours::Srgb,
            fps: 8,
            starts: vec![0],
            end_ms: 100,
        };
        assert!(sample(&clip, &[0; 10], 0, 100).is_err());
    }

    #[test]
    fn a_file_name_that_is_not_text_is_not_a_panic() {
        // An empty clip is refused before the system is asked, by `mp4enc::encode`; here the
        // writer itself is given a folder that is not there.
        let clip = Clip {
            width: 4,
            height: 4,
            bitrate: 100_000,
            colours: super::super::Colours::Srgb,
            fps: 8,
            starts: vec![0],
            end_ms: 100,
        };
        let path = std::env::temp_dir()
            .join("desktop-toolkit-no-such-folder")
            .join("x.mp4");
        let made = encode(
            &path,
            &clip,
            |_, b| {
                b.clear();
                b.resize(64, 0);
                Ok(())
            },
            |_, _| {},
        );
        assert!(made.is_err());
    }
}
