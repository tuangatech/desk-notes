//! Snapping a note that is let go near another note or the edge of the screen (functional
//! spec 13.2). Where it lands is worked out by [`crate::snap`]; this file finds out when a drag
//! has ended and what is on screen.
//!
//! Windows hears the end of a drag from the window procedure. macOS only reports that the window
//! moved, so there the end is the mouse button coming up (technical design 15.1, [`crate::drag`]).
//! Other systems do not snap.

use tauri::WebviewWindow;

/// Starts watching the window: when it is let go after being moved, not resized, it snaps.
pub fn attach(window: &WebviewWindow) {
    #[cfg(windows)]
    {
        // Only the thread that owns a window can subclass it. A note made by a command is built
        // from another one, where the subclass is refused and the note would never snap.
        let target = window.clone();
        let _ = window.run_on_main_thread(move || platform::attach(&target));
    }
    #[cfg(target_os = "macos")]
    platform::attach(window);
    #[cfg(not(any(windows, target_os = "macos")))]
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
            eprintln!("snapping is off for the window {}", window.label());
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

#[cfg(target_os = "macos")]
mod platform {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use tauri::{AppHandle, LogicalPosition, Manager, WebviewWindow, WindowEvent};

    use crate::drag::{Drag, Look};
    use crate::snap::{self, Rect};

    /// How close, in points, a note has to be let go to snap. Spec 13.2.
    const THRESHOLD: f64 = 12.0;
    /// How often the mouse button is looked at during a drag.
    const LOOK_EVERY: Duration = Duration::from_millis(40);
    /// A short wait after the button comes up, for the last move to arrive.
    const SETTLE_AFTER: Duration = Duration::from_millis(60);

    // The state of the mouse buttons is not in Tauri, and reading it takes no permission.
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        // `state` 0 is the combined session state; `button` 0 is the left button.
        fn CGEventSourceButtonState(state: i32, button: u32) -> bool;
    }

    fn left_button_down() -> bool {
        // SAFETY: a plain query with two integers; it touches no memory of ours.
        unsafe { CGEventSourceButtonState(0, 0) }
    }

    pub fn attach(window: &WebviewWindow) {
        let drag = Arc::new(Mutex::new(Drag::default()));
        let app = window.app_handle().clone();
        let label = window.label().to_owned();
        window.on_window_event(move |event| match event {
            WindowEvent::Moved(_) => {
                let starts = drag
                    .lock()
                    .map(|mut drag| drag.moved(left_button_down()))
                    .unwrap_or(false);
                if starts {
                    tauri::async_runtime::spawn(watch(app.clone(), label.clone(), drag.clone()));
                }
            }
            WindowEvent::Resized(_) => {
                if let Ok(mut drag) = drag.lock() {
                    drag.resized();
                }
            }
            _ => {}
        });
    }

    /// Looks at the mouse button until the drag is over, then snaps the note if that is called for.
    async fn watch(app: AppHandle, label: String, drag: Arc<Mutex<Drag>>) {
        loop {
            tokio::time::sleep(LOOK_EVERY).await;
            // The lock is let go before any wait.
            let look = match drag.lock() {
                Ok(mut state) => state.look(left_button_down()),
                Err(_) => return,
            };
            match look {
                Look::Again => {}
                Look::Stop => return,
                Look::Snap => {
                    tokio::time::sleep(SETTLE_AFTER).await;
                    settle(&app, &label);
                    return;
                }
            }
        }
    }

    /// A window as a rectangle in points (the unit of macOS, whatever the screen), and where its
    /// corner is exactly. Each window is converted with its own scale, so screens of different
    /// density agree.
    fn points(window: &WebviewWindow) -> Option<(Rect, LogicalPosition<f64>)> {
        let scale = window.scale_factor().ok()?;
        let at = window.outer_position().ok()?.to_logical::<f64>(scale);
        let size = window.outer_size().ok()?.to_logical::<f64>(scale);
        let rect = Rect::new(
            at.x.round() as i32,
            at.y.round() as i32,
            (at.x + size.width).round() as i32,
            (at.y + size.height).round() as i32,
        );
        Some((rect, at))
    }

    /// Moves the note that was let go, if a neighbour or a screen edge is close enough.
    fn settle(app: &AppHandle, label: &str) {
        let Some(window) = app.get_webview_window(label) else {
            return;
        };
        let Some((own, at)) = points(&window) else {
            return;
        };
        let Ok(Some(monitor)) = window.current_monitor() else {
            return;
        };
        // The part of the screen the menu bar and the Dock leave free.
        let (work, scale) = (monitor.work_area(), monitor.scale_factor());
        let to_points = |pixels: i32| (f64::from(pixels) / scale).round() as i32;
        let area = Rect::new(
            to_points(work.position.x),
            to_points(work.position.y),
            to_points(work.position.x + work.size.width as i32),
            to_points(work.position.y + work.size.height as i32),
        );
        // Notes that are shown count; hidden, put away and minimised ones do not.
        let others: Vec<Rect> = crate::windows::note_windows(app)
            .into_iter()
            .filter(|(_, other)| other.label() != label)
            .filter(|(_, other)| {
                other.is_visible().unwrap_or(false) && !other.is_minimized().unwrap_or(false)
            })
            .filter_map(|(_, other)| points(&other))
            .map(|(rect, _)| rect)
            .collect();
        let (dx, dy) = snap::snap(own, &others, area, THRESHOLD.round() as i32);
        if (dx, dy) != (0, 0) {
            let _ = window.set_position(LogicalPosition::new(
                at.x + f64::from(dx),
                at.y + f64::from(dy),
            ));
        }
    }
}
