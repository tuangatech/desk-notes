//! The editor window of a captured picture (technical design 17.3 and 17.4). The picture is
//! the area the user chose, kept in `Shots` under a number; the window `shot-<n>` asks
//! for it by its own label, so a page never names a picture. The marks are drawn by the page and
//! stay in the page until Copy or Save: then the page draws the picture with its marks and sends
//! it here, to the clipboard or to a file the user chose. Nothing is kept or logged.

use std::path::Path;

use serde::Serialize;
use tauri::image::Image;
use tauri::ipc::{InvokeBody, Request, Response};
use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Manager, PhysicalPosition, State, WebviewUrl,
    WebviewWindowBuilder, Window, WindowEvent,
};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::DialogExt;

use crate::capture::Shots;

/// The start of an editor window's label.
pub const PREFIX: &str = "shot-";

/// What the window shows besides the picture, in logical pixels: the border (1 on each side), and
/// the header (32) with the strip of tools (36) and the border above and below.
const CHROME: (f64, f64) = (2.0, 70.0);
/// The tools need this much room (measured: the strip is about 515 wide, with the two lists of
/// line choices).
const MIN_WIDTH: f64 = 540.0;
/// How long the page has to show itself before it is shown without it.
const SHOW_WITHIN: std::time::Duration = std::time::Duration::from_secs(4);
/// The largest share of the screen a window takes at first; a bigger picture is shown smaller.
const LARGEST_SHARE: f64 = 0.8;
/// Each new editor starts a little to the right of and below the last, so they do not hide it.
const CASCADE: f64 = 24.0;

/// The number in an editor window's label.
pub fn id_of(label: &str) -> Option<u64> {
    label.strip_prefix(PREFIX)?.parse().ok()
}

/// Where the picture was taken from, and how big it is.
pub struct Place {
    /// The screen's place and size in the unit of `xcap`: points on macOS, pixels on Windows.
    pub screen: (i32, i32, u32, u32),
    /// Pixels of the picture for each logical pixel of the screen.
    pub scale: f64,
    /// The picture's size in pixels.
    pub area: (u32, u32),
}

/// A window's size and its distance from the screen's top left corner, in logical pixels.
#[derive(Debug, PartialEq)]
pub struct Frame {
    pub size: (f64, f64),
    pub offset: (f64, f64),
}

/// The window for a picture: as big as the picture looks on its own screen, but at most 80 % of the
/// screen, and wide enough for the tools. In the middle of the screen, `nth` steps along the way.
pub fn frame(place: &Place, in_points: bool, nth: u64) -> Frame {
    let scale = place.scale.max(1.0);
    let (screen_w, screen_h) = if in_points {
        (f64::from(place.screen.2), f64::from(place.screen.3))
    } else {
        (
            f64::from(place.screen.2) / scale,
            f64::from(place.screen.3) / scale,
        )
    };
    let natural = (
        f64::from(place.area.0) / scale,
        f64::from(place.area.1) / scale,
    );
    let room = (
        screen_w * LARGEST_SHARE - CHROME.0,
        screen_h * LARGEST_SHARE - CHROME.1,
    );
    let shrink = (room.0 / natural.0)
        .min(room.1 / natural.1)
        .clamp(0.05, 1.0);
    let size = (
        (natural.0 * shrink + CHROME.0).ceil().max(MIN_WIDTH),
        (natural.1 * shrink + CHROME.1).ceil(),
    );
    let step = CASCADE * (nth % 5) as f64;
    let offset = (
        ((screen_w - size.0) / 2.0 + step)
            .min(screen_w - size.0)
            .max(0.0),
        ((screen_h - size.1) / 2.0 + step)
            .min(screen_h - size.1)
            .max(0.0),
    );
    Frame { size, offset }
}

/// Opens the editor for picture `id`. It stays hidden until its page has drawn the picture.
pub fn open(app: &AppHandle, id: u64, place: &Place) -> Result<(), String> {
    let in_points = cfg!(target_os = "macos");
    let frame = frame(place, in_points, id);
    let window = WebviewWindowBuilder::new(
        app,
        format!("{PREFIX}{id}"),
        WebviewUrl::App("shot.html".into()),
    )
    .title("Picture")
    .decorations(false)
    .maximizable(false)
    .visible(false)
    // As All notes is, so that it is not left under it.
    .always_on_top(true)
    .accept_first_mouse(true)
    .inner_size(frame.size.0, frame.size.1)
    .min_inner_size(MIN_WIDTH, 160.0)
    .build()
    .map_err(|error| error.to_string())?;
    // The size is set at creation, so the place is set after it: macOS keeps a window's bottom
    // edge when it is resized, and a place set first would be lost.
    let (left, top) = (f64::from(place.screen.0), f64::from(place.screen.1));
    let _ = if in_points {
        window.set_position(LogicalPosition::new(
            left + frame.offset.0,
            top + frame.offset.1,
        ))
    } else {
        window.set_position(PhysicalPosition::new(
            (left + frame.offset.0 * place.scale).round() as i32,
            (top + frame.offset.1 * place.scale).round() as i32,
        ))
    };
    let _ = window.set_size(LogicalSize::new(frame.size.0, frame.size.1));
    // A page that never shows itself must not be a window that is there and cannot be seen.
    let label = window.label().to_string();
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(SHOW_WITHIN).await;
        if let Some(window) = app.get_webview_window(&label)
            && !window.is_visible().unwrap_or(false)
        {
            eprintln!("capture: the editor page did not show itself");
            let _ = window.show();
        }
    });
    Ok(())
}

/// The editor page asks for its picture: the chosen area as `frame_bytes` writes it.
#[tauri::command]
pub async fn shot_image(window: Window, shots: State<'_, Shots>) -> Result<Response, String> {
    let id = id_of(window.label()).ok_or("this window has no picture")?;
    shots
        .bytes(id)
        .map(Response::new)
        .ok_or_else(|| "the picture is gone".into())
}

/// The most a page may send: a picture of 16384 x 16384 pixels is already a gigabyte.
const LARGEST_BODY: usize = 1 << 30;

/// The bytes of a call, which a page sends as they are (not as JSON).
fn raw_body<'a>(window: &Window, request: &'a Request<'_>) -> Result<&'a [u8], String> {
    id_of(window.label()).ok_or("this window has no picture")?;
    match request.body() {
        InvokeBody::Raw(bytes) if bytes.len() <= LARGEST_BODY => Ok(bytes),
        _ => Err("the picture did not come as bytes".into()),
    }
}

/// Reads a picture sent as `frame_bytes` writes it: width, height, then the pixels.
pub fn parse_frame(bytes: &[u8]) -> Result<(u32, u32, &[u8]), String> {
    let header: [u8; 8] = bytes
        .get(..8)
        .and_then(|head| head.try_into().ok())
        .ok_or("the picture is too short")?;
    let width = u32::from_le_bytes([header[0], header[1], header[2], header[3]]);
    let height = u32::from_le_bytes([header[4], header[5], header[6], header[7]]);
    let pixels = &bytes[8..];
    // Two sides of up to 2^32 and four bytes each do not fit 64 bits: a bad header must not panic.
    let wanted = u64::from(width)
        .checked_mul(u64::from(height))
        .and_then(|area| area.checked_mul(4));
    if width == 0 || height == 0 || wanted != Some(pixels.len() as u64) {
        return Err("the picture's size does not fit its pixels".into());
    }
    Ok((width, height, pixels))
}

/// The picture with its marks goes to the clipboard, as an image. The page sends it as
/// `frame_bytes` writes it: no PNG is made and read again.
#[tauri::command]
pub async fn shot_copy(app: AppHandle, window: Window, request: Request<'_>) -> Result<(), String> {
    let (width, height, pixels) = parse_frame(raw_body(&window, &request)?)?;
    app.clipboard()
        .write_image(&Image::new(pixels, width, height))
        .map_err(|error| error.to_string())
}

/// What came of Save…
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum Saved {
    /// Written; the file's name, never its folder.
    Saved { name: String },
    /// The user closed the dialog.
    Cancelled,
}

/// A name the page proposed, made safe to show a Save dialog: no folder parts, no odd characters,
/// not too long, and ending in `.png`.
pub fn safe_name(proposed: &str) -> String {
    let kept: String = proposed
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '.' | '-' | '_'))
        .take(80)
        .collect();
    let stem = kept
        .trim()
        .trim_end_matches(".png")
        .trim_matches('.')
        .trim();
    if stem.is_empty() {
        "Desktop Toolkit.png".to_string()
    } else {
        format!("{stem}.png")
    }
}

/// The start of every PNG file.
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// The picture with its marks, as a PNG the page made, goes to a file the user chooses in a Save
/// dialog that starts in Pictures. The name to start with is in the `x-file-name` header.
#[tauri::command]
pub async fn shot_save(
    app: AppHandle,
    window: Window,
    request: Request<'_>,
) -> Result<Saved, String> {
    let png = raw_body(&window, &request)?.to_vec();
    if !png.starts_with(PNG_SIGNATURE) {
        return Err("the picture is not a PNG".into());
    }
    let proposed = request
        .headers()
        .get("x-file-name")
        .and_then(|value| value.to_str().ok())
        .map(safe_name)
        .unwrap_or_else(|| safe_name(""));
    // A dialog waits for the user, so it is not left to a thread that other work needs; and
    // macOS gives its dialog to the main thread by itself.
    tauri::async_runtime::spawn_blocking(move || {
        let mut dialog = app
            .dialog()
            .file()
            .set_title("Save picture")
            .set_file_name(proposed)
            .add_filter("PNG picture", &["png"])
            .set_parent(&window);
        if let Some(folder) = crate::saved::start_folder(&app) {
            dialog = dialog.set_directory(folder);
        }
        let Some(chosen) = dialog.blocking_save_file() else {
            return Ok(Saved::Cancelled);
        };
        let path = chosen.into_path().map_err(|error| error.to_string())?;
        std::fs::write(&path, &png).map_err(|error| error.to_string())?;
        let name = file_name(&path);
        crate::saved::tell(&app, path);
        Ok(Saved::Saved { name })
    })
    .await
    .map_err(|error| error.to_string())?
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Called for every window event: a closed editor drops its picture.
pub fn handle_event(window: &Window, event: &WindowEvent) {
    if matches!(event, WindowEvent::Destroyed)
        && let Some(id) = id_of(window.label())
    {
        window.app_handle().state::<Shots>().forget(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(screen: (u32, u32), scale: f64, area: (u32, u32)) -> Place {
        Place {
            screen: (0, 0, screen.0, screen.1),
            scale,
            area,
        }
    }

    #[test]
    fn a_picture_comes_with_its_size_and_exactly_its_pixels() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&2u32.to_le_bytes());
        bytes.extend_from_slice(&1u32.to_le_bytes());
        bytes.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]);
        let (width, height, pixels) = parse_frame(&bytes).unwrap();
        assert_eq!((width, height, pixels), (2, 1, &bytes[8..]));
        // One byte short, one too many, no pixels, no header, and a size of nothing.
        assert!(parse_frame(&bytes[..bytes.len() - 1]).is_err());
        bytes.push(0);
        assert!(parse_frame(&bytes).is_err());
        assert!(parse_frame(&bytes[..8]).is_err());
        assert!(parse_frame(&bytes[..5]).is_err());
        assert!(parse_frame(&[0, 0, 0, 0, 0, 0, 0, 0]).is_err());
        // A size that overflows a 32-bit count still does not fit.
        let mut huge = vec![0xff; 8];
        huge.extend_from_slice(&[0; 16]);
        assert!(parse_frame(&huge).is_err());
    }

    #[test]
    fn a_proposed_name_is_made_safe_and_ends_in_png() {
        assert_eq!(
            safe_name("Desktop Toolkit 2026-12-17 14.30.png"),
            "Desktop Toolkit 2026-12-17 14.30.png"
        );
        assert_eq!(
            safe_name("Desktop Toolkit 2026-12-17 14.30"),
            "Desktop Toolkit 2026-12-17 14.30.png"
        );
        assert_eq!(safe_name("../../etc/passwd"), "etcpasswd.png");
        assert_eq!(safe_name("a\\b/c:d*e?.png"), "abcde.png");
        assert_eq!(safe_name(""), "Desktop Toolkit.png");
        assert_eq!(safe_name("...png"), "Desktop Toolkit.png");
        assert_eq!(safe_name(&"x".repeat(200)).len(), 80 + ".png".len());
    }

    #[test]
    fn the_label_carries_the_picture_s_number() {
        assert_eq!(id_of("shot-7"), Some(7));
        assert_eq!(id_of("shot-"), None);
        assert_eq!(id_of("shot-x"), None);
        assert_eq!(id_of("note-7"), None);
        assert_eq!(id_of("capture"), None);
    }

    #[test]
    fn a_retina_picture_is_shown_at_its_size_in_points() {
        // 1400 x 600 pixels of a 1512 x 982 point screen at scale 2: 700 x 300 points, plus the
        // border, the header and the strip of tools. The second editor steps 24 aside.
        let frame = frame(&place((1512, 982), 2.0, (1400, 600)), true, 1);
        assert_eq!(frame.size, (702.0, 370.0));
        assert_eq!(
            frame.offset,
            ((1512.0 - 702.0) / 2.0 + 24.0, (982.0 - 370.0) / 2.0 + 24.0)
        );
    }

    #[test]
    fn a_picture_wider_than_the_tools_gets_exactly_its_width() {
        let frame = frame(&place((1920, 1080), 1.0, (700, 300)), true, 0);
        assert_eq!(frame.size, (702.0, 370.0));
        assert_eq!(
            frame.offset,
            ((1920.0 - 702.0) / 2.0, (1080.0 - 370.0) / 2.0)
        );
    }

    #[test]
    fn a_narrow_picture_gets_room_for_the_tools() {
        let frame = frame(&place((1920, 1080), 1.0, (100, 100)), true, 0);
        assert_eq!(frame.size.0, MIN_WIDTH);
    }

    #[test]
    fn a_picture_bigger_than_the_screen_is_shown_smaller_and_in_its_shape() {
        // A whole 3024 x 1964 pixel Retina screen: 1512 x 982 points, more than 80 % of it.
        let frame = frame(&place((1512, 982), 2.0, (3024, 1964)), true, 0);
        assert!(frame.size.0 <= 1512.0 * 0.8 + 1.0, "{frame:?}");
        assert!(frame.size.1 <= 982.0 * 0.8 + 1.0, "{frame:?}");
        let (w, h) = (frame.size.0 - CHROME.0, frame.size.1 - CHROME.1);
        assert!((w / h - 3024.0 / 1964.0).abs() < 0.01, "{frame:?}");
    }

    #[test]
    fn on_windows_the_screen_is_counted_in_physical_pixels() {
        // 1920 x 1080 physical at 150 %: 1280 x 720 logical. A 900 x 300 pixel area is 600 x 200.
        let frame = frame(&place((1920, 1080), 1.5, (900, 300)), false, 0);
        assert_eq!(frame.size, (602.0, 270.0));
        assert_eq!(
            frame.offset,
            ((1280.0 - 602.0) / 2.0, (720.0 - 270.0) / 2.0)
        );
    }

    #[test]
    fn the_next_editors_step_aside_and_stay_on_the_screen() {
        let screen = (1000, 800);
        let first = frame(&place(screen, 1.0, (500, 300)), true, 0);
        let second = frame(&place(screen, 1.0, (500, 300)), true, 1);
        assert_eq!(second.offset.0 - first.offset.0, 24.0);
        assert_eq!(second.offset.1 - first.offset.1, 24.0);
        // The fifth is back where the first was.
        let fifth = frame(&place(screen, 1.0, (500, 300)), true, 5);
        assert_eq!(fifth, first);
        // A window as wide as the screen cannot step off it.
        let wide = frame(&place((600, 800), 1.0, (480, 300)), true, 4);
        assert!(wide.offset.0 + wide.size.0 <= 600.0);
    }
}
