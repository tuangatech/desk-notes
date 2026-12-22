//! Room on the disk for a recording (spec 19.4, technical design 21.13). A recording is kept in a
//! temporary file until Stop (packed: about 1 GB for a minute of a busy window at 30 FPS, up to about
//! 5 GB for video), so a full disk is a real case: the recording stops while there is still room to
//! make its GIF, and none starts with too little.

use std::io;
use std::path::Path;

/// A recording stops when less than this is free: the room for the GIF (up to some 40 MB for a
/// minute) and for the system and the other programs.
pub const KEEP_FREE: u64 = 300 * 1024 * 1024;

/// Record is refused with less than this free: 200 MB of recording before it stops.
pub const START_NEEDS: u64 = KEEP_FREE + 200 * 1024 * 1024;

// It needs more to start than it stops at, or a recording would stop at once.
const _: () = assert!(START_NEEDS > KEEP_FREE);

/// How many bytes are free to this user on the disk that holds `dir`; none when that cannot
/// be told (the recording then goes on: a write that fails is still caught).
pub fn free_bytes(dir: &Path) -> Option<u64> {
    free_bytes_of(dir)
}

#[cfg(unix)]
fn free_bytes_of(dir: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    let mut stat = std::mem::MaybeUninit::<libc::statvfs>::zeroed();
    // SAFETY: `path` is a valid C string and `stat` is a block of the size `statvfs` writes.
    if unsafe { libc::statvfs(path.as_ptr(), stat.as_mut_ptr()) } != 0 {
        return None;
    }
    // SAFETY: `statvfs` returned 0, so it filled the block.
    let stat = unsafe { stat.assume_init() };
    // The two fields are of different widths on different systems.
    #[allow(clippy::useless_conversion)]
    Some(u64::from(stat.f_bavail) * u64::from(stat.f_frsize))
}

#[cfg(windows)]
fn free_bytes_of(dir: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    use windows::core::PCWSTR;
    let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut free = 0u64;
    // SAFETY: `wide` is a zero-ended string that lives through the call, and `free` is a u64.
    unsafe { GetDiskFreeSpaceExW(PCWSTR(wide.as_ptr()), Some(&mut free), None, None) }.ok()?;
    Some(free)
}

/// Whether a recording has to stop: the disk has less than [`KEEP_FREE`] free.
pub fn is_low(free: Option<u64>) -> bool {
    free.is_some_and(|free| free < KEEP_FREE)
}

/// Whether a recording may start: not when the free space is known and below [`START_NEEDS`].
pub fn enough_to_start(free: Option<u64>) -> bool {
    free.is_none_or(|free| free >= START_NEEDS)
}

/// What the bar says for a failed write or read: a full disk in plain words.
pub fn io_text(error: &io::Error) -> String {
    if error.kind() == io::ErrorKind::StorageFull {
        "The disk is full.".to_string()
    } else {
        error.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_free_space_of_the_temporary_folder_is_known() {
        let free = free_bytes(&std::env::temp_dir());
        assert!(free.is_some_and(|free| free > 0), "{free:?}");
    }

    #[test]
    fn a_folder_that_is_not_there_gives_none() {
        let gone = std::env::temp_dir()
            .join("desktop-toolkit-no-such-folder")
            .join("x");
        assert_eq!(free_bytes(&gone), None);
    }

    #[test]
    fn a_recording_stops_below_the_reserve_and_not_when_the_space_is_unknown() {
        assert!(is_low(Some(KEEP_FREE - 1)));
        assert!(!is_low(Some(KEEP_FREE)));
        assert!(!is_low(None));
    }

    #[test]
    fn a_recording_starts_only_with_room_for_a_while_of_it() {
        assert!(!enough_to_start(Some(START_NEEDS - 1)));
        assert!(enough_to_start(Some(START_NEEDS)));
        assert!(enough_to_start(None));
    }

    #[test]
    fn a_full_disk_is_said_in_plain_words() {
        assert_eq!(
            io_text(&io::Error::from(io::ErrorKind::StorageFull)),
            "The disk is full."
        );
        assert_eq!(io_text(&io::Error::other("no good")), "no good");
    }
}
