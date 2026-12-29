//! What Windows plays, taken by WASAPI loopback from the default output. The system is asked for
//! the spool's own format, so nothing is converted here. Part of `audio.rs`.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::Media::Audio::{
    AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
    AUDCLNT_STREAMFLAGS_LOOPBACK, AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, IAudioCaptureClient,
    IAudioClient, IMMDeviceEnumerator, MMDeviceEnumerator, WAVE_FORMAT_PCM, WAVEFORMATEX, eConsole,
    eRender,
};
use windows::Win32::System::Com::{
    CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};

use super::{FRAME_BYTES, Piece, RATE};

/// How often the sound that has come is taken.
const EVERY: Duration = Duration::from_millis(10);
/// The room the system is asked to keep, in units of 100 ns: a second, so that a busy moment
/// loses nothing.
const BUFFER: i64 = 10_000_000;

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
    match started.recv_timeout(Duration::from_secs(5)) {
        Ok(Ok(())) => Ok(capture),
        Ok(Err(error)) => Err(format!("Couldn't record the computer's sound: {error}")),
        Err(_) => Err("Couldn't record the computer's sound".to_string()),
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
            let (mut frames, mut flags) = (0u32, 0u32);
            capture.GetBuffer(&mut data, &mut frames, &mut flags, None, None)?;
            let len = frames as usize * FRAME_BYTES;
            let samples = if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                vec![0; len]
            } else {
                std::slice::from_raw_parts(data, len).to_vec()
            };
            capture.ReleaseBuffer(frames)?;
            let _ = pieces.send(Piece {
                ended: Instant::now(),
                samples,
            });
        }
    }
    Ok(())
}
