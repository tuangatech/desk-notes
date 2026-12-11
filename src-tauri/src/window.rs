//! Showing and hiding the note window, keeping its place, and quitting.

use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager, Runtime, Window, WindowEvent};
use tauri_plugin_window_state::{AppHandleExt, StateFlags};

use crate::tray;

pub const LABEL: &str = "main";

/// How long the UI may take to write the note before the app exits without its answer.
const QUIT_WAIT: Duration = Duration::from_secs(3);

/// What is remembered about the window.
pub const REMEMBERED: StateFlags = StateFlags::POSITION.union(StateFlags::SIZE);

/// What a click on the tray icon should do.
#[derive(Debug, PartialEq)]
enum TrayClick {
    Show,
    Hide,
}

/// An unpinned window may be under other windows, so a click only ever brings it forward.
fn tray_click_action(visible: bool, minimized: bool, pinned: bool) -> TrayClick {
    if visible && !minimized && pinned {
        TrayClick::Hide
    } else {
        TrayClick::Show
    }
}

pub fn show<R: Runtime>(app: &AppHandle<R>) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    // Each step is tried even if an earlier one fails.
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
}

pub fn hide<R: Runtime>(app: &AppHandle<R>) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    save_place(app);
    let _ = window.hide();
}

pub fn is_pinned<R: Runtime>(app: &AppHandle<R>) -> bool {
    app.get_webview_window(LABEL)
        .and_then(|window| window.is_always_on_top().ok())
        .unwrap_or(true)
}

pub fn toggle_from_tray<R: Runtime>(app: &AppHandle<R>) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    let action = tray_click_action(
        window.is_visible().unwrap_or(false),
        window.is_minimized().unwrap_or(false),
        is_pinned(app),
    );
    match action {
        TrayClick::Show => show(app),
        TrayClick::Hide => hide(app),
    }
}

/// Always on top has one owner: the header pin, the tray item and the Settings switch all
/// come here, and the tray and the UI then show what was done.
pub fn pin<R: Runtime>(app: &AppHandle<R>, pinned: bool) -> Result<(), String> {
    let window = app.get_webview_window(LABEL).ok_or("no window")?;
    window
        .set_always_on_top(pinned)
        .map_err(|error| error.to_string())?;
    tray::show_pinned(app, pinned);
    app.emit_to(LABEL, "pinned", pinned)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn set_pinned(app: AppHandle, pinned: bool) -> Result<(), String> {
    pin(&app, pinned)
}

/// Shows the window on the Settings page.
pub fn open_settings<R: Runtime>(app: &AppHandle<R>) {
    show(app);
    if let Err(error) = app.emit_to(LABEL, "open-settings", ()) {
        eprintln!("could not open the settings: {error}");
    }
}

/// Asks the UI to finish writing the note; it then calls `quit_app`.
pub fn request_quit<R: Runtime>(app: &AppHandle<R>) {
    if app.emit_to(LABEL, "flush-and-quit", ()).is_err() {
        app.exit(0);
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(QUIT_WAIT);
        app.exit(0);
    });
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    app.exit(0);
}

/// The plugin writes its file only on a clean exit, so a crash or a Windows shutdown would
/// lose the place. Writing it here as well keeps it.
fn save_place<R: Runtime>(app: &AppHandle<R>) {
    if let Err(error) = app.save_window_state(REMEMBERED) {
        eprintln!("could not save the window position: {error}");
    }
}

pub fn handle_event<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    if window.label() != LABEL {
        return;
    }
    match event {
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            hide(window.app_handle());
        }
        WindowEvent::Focused(false) => save_place(window.app_handle()),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn click_hides_a_pinned_window_that_is_on_screen() {
        assert_eq!(tray_click_action(true, false, true), TrayClick::Hide);
    }

    #[test]
    fn click_shows_a_hidden_or_minimized_window() {
        assert_eq!(tray_click_action(false, false, true), TrayClick::Show);
        assert_eq!(tray_click_action(true, true, true), TrayClick::Show);
        assert_eq!(tray_click_action(false, false, false), TrayClick::Show);
    }

    #[test]
    fn click_never_hides_an_unpinned_window() {
        assert_eq!(tray_click_action(true, false, false), TrayClick::Show);
    }
}
