//! The computer's sound for an MP4 (spec 19.2a, technical design 21.17): where each piece that
//! the system captures goes, and the temporary file that holds the sound until Stop. The
//! capture is the system's (`audio_win.rs`); what is here has no system calls.

use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::time::Instant;

/// Samples a second, each a "frame" of a left and a right value of 16 bits.
pub const RATE: u64 = 48_000;
pub const FRAME_BYTES: usize = 4;
/// What the sound takes in the MP4: AAC at 128 kbit/s, whatever the quality.
pub const AAC_BYTES_A_SECOND: u64 = 16_000;
/// A piece that starts this close to where the sound ends is written right after it: pieces
/// arrive a little unevenly, and a gap or a cut for each would click.
const TOLERANCE: u64 = RATE / 10;

/// A piece of sound as it arrived.
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Piece {
    /// When its last frame was taken.
    pub ended: Instant,
    /// Interleaved 16-bit stereo at [`RATE`].
    pub samples: Vec<u8>,
}

/// Whether this computer's sound can be recorded. A Mac's capture is step A3 of the design.
pub const fn available() -> bool {
    cfg!(windows)
}

/// About how many bytes `ms` of sound takes in the MP4.
pub fn encoded_bytes(ms: u64) -> u64 {
    ms * AAC_BYTES_A_SECOND / 1000
}

pub fn frames_of_ms(ms: u64) -> u64 {
    ms * RATE / 1000
}

/// What to do with a piece of `len` frames that belongs at `start` when `have` frames are kept:
/// the silence to write first, and the frames of its head to leave out.
fn placement(have: u64, start: i64, len: u64) -> (u64, u64) {
    let off = start - have as i64;
    if have > 0 && off.unsigned_abs() <= TOLERANCE {
        (0, 0)
    } else if off >= 0 {
        (off as u64, 0)
    } else {
        (0, off.unsigned_abs().min(len))
    }
}

/// The sound kept so far, unpacked, in a temporary file. Deleted when this is dropped.
pub struct SoundSpool {
    file: File,
    path: PathBuf,
    frames: u64,
}

impl SoundSpool {
    pub fn create() -> io::Result<SoundSpool> {
        let path = std::env::temp_dir().join(format!(
            "{}{}.pcm",
            crate::rec::TEMP_PREFIX,
            uuid::Uuid::new_v4()
        ));
        let file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path)?;
        Ok(SoundSpool {
            file,
            path,
            frames: 0,
        })
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    /// How many frames are kept.
    pub fn len(&self) -> u64 {
        self.frames
    }

    /// Keeps a piece that belongs at frame `start` of the recording (before 0 for one that
    /// began before the first picture).
    pub fn add(&mut self, start: i64, samples: &[u8]) -> io::Result<()> {
        let len = (samples.len() / FRAME_BYTES) as u64;
        let (silence, skip) = placement(self.frames, start, len);
        if skip >= len {
            return Ok(());
        }
        // A file made longer reads as zeros, which is silence.
        self.set_frames(self.frames + silence)?;
        self.file
            .seek(SeekFrom::Start(self.frames * FRAME_BYTES as u64))?;
        self.file
            .write_all(&samples[skip as usize * FRAME_BYTES..len as usize * FRAME_BYTES])?;
        self.frames += len - skip;
        Ok(())
    }

    /// Drops what comes after `ms`, as the pictures are dropped at a Pause.
    pub fn cut_to(&mut self, ms: u64) -> io::Result<()> {
        if frames_of_ms(ms) < self.frames {
            self.set_frames(frames_of_ms(ms))?;
        }
        Ok(())
    }

    /// Makes the sound exactly `ms` long, as the recording is. The file is left as it is, so
    /// that a full disk cannot lose the recording here: what it does not hold is read as silence.
    pub fn finish(&mut self, ms: u64) {
        self.frames = frames_of_ms(ms);
    }

    fn set_frames(&mut self, frames: u64) -> io::Result<()> {
        if frames != self.frames {
            self.file.set_len(frames * FRAME_BYTES as u64)?;
            self.frames = frames;
        }
        Ok(())
    }

    #[cfg_attr(not(windows), allow(dead_code))]
    /// Puts up to `most` frames from frame `from` in `buffer`; none at the end.
    pub fn read(&mut self, from: u64, most: u64, buffer: &mut Vec<u8>) -> io::Result<()> {
        let count = self.frames.saturating_sub(from).min(most);
        let bytes = count * FRAME_BYTES as u64;
        buffer.clear();
        self.file.seek(SeekFrom::Start(from * FRAME_BYTES as u64))?;
        Read::by_ref(&mut self.file)
            .take(bytes)
            .read_to_end(buffer)?;
        buffer.resize(bytes as usize, 0);
        Ok(())
    }
}

impl Drop for SoundSpool {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// Starts taking what the computer plays; each piece is sent to `pieces`. It goes on until the
/// capture is dropped.
pub fn start(pieces: Sender<Piece>) -> Result<platform::Capture, String> {
    platform::start(pieces)
}

#[cfg(windows)]
#[path = "audio_win.rs"]
mod platform;

/// A Mac's capture is step A3 of the design; until then there is no sound there.
#[cfg(not(windows))]
mod platform {
    use super::Piece;
    use std::sync::mpsc::Sender;

    #[allow(dead_code)]
    pub struct Capture;

    pub fn start(_pieces: Sender<Piece>) -> Result<Capture, String> {
        Err("Couldn't record the computer's sound".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(value: u8, frames: u64) -> Vec<u8> {
        vec![value; frames as usize * FRAME_BYTES]
    }

    fn all(spool: &mut SoundSpool) -> Vec<u8> {
        let mut buffer = Vec::new();
        spool.read(0, u64::MAX, &mut buffer).unwrap();
        buffer.iter().step_by(FRAME_BYTES).copied().collect()
    }

    #[test]
    fn pieces_that_follow_each_other_are_joined() {
        assert_eq!(placement(48_000, 48_000 + 960, 480), (0, 0));
        assert_eq!(placement(48_000, 48_000 - 960, 480), (0, 0));
    }

    #[test]
    fn a_gap_is_silence_and_an_overlap_is_cut() {
        assert_eq!(placement(48_000, 96_000, 480), (48_000, 0));
        assert_eq!(placement(48_000, 24_000, 48_000), (0, 24_000));
        assert_eq!(placement(48_000, 0, 480), (0, 480));
    }

    #[test]
    fn the_first_piece_is_placed_exactly() {
        assert_eq!(placement(0, -100, 480), (0, 100));
        assert_eq!(placement(0, 100, 480), (100, 0));
    }

    #[test]
    fn the_spool_fills_gaps_with_silence_and_cuts_and_pads() {
        let mut spool = SoundSpool::create().unwrap();
        spool.add(-2, &piece(1, 4)).unwrap();
        spool.add(10_000, &piece(2, 2)).unwrap();
        let kept = all(&mut spool);
        assert_eq!(spool.len(), 10_002);
        assert_eq!(&kept[..3], &[1, 1, 0]);
        assert_eq!(&kept[9_999..], &[0, 2, 2]);
        spool.cut_to(1).unwrap();
        assert_eq!(spool.len(), 48);
        spool.cut_to(5).unwrap();
        assert_eq!(spool.len(), 48);
        // Longer than the file: silence, and nothing written that a full disk could refuse.
        spool.finish(2);
        assert_eq!(spool.len(), 96);
        assert_eq!(
            spool.file.metadata().unwrap().len(),
            48 * FRAME_BYTES as u64
        );
        let kept = all(&mut spool);
        assert_eq!(kept.len(), 96);
        assert_eq!(&kept[48..], &[0; 48]);
        // Shorter than the file: the rest is not read.
        spool.finish(0);
        assert!(all(&mut spool).is_empty());
        let path = spool.path.clone();
        drop(spool);
        assert!(!path.exists());
    }
}
