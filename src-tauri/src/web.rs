//! Opens Andy's sticky page in the browser. Rust builds the address from the saved
//! connection, so the UI cannot send the browser anywhere else.

use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_opener::OpenerExt;

use crate::api::Api;

/// This app's installers. The repository is private, so the browser asks for a sign-in.
const RELEASES: &str = "https://github.com/tuangatech/sticky-note/releases";

fn page(server_url: &str, backup_id: Option<u64>) -> String {
    match backup_id {
        Some(id) => format!("{server_url}/sticky/backups/{id}"),
        None => format!("{server_url}/sticky"),
    }
}

/// The page with the note and its backups, or one backup.
pub fn open<R: Runtime>(app: &AppHandle<R>, backup_id: Option<u64>) -> Result<(), String> {
    let server_url = app.state::<Api>().server_url()?;
    app.opener()
        .open_url(page(&server_url, backup_id), None::<&str>)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn open_web(app: AppHandle, backup_id: Option<u64>) -> Result<(), String> {
    open(&app, backup_id)
}

#[tauri::command]
pub async fn open_releases(app: AppHandle) -> Result<(), String> {
    app.opener()
        .open_url(RELEASES, None::<&str>)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opens_the_sticky_page_or_one_backup() {
        let server = "https://andy.example";
        assert_eq!(page(server, None), "https://andy.example/sticky");
        assert_eq!(
            page(server, Some(12)),
            "https://andy.example/sticky/backups/12"
        );
    }
}
