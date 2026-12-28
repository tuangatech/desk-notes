//! The tray (menu bar) icon and its menu. On Windows the menu is drawn by the app
//! (`tray_menu.rs`); on a Mac it is the system's, with the same items.

use tauri::image::Image;
use tauri::menu::{IconMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{App, AppHandle};

use crate::{tray_menu, windows};

const SHOW: &str = "show";
const ALL: &str = "all";
const QUIT: &str = "quit";

/// Black on clear: macOS colours them for the theme.
const SHOW_ICON: &[u8] = include_bytes!("../icons/menu/show.png");
const ALL_ICON: &[u8] = include_bytes!("../icons/menu/desk.png");
const QUIT_ICON: &[u8] = include_bytes!("../icons/menu/quit.png");

/// **Show all**: every note, also those put away with **Hide**, and My desk, with My desk last
/// so that it has the focus.
fn show_everything(app: &AppHandle) {
    windows::show_all_with_hidden(app);
    windows::open_notes_window(app);
}

/// An item of the menu, by its id.
pub fn choose(app: &AppHandle, id: &str) {
    match id {
        SHOW => show_everything(app),
        ALL => windows::open_notes_window(app),
        QUIT => windows::request_quit(app),
        _ => {}
    }
}

fn item(app: &App, id: &str, text: &str, icon: &[u8]) -> tauri::Result<IconMenuItem<tauri::Wry>> {
    let item = IconMenuItem::with_id(app, id, text, true, None, None::<&str>)?;
    item.set_icon_templated(Some(Image::from_bytes(icon)?))?;
    Ok(item)
}

/// The system's menu, for a Mac.
fn system_menu(app: &App) -> tauri::Result<Menu<tauri::Wry>> {
    let name = format!("Desktop Toolkit {}", app.package_info().version);
    Menu::with_items(
        app,
        &[
            &MenuItem::new(app, name, false, None::<&str>)?,
            &PredefinedMenuItem::separator(app)?,
            &item(app, SHOW, "Show all", SHOW_ICON)?,
            &item(app, ALL, "My desk", ALL_ICON)?,
            &PredefinedMenuItem::separator(app)?,
            &item(app, QUIT, "Quit Desktop Toolkit", QUIT_ICON)?,
        ],
    )
}

pub fn create(app: &App) -> tauri::Result<()> {
    let mut tray = TrayIconBuilder::new()
        .tooltip(format!("Desktop Toolkit {}", app.package_info().version))
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button,
                button_state: MouseButtonState::Up,
                position,
                ..
            } = event
            {
                match button {
                    MouseButton::Left => windows::toggle_from_tray(tray.app_handle()),
                    MouseButton::Right if cfg!(windows) => {
                        tray_menu::open(tray.app_handle(), position);
                    }
                    _ => {}
                }
            }
        });
    if cfg!(windows) {
        tray_menu::create(app.handle())?;
    } else {
        tray = tray
            .menu(&system_menu(app)?)
            .on_menu_event(|app, event| choose(app, event.id().as_ref()));
    }
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_icons_are_pictures_of_36_pixels() {
        for bytes in [SHOW_ICON, ALL_ICON, QUIT_ICON] {
            let icon = Image::from_bytes(bytes).expect("a PNG");
            assert_eq!((icon.width(), icon.height()), (36, 36));
        }
    }
}
