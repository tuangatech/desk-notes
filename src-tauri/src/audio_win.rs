//! What Windows plays, taken by WASAPI loopback from the default output. The system is asked for
//! the spool's own format, so nothing is converted here. Part of `audio.rs`.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR, AUDCLNT_SHAREMODE_SHARED,
    AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM, AUDCLNT_STREAMFLAGS_LOOPBACK,
    AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, IAudioCaptureClient, IAudioClient,
    IMMDeviceEnumerator, MMDeviceEnumerator, WAVE_FORMAT_PCM, WAVEFORMATEX, eConsole, eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

use super::{FRAME_BYTES, Piece, RATE};

/// How often the sound that has come is taken.
const EVERY: Duration = Duration::from_millis(10);
/// The room the system is asked to keep, in units of 100 ns: a second, so that a busy moment
/// loses nothing.
const BUFFER: i64 = 10_000_000;

/// What the bar says when the sound cannot be taken (spec 19.2a). What the system said goes to
/// the terminal: it can be too long for the bar.
const CANNOT: &str = "Couldn't record the computer's sound";

pub struct Capture {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

pub fn start(pieces: Sender<Piece>) -> Result<Capture, String> {
    let stop = Arc::new(AtomicBool::new(false));
    let (ready, started) = mpsc::channel();
    let stopped = Arc::clone(&stop);
    let thread = std::thread::spawn(move || run(&pieces, &stopped, &ready));
    let capture = Capture {
        stop,
        thread: Some(thread),
    };
    answered(capture, &started, Duration::from_secs(5))
}

/// The capture, once its thread says that it runs. One that does not answer in time is told to
/// stop and left to itself: waiting for a thread stuck in a system call would hang here too.
fn answered(
    mut capture: Capture,
    started: &Receiver<Result<(), String>>,
    within: Duration,
) -> Result<Capture, String> {
    match started.recv_timeout(within) {
        Ok(Ok(())) => Ok(capture),
        Ok(Err(error)) => {
            eprintln!("recording: the computer's sound: {error}");
            Err(CANNOT.to_string())
        }
        Err(_) => {
            capture.thread = None;
            Err(CANNOT.to_string())
        }
    }
}

fn run(pieces: &Sender<Piece>, stop: &AtomicBool, ready: &Sender<Result<(), String>>) {
    // A thread of its own, so its COM mode is ours to set.
    if unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_err() {
        let _ = ready.send(Err("COM could not be started".to_string()));
        return;
    }
    match open() {
        Ok((client, capture)) => {
            let _ = ready.send(Ok(()));
            while !stop.load(Ordering::Relaxed) {
                // An output that went away gives an error: the rest of the recording is silent.
                if take(&capture, pieces).is_err() {
                    break;
                }
                std::thread::sleep(EVERY);
            }
            let _ = unsafe { client.Stop() };
        }
        Err(error) => {
            let _ = ready.send(Err(error.message().trim().to_string()));
        }
    }
    unsafe { CoUninitialize() };
}

fn open() -> windows::core::Result<(IAudioClient, IAudioCaptureClient)> {
    let format = WAVEFORMATEX {
        wFormatTag: WAVE_FORMAT_PCM as u16,
        nChannels: 2,
        nSamplesPerSec: RATE as u32,
        nAvgBytesPerSec: RATE as u32 * FRAME_BYTES as u32,
        nBlockAlign: FRAME_BYTES as u16,
        wBitsPerSample: 16,
        cbSize: 0,
    };
    unsafe {
        let devices: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let output = devices.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let client: IAudioClient = output.Activate(CLSCTX_ALL, None)?;
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK
                | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
                | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
            BUFFER,
            0,
            &format,
            None,
        )?;
        let capture: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        Ok((client, capture))
    }
}

/// Sends every packet that is waiting.
fn take(capture: &IAudioCaptureClient, pieces: &Sender<Piece>) -> windows::core::Result<()> {
    unsafe {
        while capture.GetNextPacketSize()? > 0 {
            let mut data = std::ptr::null_mut();
            let (mut frames, mut flags, mut first_at) = (0u32, 0u32, 0u64);
            capture.GetBuffer(
                &mut data,
                &mut frames,
                &mut flags,
                None,
                Some(&mut first_at),
            )?;
            let len = frames as usize * FRAME_BYTES;
            let samples = if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                vec![0; len]
            } else {
                std::slice::from_raw_parts(data, len).to_vec()
            };
            capture.ReleaseBuffer(frames)?;
            let taken = Instant::now();
            let timed = flags & AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR.0 as u32 == 0;
            let ended = match clock() {
                Some(now) if timed => ended(taken, now, first_at, frames),
                _ => taken,
            };
            let _ = pieces.send(Piece { ended, samples });
        }
    }
    Ok(())
}

/// The system's clock now, in units of 100 ns, as a packet's time is given.
fn clock() -> Option<u64> {
    let (mut count, mut a_second) = (0i64, 0i64);
    unsafe {
        QueryPerformanceCounter(&mut count).ok()?;
        QueryPerformanceFrequency(&mut a_second).ok()?;
    }
    Some((i128::from(count) * 10_000_000 / i128::from(a_second.max(1))) as u64)
}

/// When the last frame of a packet was played. It is not when the packet is taken: after a
/// busy moment several wait, each from an earlier time. `first_at` is the system's clock at the
/// packet's first frame, `now` the same clock at `taken`. A time that cannot be right, further
/// off than twice the room the system keeps, gives `taken`.
fn ended(taken: Instant, now: u64, first_at: u64, frames: u32) -> Instant {
    let length = u64::from(frames) * 10_000_000 / RATE;
    let ago = i128::from(now) - i128::from(first_at) - i128::from(length);
    if ago.unsigned_abs() > 2 * BUFFER as u128 {
        return taken;
    }
    let by = Duration::from_nanos(ago.unsigned_abs() as u64 * 100);
    if ago >= 0 {
        taken.checked_sub(by).unwrap_or(taken)
    } else {
        taken + by
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_packet_that_waited_keeps_its_own_time() {
        let taken = Instant::now() + Duration::from_secs(60);
        let ms = Duration::from_millis;
        // 480 frames are 10 ms. Three packets taken at one moment, 300 ms after the first.
        let now = 50_000_000;
        assert_eq!(ended(taken, now, now - 3_000_000, 480), taken - ms(290));
        assert_eq!(ended(taken, now, now - 2_900_000, 480), taken - ms(280));
        assert_eq!(ended(taken, now, now, 480), taken + ms(10));
        // No time, or one from long ago.
        assert_eq!(ended(taken, now, 0, 480), taken);
        assert_eq!(ended(taken, now, now + 30_000_000, 480), taken);
    }

    #[test]
    fn the_bar_is_told_only_that_the_sound_could_not_be_taken() {
        let (ready, started) = mpsc::channel();
        ready
            .send(Err("what the system said, at length ".repeat(8)))
            .unwrap();
        let capture = Capture {
            stop: Arc::new(AtomicBool::new(false)),
            thread: None,
        };
        let said = answered(capture, &started, Duration::from_secs(1)).err();
        assert_eq!(said.as_deref(), Some(CANNOT));
    }

    #[test]
    fn a_thread_that_does_not_answer_is_not_waited_for() {
        let (release, held) = mpsc::channel::<()>();
        let (_ready, started) = mpsc::channel();
        let capture = Capture {
            stop: Arc::new(AtomicBool::new(false)),
            thread: Some(std::thread::spawn(move || {
                let _ = held.recv_timeout(Duration::from_secs(20));
            })),
        };
        let began = Instant::now();
        assert!(answered(capture, &started, Duration::from_millis(20)).is_err());
        assert!(began.elapsed() < Duration::from_secs(5));
        drop(release);
    }
}
