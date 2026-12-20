//! Up to 0.6.0 the app was DeskNotes. On a Mac its start-at-login entry has that name and points
//! at the old app, so it is made again under the new one. On Windows the installer does this
//! (windows/installer-hooks.nsh).

use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt;

/// The app's own identifier: a test copy under another leaves the entry alone.
const IDENTIFIER: &str = "com.andy.desknotes";

pub fn keep_start_at_login(app: &AppHandle) {
    if !cfg!(target_os = "macos") || tauri::is_dev() || app.config().identifier != IDENTIFIER {
        return;
    }
    let Ok(home) = app.path().home_dir() else {
        return;
    };
    let old = home.join("Library/LaunchAgents/DeskNotes.plist");
    if old.exists() && app.autolaunch().enable().is_ok() {
        let _ = std::fs::remove_file(old);
    }
}
