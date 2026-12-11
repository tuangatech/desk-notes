//! Snapping a note that is let go near another note or the edge of the screen (functional
//! spec 13.2). Where it lands is worked out by [`crate::snap`]; this file finds out when a drag
//! has ended and what is on screen.
//!
//! Windows only for now. macOS needs its own end-of-drag signal (technical design 15.1) and has
//! none yet, so a note there does not snap.

use tauri::WebviewWindow;

/// Starts watching the window: when it is let go after being moved, not resized, it snaps.
pub fn attach(window: &WebviewWindow) {
    #[cfg(windows)]
    platform::attach(window);
    #[cfg(not(windows))]
    let _ = window;
}

#[cfg(windows)]
mod platform {
    use std::cell::Cell;
    use std::mem::size_of;

    use ::windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use ::windows::Win32::Graphics::Dwm::{DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
    use ::windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
    use ::windows::Win32::UI::WindowsAndMessaging::{
        GetWindowRect, WM_ENTERSIZEMOVE, WM_EXITSIZEMOVE, WM_NCDESTROY,
    };
    use tauri::{AppHandle, Manager, PhysicalPosition, WebviewWindow};

    use crate::snap::{self, Rect};

    /// How close, at 100 % scaling, a note has to be let go to snap. Spec 13.2.
    const THRESHOLD: f64 = 12.0;
    const SUBCLASS_ID: usize = 0x4e4f_5445;

    /// What the window procedure knows about its window.
    struct Hook {
        app: AppHandle,
        label: String,
        /// Where the window was when the drag began.
        before: Cell<Option<RECT>>,
    }

    pub fn attach(window: &WebviewWindow) {
        let Ok(hwnd) = window.hwnd() else {
            return;
        };
        let hook = Box::new(Hook {
            app: window.app_handle().clone(),
            label: window.label().to_owned(),
            before: Cell::new(None),
        });
        let data = Box::into_raw(hook) as usize;
        // SAFETY: the pointer stays valid until the window is destroyed, where it is freed.
        let installed = unsafe { SetWindowSubclass(hwnd, Some(procedure), SUBCLASS_ID, data) };
        if !installed.as_bool() {
            // SAFETY: not installed, so nothing else holds the pointer.
            drop(unsafe { Box::from_raw(data as *mut Hook) });
        }
    }

    fn outer_rect(hwnd: HWND) -> Option<RECT> {
        let mut rect = RECT::default();
        // SAFETY: `rect` is a valid out pointer for the call.
        unsafe { GetWindowRect(hwnd, &mut rect) }.ok()?;
        Some(rect)
    }

    /// The part of the window that can be seen. The outer rectangle of a frameless window still
    /// has an invisible border on Windows, which would leave a gap between snapped notes.
    fn visible_rect(hwnd: HWND) -> Option<RECT> {
        let mut rect = RECT::default();
        // SAFETY: `rect` is a valid out pointer of the size given.
        let read = unsafe {
            DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                (&raw mut rect).cast(),
                size_of::<RECT>() as u32,
            )
        };
        if read.is_ok() {
            Some(rect)
        } else {
            outer_rect(hwnd)
        }
    }

    fn rect_of(rect: RECT) -> Rect {
        Rect::new(rect.left, rect.top, rect.right, rect.bottom)
    }

    unsafe extern "system" fn procedure(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
        _id: usize,
        data: usize,
    ) -> LRESULT {
        // SAFETY: `data` is the pointer `attach` made, alive until WM_NCDESTROY below.
        let hook = unsafe { &*(data as *const Hook) };
        match message {
            WM_ENTERSIZEMOVE => hook.before.set(outer_rect(hwnd)),
            WM_EXITSIZEMOVE => {
                if let (Some(before), Some(after)) = (hook.before.take(), outer_rect(hwnd)) {
                    let same_size = before.right - before.left == after.right - after.left
                        && before.bottom - before.top == after.bottom - after.top;
                    let moved = before.left != after.left || before.top != after.top;
                    // A resize, or a drag that went nowhere, snaps nothing.
                    if same_size && moved {
                        let app = hook.app.clone();
                        let label = hook.label.clone();
                        // Not here: the window procedure must return before the window moves.
                        tauri::async_runtime::spawn(async move { settle(&app, &label) });
                    }
                }
            }
            WM_NCDESTROY => {
                // SAFETY: the window is going, so the procedure is called no more.
                unsafe {
                    let _ = RemoveWindowSubclass(hwnd, Some(procedure), SUBCLASS_ID);
                    drop(Box::from_raw(data as *mut Hook));
                }
            }
            _ => {}
        }
        // SAFETY: passes the message on, as a subclass procedure has to.
        unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
    }

    /// Moves the note that was let go, if a neighbour or a screen edge is close enough.
    fn settle(app: &AppHandle, label: &str) {
        let Some(window) = app.get_webview_window(label) else {
            return;
        };
        let Ok(hwnd) = window.hwnd() else {
            return;
        };
        let (Some(outer), Some(own)) = (outer_rect(hwnd), visible_rect(hwnd)) else {
            return;
        };
        let Ok(Some(monitor)) = window.current_monitor() else {
            return;
        };
        let work = monitor.work_area();
        let area = Rect::new(
            work.position.x,
            work.position.y,
            work.position.x + work.size.width as i32,
            work.position.y + work.size.height as i32,
        );
        // Notes that are shown count; hidden, put away and minimised ones do not.
        let others: Vec<Rect> = crate::windows::note_windows(app)
            .into_iter()
            .filter(|(_, other)| other.label() != label)
            .filter(|(_, other)| {
                other.is_visible().unwrap_or(false) && !other.is_minimized().unwrap_or(false)
            })
            .filter_map(|(_, other)| other.hwnd().ok())
            .filter_map(visible_rect)
            .map(rect_of)
            .collect();
        let threshold = (THRESHOLD * window.scale_factor().unwrap_or(1.0)).round() as i32;
        let (dx, dy) = snap::snap(rect_of(own), &others, area, threshold);
        if (dx, dy) != (0, 0) {
            let _ = window.set_position(PhysicalPosition::new(outer.left + dx, outer.top + dy));
        }
    }
}
