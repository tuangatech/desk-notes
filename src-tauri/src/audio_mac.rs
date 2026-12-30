//! What a Mac plays, taken by ScreenCaptureKit (macOS 13 or later): a stream of its own, as
//! `xcap`'s gives pictures only. The system is asked for 48 kHz stereo; its samples are floating
//! point and are made 16-bit here. It needs the Screen Recording permission that the pictures
//! need, which `rec.rs` asks about before this is started. Part of `audio.rs`.

use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use block2::RcBlock;
use dispatch2::{DispatchQueue, DispatchQueueAttr, DispatchRetained};
use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2::{AnyThread, DefinedClass, available, define_class, msg_send};
use objc2_core_audio_types::{
    AudioBuffer, AudioStreamBasicDescription, kAudioFormatFlagIsFloat,
    kAudioFormatFlagIsNonInterleaved, kAudioFormatLinearPCM,
};
use objc2_core_foundation::CFRetained;
use objc2_core_media::{
    CMAudioFormatDescriptionGetStreamBasicDescription, CMBlockBuffer, CMClock, CMSampleBuffer,
    CMTime, CMTimeFlags, kCMSampleBufferFlag_AudioBufferList_Assure16ByteAlignment,
};
use objc2_foundation::{NSArray, NSError, NSObject};
use objc2_screen_capture_kit::{
    SCContentFilter, SCShareableContent, SCStream, SCStreamConfiguration, SCStreamOutput,
    SCStreamOutputType, SCWindow,
};

use super::{Piece, RATE, pcm16, stamped};

/// How long each answer of ScreenCaptureKit is waited for.
const WITHIN: Duration = Duration::from_secs(5);

/// What the bar says when the sound cannot be taken (spec 19.2a). What the system said goes to
/// the terminal: it can be too long for the bar.
const CANNOT: &str = "Couldn't record the computer's sound";

/// Sound came to ScreenCaptureKit with macOS 13.
pub fn available() -> bool {
    available!(macos = 13.0)
}

pub struct Capture {
    stream: Retained<SCStream>,
    /// The stream does not keep these alive by itself.
    _output: Retained<Output>,
    _queue: DispatchRetained<DispatchQueue>,
}

impl Drop for Capture {
    /// Waits for the stream to stop, 5 s at most, so a capture is not to be dropped on the main
    /// thread: the recorder drops it on its own.
    fn drop(&mut self) {
        let (handler, stopped) = completion();
        unsafe { self.stream.stopCaptureWithCompletionHandler(Some(&handler)) };
        // Nothing is to be done with a stream that does not stop: what it still sends finds no
        // one listening.
        let _ = stopped.recv_timeout(WITHIN);
    }
}

pub fn start(pieces: Sender<Piece>) -> Result<Capture, String> {
    open(pieces).map_err(|error| {
        eprintln!("recording: the computer's sound: {error}");
        CANNOT.to_string()
    })
}

fn open(pieces: Sender<Piece>) -> Result<Capture, String> {
    if !available() {
        return Err("macOS 13 or later is needed".to_string());
    }
    let content = shareable_content()?;
    unsafe {
        // The sound is the whole computer's whichever screen is named; the stream needs one.
        let display = content
            .displays()
            .firstObject()
            .ok_or("there is no screen to make a stream of")?;
        let filter = SCContentFilter::initWithDisplay_excludingWindows(
            SCContentFilter::alloc(),
            &display,
            &NSArray::<SCWindow>::new(),
        );
        let configuration = SCStreamConfiguration::new();
        configuration.setCapturesAudio(true);
        configuration.setSampleRate(RATE as isize);
        configuration.setChannelCount(2);
        // The pictures are not looked at: as few and as small as can be.
        configuration.setWidth(2);
        configuration.setHeight(2);
        configuration.setMinimumFrameInterval(CMTime {
            value: 1,
            timescale: 1,
            flags: CMTimeFlags::Valid,
            epoch: 0,
        });
        let stream = SCStream::initWithFilter_configuration_delegate(
            SCStream::alloc(),
            &filter,
            &configuration,
            None,
        );

        let output = Output::new(pieces);
        let protocol: &ProtocolObject<dyn SCStreamOutput> = ProtocolObject::from_ref(&*output);
        let queue = DispatchQueue::new("DesktopToolkitSound", DispatchQueueAttr::SERIAL);
        // The pictures are taken too, and dropped: a stream that has no one for them says so in
        // the system's log at every one.
        for kind in [SCStreamOutputType::Screen, SCStreamOutputType::Audio] {
            stream
                .addStreamOutput_type_sampleHandlerQueue_error(protocol, kind, Some(&queue))
                .map_err(|error| error.localizedDescription().to_string())?;
        }

        let (handler, started) = completion();
        stream.startCaptureWithCompletionHandler(Some(&handler));
        // So that the channel closes if the system lets go of the block without calling it.
        drop(handler);
        // Made before the answer is looked at: one that did not come in time is stopped too.
        let capture = Capture {
            stream,
            _output: output,
            _queue: queue,
        };
        started
            .recv_timeout(WITHIN)
            .map_err(|_| "the capture did not start in time".to_string())??;
        Ok(capture)
    }
}

type Handler = RcBlock<dyn Fn(*mut NSError)>;
type Answer = Receiver<Result<(), String>>;

/// A completion handler of a stream, and where its answer arrives.
fn completion() -> (Handler, Answer) {
    let (done, answer) = mpsc::channel();
    let handler = RcBlock::new(move |error: *mut NSError| {
        // SAFETY: the system gives null or an error that lives as long as the call.
        let result = match unsafe { error.as_ref() } {
            None => Ok(()),
            Some(error) => Err(error.localizedDescription().to_string()),
        };
        let _ = done.send(result);
    });
    (handler, answer)
}

/// The screens, which the system only gives to a completion handler.
fn shareable_content() -> Result<Retained<SCShareableContent>, String> {
    let (done, answer) = mpsc::channel::<Result<Retained<SCShareableContent>, String>>();
    let handler = RcBlock::new(
        move |content: *mut SCShareableContent, error: *mut NSError| {
            // SAFETY: each is null or an object that lives as long as the call; the content is
            // retained to outlive it.
            let result = match unsafe { error.as_ref() } {
                Some(error) => Err(error.localizedDescription().to_string()),
                None => unsafe { Retained::retain(content) }
                    .ok_or_else(|| "the system gave no list of the screens".to_string()),
            };
            let _ = done.send(result);
        },
    );
    unsafe { SCShareableContent::getShareableContentWithCompletionHandler(&handler) };
    drop(handler);
    answer
        .recv_timeout(WITHIN)
        .map_err(|_| "the system did not list the screens in time".to_string())?
}

struct Ivars {
    pieces: Sender<Piece>,
    /// Said once that a piece could not be read, not for each.
    unread: AtomicBool,
}

define_class!(
    // SAFETY: NSObject has no rules for subclasses, and nothing is done when one is dropped.
    #[unsafe(super(NSObject))]
    #[name = "DesktopToolkitSoundOutput"]
    #[ivars = Ivars]
    struct Output;

    unsafe impl NSObjectProtocol for Output {}

    unsafe impl SCStreamOutput for Output {
        #[unsafe(method(stream:didOutputSampleBuffer:ofType:))]
        #[allow(non_snake_case)]
        unsafe fn stream_didOutputSampleBuffer_ofType(
            &self,
            _stream: &SCStream,
            sample_buffer: &CMSampleBuffer,
            kind: SCStreamOutputType,
        ) {
            if kind != SCStreamOutputType::Audio {
                return;
            }
            match piece(sample_buffer) {
                Some(piece) => {
                    let _ = self.ivars().pieces.send(piece);
                }
                None => {
                    if !self.ivars().unread.swap(true, Ordering::Relaxed) {
                        eprintln!("recording: the computer's sound: a piece could not be read");
                    }
                }
            }
        }
    }
);

impl Output {
    fn new(pieces: Sender<Piece>) -> Retained<Self> {
        let this = Self::alloc().set_ivars(Ivars {
            pieces,
            unread: AtomicBool::new(false),
        });
        // SAFETY: NSObject's `init` takes nothing and returns the object.
        unsafe { msg_send![super(this), init] }
    }
}

/// An `AudioBufferList` with room for both channels: the system's type has room written for one.
#[repr(C)]
struct Buffers {
    count: u32,
    each: [AudioBuffer; 2],
}

/// What the system sent, as a piece of the spool; `None` for what is not the sound asked for.
fn piece(sample: &CMSampleBuffer) -> Option<Piece> {
    let format = unsafe { described(sample)? };
    if format.mFormatID != kAudioFormatLinearPCM
        || format.mFormatFlags & kAudioFormatFlagIsFloat == 0
        || format.mBitsPerChannel != 32
    {
        return None;
    }
    let frames = usize::try_from(unsafe { sample.num_samples() }).ok()?;

    let empty = || AudioBuffer {
        mNumberChannels: 0,
        mDataByteSize: 0,
        mData: std::ptr::null_mut(),
    };
    let mut list = Buffers {
        count: 0,
        each: [empty(), empty()],
    };
    let mut block: *mut CMBlockBuffer = std::ptr::null_mut();
    // SAFETY: the list has room for the size given; a list that needs more is refused.
    let status = unsafe {
        sample.audio_buffer_list_with_retained_block_buffer(
            std::ptr::null_mut(),
            (&raw mut list).cast(),
            size_of::<Buffers>(),
            None,
            None,
            kCMSampleBufferFlag_AudioBufferList_Assure16ByteAlignment,
            &mut block,
        )
    };
    // The samples live as long as this.
    let _block = NonNull::new(block).map(|block| unsafe { CFRetained::from_raw(block) });
    if status != 0 {
        return None;
    }

    // SAFETY: a buffer the system filled holds `mDataByteSize` bytes of `f32`, 16-byte aligned.
    let floats = |buffer: &AudioBuffer| -> Option<&[f32]> {
        let data = NonNull::new(buffer.mData.cast::<f32>())?;
        let length = buffer.mDataByteSize as usize / size_of::<f32>();
        Some(unsafe { std::slice::from_raw_parts(data.as_ptr(), length) })
    };
    let channels = format.mChannelsPerFrame as usize;
    let apart = format.mFormatFlags & kAudioFormatFlagIsNonInterleaved != 0;
    // Where each side starts, and how far apart its samples are.
    let (left, right, step) = match (list.count, channels) {
        (2, 2) if apart => (floats(&list.each[0])?, floats(&list.each[1])?, 1),
        (1, 2) if !apart => {
            let both = floats(&list.each[0])?;
            (both, both.get(1..)?, 2)
        }
        (1, 1) => {
            let one = floats(&list.each[0])?;
            (one, one, 1)
        }
        _ => return None,
    };
    let samples = pcm16(
        left.iter().step_by(step).take(frames),
        right.iter().step_by(step).take(frames),
    );
    Some(Piece {
        ended: ended(sample, samples.len() / super::FRAME_BYTES),
        samples,
    })
}

/// The format of the samples, as the system describes it.
unsafe fn described(sample: &CMSampleBuffer) -> Option<AudioStreamBasicDescription> {
    unsafe {
        let description = sample.format_description()?;
        CMAudioFormatDescriptionGetStreamBasicDescription(&description)
            .as_ref()
            .copied()
    }
}

/// When the last frame of a piece was played: the system stamps its first one by the host's
/// clock. A piece that waited is not taken for a new one.
fn ended(sample: &CMSampleBuffer, frames: usize) -> Instant {
    let taken = Instant::now();
    let (first, now) = unsafe {
        (
            sample.presentation_time_stamp(),
            CMClock::host_time_clock().time(),
        )
    };
    let tenths = |time: CMTime| {
        (time.flags.contains(CMTimeFlags::Valid) && time.timescale > 0)
            .then(|| i128::from(time.value) * 10_000_000 / i128::from(time.timescale))
    };
    match (tenths(now), tenths(first)) {
        (Some(now), Some(first)) => {
            let length = frames as i128 * 10_000_000 / i128::from(RATE);
            stamped(taken, now - first - length)
        }
        _ => taken,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// By hand on a Mac, while something plays, from a terminal that has the Screen Recording
    /// permission: `cargo test the_computers_sound_arrives -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn the_computers_sound_arrives() {
        let (pieces, heard) = mpsc::channel();
        let began = Instant::now();
        let capture = start(pieces).expect("the capture starts");
        println!("started in {:?}", began.elapsed());
        std::thread::sleep(Duration::from_secs(3));
        drop(capture);
        let (mut count, mut frames, mut loudest) = (0u32, 0usize, 0u16);
        let (mut first, mut last) = (None, None);
        for piece in heard.try_iter() {
            count += 1;
            frames += piece.samples.len() / super::super::FRAME_BYTES;
            for pair in piece.samples.as_chunks::<2>().0 {
                loudest = loudest.max(i16::from_le_bytes(*pair).unsigned_abs());
            }
            first = first.or(Some(piece.ended));
            last = Some(piece.ended);
        }
        let span = first.zip(last).map(|(a, b): (Instant, Instant)| b - a);
        println!("{count} pieces, {frames} frames over {span:?}, loudest {loudest}");
        assert!(count > 0, "no sound arrived");
    }
}
