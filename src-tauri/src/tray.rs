//! The tray (menu bar) icon and its menu.

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{App, AppHandle};

use crate::notes::Kind;
use crate::windows;

const SHOW: &str = "show";
const NEW: &str = "new";
const FOCUS: &str = "focus";
const REMINDERS: &str = "reminders";
const ALL: &str = "all";
const QUIT: &str = "quit";

fn make(app: &AppHandle) {
    if let Err(error) = windows::new_note(app) {
        windows::say_on_desk(app, &error);
    }
}

fn open(app: &AppHandle, kind: Kind) {
    if let Err(error) = windows::open_list(app, kind) {
        windows::say_on_desk(app, &error);
    }
}

pub fn create(app: &App) -> tauri::Result<()> {
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, SHOW, "Show all", true, None::<&str>)?,
            &MenuItem::with_id(app, NEW, "New note", true, None::<&str>)?,
            &MenuItem::with_id(app, FOCUS, "Focus", true, None::<&str>)?,
            &MenuItem::with_id(app, REMINDERS, "Reminders", true, None::<&str>)?,
            &MenuItem::with_id(app, ALL, "My desk", true, None::<&str>)?,
            &MenuItem::with_id(app, QUIT, "Quit", true, None::<&str>)?,
        ],
    )?;

    let mut tray = TrayIconBuilder::new()
        .tooltip("Desktop Toolkit")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            SHOW => windows::show_all(app),
            NEW => make(app),
            FOCUS => open(app, Kind::Focus),
            REMINDERS => open(app, Kind::Reminder),
            ALL => windows::open_notes_window(app),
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
