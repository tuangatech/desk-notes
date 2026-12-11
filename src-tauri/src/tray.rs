//! The tray (menu bar) icon and its menu.

use tauri::menu::{CheckMenuItem, Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{App, AppHandle, Manager, Runtime};

use crate::{web, window};

const SHOW: &str = "show";
const PIN: &str = "pin";
const BACKUPS: &str = "backups";
const SETTINGS: &str = "settings";
const QUIT: &str = "quit";

/// The menu items that change while the app runs.
struct Items<R: Runtime> {
    pin: CheckMenuItem<R>,
    backups: MenuItem<R>,
}

pub fn show_pinned<R: Runtime>(app: &AppHandle<R>, pinned: bool) {
    if let Some(items) = app.try_state::<Items<R>>() {
        let _ = items.pin.set_checked(pinned);
    }
}

/// Backups are on the server, so they can be opened only with a connection.
pub fn set_connected<R: Runtime>(app: &AppHandle<R>, connected: bool) {
    if let Some(items) = app.try_state::<Items<R>>() {
        let _ = items.backups.set_enabled(connected);
    }
}

pub fn create<R: Runtime>(app: &App<R>) -> tauri::Result<()> {
    let items = Items {
        pin: CheckMenuItem::with_id(app, PIN, "Pin on top", true, true, None::<&str>)?,
        backups: MenuItem::with_id(app, BACKUPS, "Open backups", false, None::<&str>)?,
    };
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, SHOW, "Show", true, None::<&str>)?,
            &items.pin,
            &items.backups,
            &MenuItem::with_id(app, SETTINGS, "Settings", true, None::<&str>)?,
            &MenuItem::with_id(app, QUIT, "Quit", true, None::<&str>)?,
        ],
    )?;
    app.manage(items);

    let mut tray = TrayIconBuilder::new()
        .tooltip("Tuan's Note")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            SHOW => window::show(app),
            PIN => {
                if let Err(error) = window::pin(app, !window::is_pinned(app)) {
                    eprintln!("could not change always on top: {error}");
                }
            }
            BACKUPS => {
                if let Err(error) = web::open(app, None) {
                    eprintln!("could not open the backups: {error}");
                }
            }
            SETTINGS => window::open_settings(app),
            QUIT => window::request_quit(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                window::toggle_from_tray(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}
