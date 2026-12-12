//! The tray (menu bar) icon and its menu.

use tauri::App;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

use crate::windows;

const SHOW: &str = "show";
const NEW: &str = "new";
const ALL: &str = "all";
const QUIT: &str = "quit";

pub fn create(app: &App) -> tauri::Result<()> {
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, SHOW, "Show all", true, None::<&str>)?,
            &MenuItem::with_id(app, NEW, "New note", true, None::<&str>)?,
            &MenuItem::with_id(app, ALL, "All notes", true, None::<&str>)?,
            &MenuItem::with_id(app, QUIT, "Quit", true, None::<&str>)?,
        ],
    )?;

    let mut tray = TrayIconBuilder::new()
        .tooltip("DeskNotes")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            SHOW => windows::show_all(app),
            NEW => {
                if let Err(error) = windows::new_note(app) {
                    eprintln!("could not make a note: {error}");
                }
            }
            ALL => windows::open_notes_window(app, false),
            QUIT => windows::request_quit(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                windows::toggle_from_tray(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}
