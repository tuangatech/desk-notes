//! The app's local files. A window can read and write only its own note; Rust alone writes
//! the settings and the list.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, Manager, WebviewWindow};

use crate::notes;
use crate::{notes_list, windows};

/// The files that are not a note's.
const FIXED: [&str; 5] = [
    "settings.json",
    "notes.json",
    "focus.json",
    "favorites.json",
    "places.json",
];

/// A name that is a note's file (`buffer.json` for the main note) or one of the fixed ones.
fn allowed(name: &str) -> bool {
    FIXED.contains(&name)
        || name == "buffer.json"
        || name
            .strip_prefix("note-")
            .and_then(|rest| rest.strip_suffix(".json"))
            .is_some_and(|uid| notes::is_uid(uid) && uid != notes::MAIN)
}

fn path_of(folder: &Path, name: &str) -> io::Result<PathBuf> {
    if allowed(name) {
        Ok(folder.join(name))
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "not a state file",
        ))
    }
}

/// `None` when there is no file. A file that is not UTF-8 reads as empty text, which the UI
/// sets aside like any other file it cannot parse.
fn read(folder: &Path, name: &str) -> io::Result<Option<String>> {
    match fs::read(path_of(folder, name)?) {
        Ok(bytes) => Ok(Some(String::from_utf8(bytes).unwrap_or_default())),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// The old file stays whole until the new one is on disk, so a kill or a power cut leaves
/// one of the two.
fn write(folder: &Path, name: &str, text: &str) -> io::Result<()> {
    let path = path_of(folder, name)?;
    fs::create_dir_all(folder)?;
    let temporary = folder.join(format!("{name}.tmp"));
    let mut file = File::create(&temporary)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    drop(file);
    fs::rename(temporary, path)
}

/// Renames the file so it is kept and no longer read: `old-<name>-<time>.json`, which no
/// note's file name starts like. Nothing to do when there is none.
fn set_aside(folder: &Path, name: &str) -> io::Result<()> {
    let path = path_of(folder, name)?;
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis());
    let stem = name.trim_end_matches(".json");
    match fs::rename(path, folder.join(format!("old-{stem}-{millis}.json"))) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn folder(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_data_dir().map_err(|error| error.to_string())
}

/// For Rust's own use; `None` when there is nothing to read.
pub fn saved(app: &AppHandle, name: &str) -> Option<String> {
    read(&folder(app).ok()?, name).ok().flatten()
}

pub fn write_file(app: &AppHandle, name: &str, text: &str) -> Result<(), String> {
    write(&folder(app)?, name, text).map_err(|error| error.to_string())
}

pub fn set_aside_file(app: &AppHandle, name: &str) -> Result<(), String> {
    set_aside(&folder(app)?, name).map_err(|error| error.to_string())
}

/// The file of the note this window shows. A window never names its note, so it cannot read
/// or write another's.
fn file_of_window(window: &WebviewWindow) -> Result<String, String> {
    notes::uid_of(window.label())
        .and_then(notes::file_of)
        .ok_or_else(|| "this window has no note".to_string())
}

// Async, so that waiting for the disk never freezes the window.

#[tauri::command]
pub async fn read_note(window: WebviewWindow) -> Result<Option<String>, String> {
    let name = file_of_window(&window)?;
    read(&folder(window.app_handle())?, &name).map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn write_note(window: WebviewWindow, text: String) -> Result<(), String> {
    let name = file_of_window(&window)?;
    let app = window.app_handle();
    let folder = folder(app)?;
    let before = read(&folder, &name).ok().flatten();
    write(&folder, &name, &text).map_err(|error| error.to_string())?;
    // The card of a list in All notes follows its ticks.
    let list =
        notes::uid_of(window.label()).is_some_and(|uid| notes_list::kind_of(app, uid).is_list());
    if list || notes_list::card_changed(before.as_deref(), &text) {
        windows::list_changed(app);
    }
    Ok(())
}

#[tauri::command]
pub async fn set_aside_note(window: WebviewWindow) -> Result<(), String> {
    let name = file_of_window(&window)?;
    set_aside(&folder(window.app_handle())?, &name).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An empty folder of its own for each test, removed afterwards.
    struct Folder(PathBuf);

    impl Folder {
        fn new(test: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("desk-notes-{}-{test}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            Folder(path)
        }

        fn files(&self) -> Vec<String> {
            let mut names: Vec<String> = fs::read_dir(&self.0)
                .unwrap()
                .map(|entry| entry.unwrap().file_name().into_string().unwrap())
                .collect();
            names.sort();
            names
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_missing_file_reads_as_none() {
        let folder = Folder::new("missing");
        assert_eq!(read(&folder.0, "buffer.json").unwrap(), None);
    }

    #[test]
    fn a_write_replaces_the_file_and_leaves_no_temporary() {
        let folder = Folder::new("write");
        write(&folder.0, "buffer.json", "first, and longer").unwrap();
        write(&folder.0, "buffer.json", "Tiếng Việt 📝").unwrap();
        assert_eq!(
            read(&folder.0, "buffer.json").unwrap().as_deref(),
            Some("Tiếng Việt 📝")
        );
        assert_eq!(folder.files(), ["buffer.json"]);
    }

    #[test]
    fn a_file_that_is_not_text_reads_as_empty() {
        let folder = Folder::new("binary");
        fs::create_dir_all(&folder.0).unwrap();
        fs::write(folder.0.join("buffer.json"), [0xff, 0xfe, 0x00]).unwrap();
        assert_eq!(read(&folder.0, "buffer.json").unwrap().as_deref(), Some(""));
    }

    #[test]
    fn setting_aside_keeps_the_content_under_another_name() {
        let folder = Folder::new("aside");
        write(&folder.0, "buffer.json", "keep me").unwrap();
        set_aside(&folder.0, "buffer.json").unwrap();
        assert_eq!(read(&folder.0, "buffer.json").unwrap(), None);
        let names = folder.files();
        assert_eq!(names.len(), 1);
        assert!(names[0].starts_with("old-buffer-") && names[0].ends_with(".json"));
        assert_eq!(
            fs::read_to_string(folder.0.join(&names[0])).unwrap(),
            "keep me"
        );
        // Nothing left to set aside is not an error.
        set_aside(&folder.0, "buffer.json").unwrap();
    }

    #[test]
    fn a_note_file_is_allowed_by_its_uid() {
        let folder = Folder::new("notefile");
        write(&folder.0, "note-0f5e-1.json", "x").unwrap();
        assert_eq!(
            read(&folder.0, "note-0f5e-1.json").unwrap().as_deref(),
            Some("x")
        );
        set_aside(&folder.0, "note-0f5e-1.json").unwrap();
        assert!(folder.files()[0].starts_with("old-note-0f5e-1-"));
        for name in ["settings.json", "notes.json", "buffer.json"] {
            assert_eq!(read(&folder.0, name).unwrap(), None, "{name}");
        }
    }

    #[test]
    fn other_names_are_refused() {
        let folder = Folder::new("names");
        for name in [
            "../buffer.json",
            "notes.txt",
            ".window-state.json",
            "",
            "note-.json",
            "note-main.json",
            "note-A.json",
            "note-a/b.json",
            "old-buffer-1.json",
        ] {
            assert!(read(&folder.0, name).is_err(), "{name}");
            assert!(write(&folder.0, name, "x").is_err(), "{name}");
            assert!(set_aside(&folder.0, name).is_err(), "{name}");
        }
        assert!(!folder.0.exists());
    }
}
