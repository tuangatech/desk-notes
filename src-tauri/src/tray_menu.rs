//! Windows only: the tray menu, drawn by the app (functional spec 21, technical design 24). The
//! system's menu cannot be given this look. On a Mac it already has it, and `tray.rs` keeps it.

use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder, Window, WindowEvent,
};

pub const LABEL: &str = "tray-menu";

/// The window's size in points. `tray-menu.css` adds up to the same height.
const SIZE: (f64, f64) = (250.0, 188.0);

/// The window is made hidden at the start, so that the menu opens at once.
pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("tray-menu.html".into()))
        .title("Desktop Toolkit")
        .inner_size(SIZE.0, SIZE.1)
        .decorations(false)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible_on_all_workspaces(true)
        .visible(false)
        .build()?;
    crate::clip::round_corners(&window);
    Ok(())
}

/// Shows the menu at `pointer`, where the tray icon was clicked.
pub fn open(app: &AppHandle, pointer: PhysicalPosition<f64>) {
    let Some(window) = app.get_webview_window(LABEL) else {
        return;
    };
    let Ok(Some(screen)) = app.monitor_from_point(pointer.x, pointer.y) else {
        eprintln!("tray menu: the screen of the pointer is not known");
        return;
    };
    let work = screen.work_area();
    let scale = screen.scale_factor();
    let size = (
        (SIZE.0 * scale).round() as i32,
        (SIZE.1 * scale).round() as i32,
    );
    let (x, y) = place(
        (pointer.x as i32, pointer.y as i32),
        size,
        (
            work.position.x,
            work.position.y,
            work.size.width as i32,
            work.size.height as i32,
        ),
    );
    // Moving to a screen of another scale resizes the window, so it goes there first. Windows
    // also keeps an unseen frame around it (11 by 2 pixels at 150 %): the place is that of
    // what is seen.
    let _ = window.set_position(PhysicalPosition::new(x, y));
    let _ = window.set_size(LogicalSize::new(SIZE.0, SIZE.1));
    let (frame_x, frame_y) = match (window.outer_position(), window.inner_position()) {
        (Ok(outer), Ok(inner)) => (inner.x - outer.x, inner.y - outer.y),
        _ => (0, 0),
    };
    let _ = window.set_position(PhysicalPosition::new(x - frame_x, y - frame_y));
    // The page forgets the last highlight.
    let _ = app.emit_to(LABEL, "tray-menu-opened", ());
    let _ = window.show();
    let _ = window.set_focus();
}

/// The window's top left: its left edge at the pointer and its bottom at the pointer, turned to
/// the other side where that would leave the work area (`left, top, width, height`), and always
/// inside it, so that it stands clear of the taskbar.
fn place(pointer: (i32, i32), size: (i32, i32), area: (i32, i32, i32, i32)) -> (i32, i32) {
    let (left, top, width, height) = area;
    let (right, bottom) = (left + width, top + height);
    let x = if pointer.0 + size.0 > right {
        pointer.0 - size.0
    } else {
        pointer.0
    };
    let y = if pointer.1 - size.1 < top {
        pointer.1
    } else {
        pointer.1 - size.1
    };
    (
        x.min(right - size.0).max(left),
        y.min(bottom - size.1).max(top),
    )
}

/// The events of the menu's window: a click elsewhere hides it, and a close keeps it.
pub fn handle_event(window: &Window, event: &WindowEvent) {
    match event {
        WindowEvent::Focused(false) => {
            let _ = window.hide();
        }
        WindowEvent::CloseRequested { api, .. } => {
            api.prevent_close();
            let _ = window.hide();
        }
        _ => {}
    }
}

/// A choice in the menu. The work comes before the hide, while the app has the foreground, so
/// that the windows it shows can take it. Asynchronous: it may make windows.
#[tauri::command]
pub async fn tray_menu_pick(window: WebviewWindow, item: String) {
    crate::tray::choose(window.app_handle(), &item);
    let _ = window.hide();
}

/// **Esc**.
#[tauri::command]
pub fn tray_menu_close(window: WebviewWindow) {
    let _ = window.hide();
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: (i32, i32) = (250, 188);
    /// 1920 by 1080 with a taskbar of 48 at the bottom.
    const AREA: (i32, i32, i32, i32) = (0, 0, 1920, 1032);

    #[test]
    fn opens_above_the_pointer_and_clear_of_the_taskbar() {
        // The pointer is on the taskbar: the menu ends where the work area does.
        assert_eq!(place((1000, 1056), SIZE, AREA), (1000, 844));
    }

    #[test]
    fn turns_to_the_left_near_the_right_edge() {
        assert_eq!(place((1800, 1056), SIZE, AREA), (1550, 844));
    }

    #[test]
    fn opens_below_the_pointer_under_a_taskbar_at_the_top() {
        assert_eq!(place((1800, 24), SIZE, (0, 48, 1920, 1032)), (1550, 48));
    }

    #[test]
    fn stays_on_a_screen_left_of_the_main_one() {
        assert_eq!(
            place((-1900, 500), SIZE, (-1920, 0, 1920, 1080)),
            (-1900, 312)
        );
        // A taskbar at the left edge: the pointer is outside the work area.
        assert_eq!(place((20, 900), SIZE, (48, 0, 1872, 1080)), (48, 712));
    }
}
