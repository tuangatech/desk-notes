//! The file saved last, by a capture or by a recording, so that My desk can offer to open it or
//! to show its folder without ever being told where it is or sending a path (functional spec
//! 15.2 and 19.5a).

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_opener::OpenerExt;

use crate::windows::{NOTES, open_notes_window};

/// What the page shows when the file was moved or deleted after it was saved.
pub const GONE: &str = "The file is not there any more";

/// What My desk is told, with the file's name, once a picture or a recording is saved.
const EVENT: &str = "file-saved";

/// What is opened with the system's program: only what this app writes. A file the user named
/// otherwise in the Save dialog (a script, an app) is shown in its folder and never run.
const OPENED: [&str; 3] = ["png", "gif", "mp4"];

/// Where the Save dialog of a capture and of a recording starts: the Desktop (owner, 2026-12-25),
/// else Pictures when this computer has no Desktop folder. The system's own known folder is used,
/// so a Desktop that OneDrive keeps elsewhere is still the one the owner sees.
pub fn start_folder(app: &AppHandle) -> Option<PathBuf> {
    let paths = app.path();
    paths.desktop_dir().or_else(|_| paths.picture_dir()).ok()
}

/// The file saved last.
#[derive(Default)]
pub struct Files {
    last: Mutex<Option<PathBuf>>,
}

impl Files {
    fn keep(&self, path: PathBuf) {
        *self.last.lock().unwrap_or_else(PoisonError::into_inner) = Some(path);
    }

    /// The file, when there is one and it is still there.
    fn of(&self) -> Result<PathBuf, String> {
        let path = self
            .last
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .ok_or_else(|| GONE.to_owned())?;
        path.is_file()
            .then_some(path)
            .ok_or_else(|| GONE.to_owned())
    }
}

/// Whether the system's program may be asked to open this file.
fn may_open(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            OPENED
                .iter()
                .any(|kind| kind.eq_ignore_ascii_case(extension))
        })
}

/// A file was saved: it is kept, My desk comes back (also from hidden) and is told its name.
pub fn tell(app: &AppHandle, path: PathBuf) {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    app.state::<Files>().keep(path);
    open_notes_window(app);
    let _ = app.emit_to(NOTES, EVENT, name);
}

/// Opens the file saved last in the program the system has for its type.
#[tauri::command]
pub async fn saved_open(app: AppHandle) -> Result<(), String> {
    let path = app.state::<Files>().of()?;
    if !may_open(&path) {
        return Err("Only a picture or a video is opened from here.".to_owned());
    }
    app.opener()
        .open_path(path.to_string_lossy().into_owned(), None::<&str>)
        .map_err(|_| "The file could not be opened.".to_owned())
}

/// Shows the file saved last in its folder (Finder, Explorer), chosen.
#[tauri::command]
pub async fn saved_show(app: AppHandle) -> Result<(), String> {
    let path = app.state::<Files>().of()?;
    app.opener()
        .reveal_item_in_dir(path)
        .map_err(|_| "The folder could not be opened.".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_file(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "desktop-toolkit-saved-{}-{name}",
            uuid::Uuid::new_v4()
        ));
        std::fs::write(&path, b"x").unwrap();
        path
    }

    #[test]
    fn the_file_saved_last_is_the_one_given_back() {
        let files = Files::default();
        assert_eq!(files.of(), Err(GONE.to_owned()));
        let (one, two) = (a_file("one.png"), a_file("two.gif"));
        files.keep(one.clone());
        assert_eq!(files.of(), Ok(one.clone()));
        files.keep(two.clone());
        assert_eq!(files.of(), Ok(two.clone()));
        for path in [one, two] {
            let _ = std::fs::remove_file(path);
        }
    }

    #[test]
    fn a_file_that_is_gone_is_said_to_be_gone() {
        let files = Files::default();
        let path = a_file("gone.mp4");
        files.keep(path.clone());
        std::fs::remove_file(&path).unwrap();
        assert_eq!(files.of(), Err(GONE.to_owned()));
    }

    #[test]
    fn only_what_the_app_writes_is_opened() {
        assert!(may_open(Path::new("/a/Screen-Capture.png")));
        assert!(may_open(Path::new("/a/Screen-Record.GIF")));
        assert!(may_open(Path::new("/a/Screen-Record.mp4")));
        assert!(!may_open(Path::new("/a/run.command")));
        assert!(!may_open(Path::new("/a/Thing.app")));
        assert!(!may_open(Path::new("/a/setup.exe")));
        assert!(!may_open(Path::new("/a/no-extension")));
    }
}
