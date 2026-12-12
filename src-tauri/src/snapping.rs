//! Snapping a note that is let go near another note or the edge of the screen, after a move or a
//! resize (functional spec 13.2). Where it lands and how big it gets is worked out by
//! [`crate::snap`]; this file finds out when a drag has ended and what is on screen.
//!
//! Windows hears the end of a drag from the window procedure. macOS only reports that the window
//! moved, so there the end is the mouse button coming up (technical design 15.1, [`crate::drag`]).
//! Other systems do not snap.

use tauri::WebviewWindow;

/// Starts watching the window: when it is let go after being moved or resized, it snaps.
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
    use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};

    use crate::snap::{self, Limits, Neighbour, Rect};
    use crate::windows::SMALLEST;

    /// How close, at 100 % scaling, a note has to be let go to snap. Spec 13.2.
    const THRESHOLD: f64 = 12.0;
    /// How far away, at 100 % scaling, a note can be and still give its size to a resized one.
    const NEARBY: f64 = 48.0;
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
                    // How far each edge was dragged.
                    let by = Rect::new(
                        after.left - before.left,
                        after.top - before.top,
                        after.right - before.right,
                        after.bottom - before.bottom,
                    );
                    // A drag that went nowhere snaps nothing.
                    if by != Rect::new(0, 0, 0, 0) {
                        let app = hook.app.clone();
                        let label = hook.label.clone();
                        // Not here: the window procedure must return before the window changes.
                        tauri::async_runtime::spawn(async move {
                            if same_size {
                                settle_move(&app, &label);
                            } else {
                                settle_size(&app, &label, by);
                            }
                        });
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

    /// The note that was let go, and what is around it.
    struct Scene {
        window: WebviewWindow,
        outer: RECT,
        own: Rect,
        area: Rect,
        others: Vec<Neighbour>,
        scale: f64,
    }

    fn scene(app: &AppHandle, label: &str) -> Option<Scene> {
        let window = app.get_webview_window(label)?;
        let hwnd = window.hwnd().ok()?;
        let outer = outer_rect(hwnd)?;
        let own = rect_of(visible_rect(hwnd)?);
        let monitor = window.current_monitor().ok()??;
        let work = monitor.work_area();
        let area = Rect::new(
            work.position.x,
            work.position.y,
            work.position.x + work.size.width as i32,
            work.position.y + work.size.height as i32,
        );
        let scale = window.scale_factor().unwrap_or(1.0);
        // Notes that are shown count; hidden, put away and minimised ones do not.
        let others = crate::windows::note_windows(app)
            .into_iter()
            .filter(|(_, other)| other.label() != label)
            .filter(|(_, other)| {
                other.is_visible().unwrap_or(false) && !other.is_minimized().unwrap_or(false)
            })
            .filter_map(|(_, other)| {
                let rect = rect_of(visible_rect(other.hwnd().ok()?)?);
                // The same size to the eye, on a screen with another scaling.
                let by = scale / other.scale_factor().unwrap_or(scale);
                Some(Neighbour {
                    rect,
                    width: (f64::from(rect.right - rect.left) * by).round() as i32,
                    height: (f64::from(rect.bottom - rect.top) * by).round() as i32,
                })
            })
            .collect();
        Some(Scene {
            window,
            outer,
            own,
            area,
            others,
            scale,
        })
    }

    /// Pixels on this window's screen for a distance at 100 % scaling.
    fn pixels(distance: f64, scale: f64) -> i32 {
        (distance * scale).round() as i32
    }

    /// Moves the note that was let go, if a neighbour or a screen edge is close enough.
    fn settle_move(app: &AppHandle, label: &str) {
        let Some(scene) = scene(app, label) else {
            return;
        };
        let others: Vec<Rect> = scene.others.iter().map(|other| other.rect).collect();
        let threshold = pixels(THRESHOLD, scene.scale);
        let (dx, dy) = snap::snap(scene.own, &others, scene.area, threshold);
        if (dx, dy) != (0, 0) {
            let _ = scene.window.set_position(PhysicalPosition::new(
                scene.outer.left + dx,
                scene.outer.top + dy,
            ));
        }
    }

    /// Adjusts the dragged edges of the note that was resized `by` that much at each edge.
    fn settle_size(app: &AppHandle, label: &str, by: Rect) {
        let Some(scene) = scene(app, label) else {
            return;
        };
        let Ok(inner) = scene.window.inner_size() else {
            return;
        };
        let own = scene.own;
        let before = Rect::new(
            own.left - by.left,
            own.top - by.top,
            own.right - by.right,
            own.bottom - by.bottom,
        );
        // What can be seen may be a few pixels more than the size Tauri sets.
        let border_width = own.right - own.left - inner.width as i32;
        let border_height = own.bottom - own.top - inner.height as i32;
        let limits = Limits {
            threshold: pixels(THRESHOLD, scene.scale),
            near: pixels(NEARBY, scene.scale),
            min_width: pixels(SMALLEST.0, scene.scale) + border_width,
            min_height: pixels(SMALLEST.1, scene.scale) + border_height,
        };
        let to = snap::snap_size(before, own, &scene.others, scene.area, limits);
        if to == own {
            return;
        }
        let width = to.right - to.left - border_width;
        let height = to.bottom - to.top - border_height;
        let _ = scene.window.set_size(PhysicalSize::new(width, height));
        if (to.left, to.top) != (own.left, own.top) {
            let _ = scene.window.set_position(PhysicalPosition::new(
                scene.outer.left + to.left - own.left,
                scene.outer.top + to.top - own.top,
            ));
        }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, WebviewWindow, WindowEvent};

    use crate::drag::{Drag, Look};
    use crate::snap::{self, Limits, Neighbour, Rect};
    use crate::windows::SMALLEST;

    /// How close, in points, a note has to be let go to snap. Spec 13.2.
    const THRESHOLD: f64 = 12.0;
    /// How far away, in points, a note can be and still give its size to a resized one.
    const NEARBY: f64 = 48.0;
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

    /// A window's place and size as its events last gave them, in pixels. A frameless window
    /// has no border on macOS, so the inner size is the whole window.
    #[derive(Clone, Copy, Default)]
    struct Frame {
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    }

    #[derive(Default)]
    struct Watched {
        drag: Drag,
        now: Frame,
        /// As it was when the drag began.
        start: Frame,
    }

    pub fn attach(window: &WebviewWindow) {
        let mut now = Frame::default();
        if let (Ok(at), Ok(size)) = (window.outer_position(), window.inner_size()) {
            now = Frame {
                x: at.x,
                y: at.y,
                width: size.width as i32,
                height: size.height as i32,
            };
        }
        let watched = Arc::new(Mutex::new(Watched {
            now,
            ..Watched::default()
        }));
        let app = window.app_handle().clone();
        let label = window.label().to_owned();
        window.on_window_event(move |event| {
            let (at, size) = match event {
                WindowEvent::Moved(at) => (Some(*at), None),
                WindowEvent::Resized(size) => (None, Some(*size)),
                _ => return,
            };
            let starts = {
                let Ok(mut state) = watched.lock() else {
                    return;
                };
                let before = state.now;
                if let Some(at) = at {
                    (state.now.x, state.now.y) = (at.x, at.y);
                }
                if let Some(size) = size {
                    (state.now.width, state.now.height) = (size.width as i32, size.height as i32);
                }
                let down = left_button_down();
                let starts = if size.is_some() {
                    state.drag.resized(down)
                } else {
                    state.drag.moved(down)
                };
                if starts {
                    state.start = before;
                }
                starts
            };
            if starts {
                tauri::async_runtime::spawn(watch(app.clone(), label.clone(), watched.clone()));
            }
        });
    }

    /// Looks at the mouse button until the drag is over, then snaps the note if that is called for.
    async fn watch(app: AppHandle, label: String, watched: Arc<Mutex<Watched>>) {
        loop {
            tokio::time::sleep(LOOK_EVERY).await;
            // The lock is let go before any wait.
            let look = match watched.lock() {
                Ok(mut state) => state.drag.look(left_button_down()),
                Err(_) => return,
            };
            if look == Look::Again {
                continue;
            }
            if look == Look::Stop {
                return;
            }
            tokio::time::sleep(SETTLE_AFTER).await;
            let Ok((start, now)) = watched.lock().map(|state| (state.start, state.now)) else {
                return;
            };
            if look == Look::Move {
                settle_move(&app, &label);
            } else {
                // How far each edge was dragged, in pixels.
                let by = Rect::new(
                    now.x - start.x,
                    now.y - start.y,
                    now.x + now.width - start.x - start.width,
                    now.y + now.height - start.y - start.height,
                );
                settle_size(&app, &label, by);
            }
            return;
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

    /// The note that was let go, and what is around it, in points.
    struct Scene {
        window: WebviewWindow,
        at: LogicalPosition<f64>,
        own: Rect,
        area: Rect,
        others: Vec<Rect>,
    }

    fn scene(app: &AppHandle, label: &str) -> Option<Scene> {
        let window = app.get_webview_window(label)?;
        let (own, at) = points(&window)?;
        let monitor = window.current_monitor().ok()??;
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
        let others = crate::windows::note_windows(app)
            .into_iter()
            .filter(|(_, other)| other.label() != label)
            .filter(|(_, other)| {
                other.is_visible().unwrap_or(false) && !other.is_minimized().unwrap_or(false)
            })
            .filter_map(|(_, other)| points(&other))
            .map(|(rect, _)| rect)
            .collect();
        Some(Scene {
            window,
            at,
            own,
            area,
            others,
        })
    }

    /// Moves the note that was let go, if a neighbour or a screen edge is close enough.
    fn settle_move(app: &AppHandle, label: &str) {
        let Some(scene) = scene(app, label) else {
            return;
        };
        let threshold = THRESHOLD.round() as i32;
        let (dx, dy) = snap::snap(scene.own, &scene.others, scene.area, threshold);
        if (dx, dy) != (0, 0) {
            let _ = scene.window.set_position(LogicalPosition::new(
                scene.at.x + f64::from(dx),
                scene.at.y + f64::from(dy),
            ));
        }
    }

    /// Adjusts the dragged edges of the note that was resized `by` that many pixels at each edge.
    fn settle_size(app: &AppHandle, label: &str, by: Rect) {
        let Some(scene) = scene(app, label) else {
            return;
        };
        let Ok(scale) = scene.window.scale_factor() else {
            return;
        };
        let own = scene.own;
        let points = |pixels: i32| (f64::from(pixels) / scale).round() as i32;
        let before = Rect::new(
            own.left - points(by.left),
            own.top - points(by.top),
            own.right - points(by.right),
            own.bottom - points(by.bottom),
        );
        // In points a size looks the same on every screen.
        let others: Vec<Neighbour> = scene
            .others
            .iter()
            .map(|&rect| Neighbour {
                rect,
                width: rect.right - rect.left,
                height: rect.bottom - rect.top,
            })
            .collect();
        let limits = Limits {
            threshold: THRESHOLD.round() as i32,
            near: NEARBY.round() as i32,
            min_width: SMALLEST.0.round() as i32,
            min_height: SMALLEST.1.round() as i32,
        };
        let to = snap::snap_size(before, own, &others, scene.area, limits);
        if to == own {
            return;
        }
        let _ = scene.window.set_size(LogicalSize::new(
            f64::from(to.right - to.left),
            f64::from(to.bottom - to.top),
        ));
        if (to.left, to.top) != (own.left, own.top) {
            let _ = scene.window.set_position(LogicalPosition::new(
                scene.at.x + f64::from(to.left - own.left),
                scene.at.y + f64::from(to.top - own.top),
            ));
        }
    }
}
