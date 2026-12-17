//! Screen capture, the Rust side (technical design 17, functional spec 15). `start_capture`
//! checks the macOS permission and takes a still picture of the screen a window is on. The
//! picker window and the editor come later (C2 to C4), so the rest of this module is used only
//! by its tests until then.
//!
//! The picture is kept in memory in `Shots` and nowhere else: never on disk, never in a log,
//! never sent anywhere. Only the area the user chooses is kept.
// Until the picker and the editor use the rest (C2 to C4):
#![allow(dead_code)]

use std::collections::HashMap;
use std::io::Cursor;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::Serialize;
use tauri::{State, Window};
use xcap::Monitor;
use xcap::image::{DynamicImage, ImageFormat, RgbaImage, imageops};

/// The smallest area worth keeping, in pixels on each side: a smaller drag is a cancel.
pub const SMALLEST: u32 = 8;

/// macOS shows other apps' windows only with the Screen Recording permission, and without it
/// still "succeeds" with a picture of one colour (technical design 17.1). So the permission is
/// asked about first, always. Windows has no such step.
#[cfg(target_os = "macos")]
mod access {
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGPreflightScreenCaptureAccess() -> bool;
        fn CGRequestScreenCaptureAccess() -> bool;
    }

    pub fn allowed() -> bool {
        unsafe { CGPreflightScreenCaptureAccess() }
    }

    /// Shows macOS's question the first time; later it only returns false. An answer counts
    /// only for a new process: macOS offers to quit and reopen the app.
    pub fn ask() {
        unsafe { CGRequestScreenCaptureAccess() };
    }
}

#[cfg(not(target_os = "macos"))]
mod access {
    pub fn allowed() -> bool {
        true
    }

    pub fn ask() {}
}

/// One screen's picture, as taken.
pub struct Frozen {
    pub image: RgbaImage,
    /// Pixels in the picture for each point of the screen (2 on a Retina screen).
    pub scale: f64,
}

/// What `Shots` keeps for one capture.
pub enum Shot {
    /// The whole screen, while the area is being chosen.
    Frozen(Frozen),
    /// The chosen area as a PNG; the whole screen is dropped by then.
    Chosen(Vec<u8>),
}

/// The pictures of the captures in progress, by number. Held in memory only.
#[derive(Default)]
pub struct Shots {
    next: AtomicU64,
    map: Mutex<HashMap<u64, Shot>>,
}

impl Shots {
    fn map(&self) -> MutexGuard<'_, HashMap<u64, Shot>> {
        self.map.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keeps a picture and gives it a number (from 1).
    pub fn insert(&self, shot: Shot) -> u64 {
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        self.map().insert(id, shot);
        id
    }

    /// Replaces what is kept under `id`; false when there is nothing under it any more.
    pub fn replace(&self, id: u64, shot: Shot) -> bool {
        match self.map().get_mut(&id) {
            Some(slot) => {
                *slot = shot;
                true
            }
            None => false,
        }
    }

    /// Takes the picture out.
    pub fn take(&self, id: u64) -> Option<Shot> {
        self.map().remove(&id)
    }

    pub fn forget(&self, id: u64) {
        self.map().remove(&id);
    }

    pub fn len(&self) -> usize {
        self.map().len()
    }
}

/// An area of a picture, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pixels {
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
}

/// An area given as fractions of the picture (0 is its left or top edge, 1 the right or
/// bottom), turned into pixels. The picker sends fractions so that nothing depends on how the
/// page scales the picture. A drag in any direction is the same area; what sticks out is cut
/// off. None when it is smaller than `SMALLEST` on a side, or not a number.
pub fn pixel_area(x: f64, y: f64, w: f64, h: f64, picture: (u32, u32)) -> Option<Pixels> {
    if ![x, y, w, h].iter().all(|v| v.is_finite()) {
        return None;
    }
    let edge = |from: f64, size: f64, full: u32| {
        let (a, b) = (from.min(from + size), from.max(from + size));
        let full_f = f64::from(full);
        let near = (a * full_f).round().clamp(0.0, full_f) as u32;
        let far = (b * full_f).round().clamp(0.0, full_f) as u32;
        (near, far)
    };
    let (left, right) = edge(x, w, picture.0);
    let (top, bottom) = edge(y, h, picture.1);
    let (width, height) = (right - left, bottom - top);
    if width < SMALLEST || height < SMALLEST {
        return None;
    }
    Some(Pixels {
        left,
        top,
        width,
        height,
    })
}

/// The area as a PNG.
pub fn crop_png(image: &RgbaImage, area: Pixels) -> Result<Vec<u8>, String> {
    if area.left + area.width > image.width() || area.top + area.height > image.height() {
        return Err("the area is outside the picture".into());
    }
    let part = imageops::crop_imm(image, area.left, area.top, area.width, area.height).to_image();
    let mut png = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(part)
        .write_to(&mut png, ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    Ok(png.into_inner())
}

/// A point inside a window, where `xcap` looks for the screen: the window's middle. `xcap`
/// counts points on macOS and physical pixels on Windows, and a window's position and size are
/// physical, so on a Mac they are divided by the window's own scale.
pub fn middle(at: (i32, i32), size: (u32, u32), scale: f64, in_points: bool) -> (i32, i32) {
    let (x, y) = (
        f64::from(at.0) + f64::from(size.0) / 2.0,
        f64::from(at.1) + f64::from(size.1) / 2.0,
    );
    if in_points && scale > 0.0 {
        ((x / scale).round() as i32, (y / scale).round() as i32)
    } else {
        (x.round() as i32, y.round() as i32)
    }
}

/// Takes the picture of the screen that has `point`.
fn grab(point: (i32, i32)) -> Result<Frozen, String> {
    let monitor = Monitor::from_point(point.0, point.1).map_err(|error| error.to_string())?;
    let scale = f64::from(monitor.scale_factor().map_err(|error| error.to_string())?);
    let image = monitor.capture_image().map_err(|error| error.to_string())?;
    Ok(Frozen { image, scale })
}

/// What `start_capture` tells the page.
#[derive(Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "status", rename_all = "lowercase")]
pub enum Started {
    /// The screen is taken and kept under this number.
    Ready { id: u64 },
    /// The permission is missing (Mac). The page says what to do.
    Denied,
    /// The picture could not be taken, for another reason.
    Failed,
}

/// From **Capture** in All notes: takes the picture of the screen the calling window is on.
/// Asynchronous: the capture takes a second or two on a Retina screen, and runs off the thread
/// that draws the windows.
#[tauri::command]
pub async fn start_capture(window: Window, shots: State<'_, Shots>) -> Result<Started, String> {
    if !access::allowed() {
        access::ask();
        return Ok(Started::Denied);
    }
    let (Ok(at), Ok(size), Ok(scale)) = (
        window.outer_position(),
        window.outer_size(),
        window.scale_factor(),
    ) else {
        return Ok(Started::Failed);
    };
    let point = middle(
        (at.x, at.y),
        (size.width, size.height),
        scale,
        cfg!(target_os = "macos"),
    );
    let taken = tauri::async_runtime::spawn_blocking(move || grab(point)).await;
    Ok(match taken {
        Ok(Ok(frozen)) => Started::Ready {
            id: shots.insert(Shot::Frozen(frozen)),
        },
        _ => Started::Failed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use xcap::image::Rgba;

    #[test]
    fn a_drag_in_any_direction_is_the_same_area() {
        let down_right = pixel_area(0.25, 0.25, 0.5, 0.5, (1000, 800));
        let up_left = pixel_area(0.75, 0.75, -0.5, -0.5, (1000, 800));
        let expected = Pixels {
            left: 250,
            top: 200,
            width: 500,
            height: 400,
        };
        assert_eq!(down_right, Some(expected));
        assert_eq!(up_left, Some(expected));
    }

    #[test]
    fn fractions_become_whole_pixels_of_the_real_picture() {
        // A 400 x 300 point area on a Retina screen is 800 x 600 pixels of a 3024 x 1964 picture.
        let area = pixel_area(
            100.0 / 1512.0,
            100.0 / 982.0,
            400.0 / 1512.0,
            300.0 / 982.0,
            (3024, 1964),
        )
        .unwrap();
        assert_eq!(
            (area.left, area.top, area.width, area.height),
            (200, 200, 800, 600)
        );
    }

    #[test]
    fn what_sticks_out_of_the_picture_is_cut_off() {
        let area = pixel_area(0.9, -0.1, 0.5, 0.4, (1000, 800)).unwrap();
        assert_eq!(
            area,
            Pixels {
                left: 900,
                top: 0,
                width: 100,
                height: 240
            }
        );
    }

    #[test]
    fn an_area_under_eight_pixels_on_a_side_is_none() {
        assert_eq!(pixel_area(0.1, 0.1, 7.0 / 1000.0, 0.5, (1000, 800)), None);
        assert_eq!(pixel_area(0.1, 0.1, 0.5, 7.0 / 800.0, (1000, 800)), None);
        assert!(pixel_area(0.1, 0.1, 8.0 / 1000.0, 8.0 / 800.0, (1000, 800)).is_some());
        // Entirely outside, or nothing at all.
        assert_eq!(pixel_area(1.5, 0.1, 0.2, 0.2, (1000, 800)), None);
        assert_eq!(pixel_area(0.1, 0.1, 0.0, 0.0, (1000, 800)), None);
    }

    #[test]
    fn a_number_that_is_not_one_is_none() {
        assert_eq!(pixel_area(f64::NAN, 0.0, 0.5, 0.5, (1000, 800)), None);
        assert_eq!(pixel_area(0.0, 0.0, f64::INFINITY, 0.5, (1000, 800)), None);
    }

    #[test]
    fn a_crop_is_a_png_of_exactly_that_area() {
        let mut picture = RgbaImage::from_pixel(100, 80, Rgba([10, 20, 30, 255]));
        picture.put_pixel(40, 30, Rgba([255, 0, 0, 255]));
        let area = Pixels {
            left: 40,
            top: 30,
            width: 20,
            height: 10,
        };
        let png = crop_png(&picture, area).unwrap();
        assert_eq!(&png[..4], b"\x89PNG");
        let back = xcap::image::load_from_memory_with_format(&png, ImageFormat::Png)
            .unwrap()
            .to_rgba8();
        assert_eq!(back.dimensions(), (20, 10));
        assert_eq!(back.get_pixel(0, 0), &Rgba([255, 0, 0, 255]));
        assert_eq!(back.get_pixel(19, 9), &Rgba([10, 20, 30, 255]));
    }

    #[test]
    fn a_crop_outside_the_picture_is_refused() {
        let picture = RgbaImage::new(100, 80);
        let area = Pixels {
            left: 90,
            top: 0,
            width: 20,
            height: 10,
        };
        assert!(crop_png(&picture, area).is_err());
    }

    #[test]
    fn the_screen_is_looked_for_at_the_window_s_middle() {
        // Windows: physical pixels as they are. A 340 x 420 window at 1600, 600.
        assert_eq!(middle((1600, 600), (340, 420), 1.5, false), (1770, 810));
        // A Mac: the same window in points, on a Retina screen (scale 2), 680 x 840 pixels.
        assert_eq!(middle((3200, 1200), (680, 840), 2.0, true), (1770, 810));
        // A negative place, as on a screen to the left of the main one.
        assert_eq!(middle((-1900, -80), (340, 420), 1.0, true), (-1730, 130));
    }

    #[test]
    fn a_picture_is_kept_until_it_is_taken_or_forgotten() {
        let shots = Shots::default();
        let png = || Shot::Chosen(vec![1, 2, 3]);
        let first = shots.insert(png());
        let second = shots.insert(png());
        assert_ne!(first, second);
        assert_eq!(shots.len(), 2);
        assert!(shots.replace(first, Shot::Chosen(vec![9])));
        assert!(matches!(shots.take(first), Some(Shot::Chosen(bytes)) if bytes == [9]));
        assert!(shots.take(first).is_none(), "taken once");
        shots.forget(second);
        assert_eq!(shots.len(), 0);
        assert!(
            !shots.replace(second, png()),
            "nothing to replace once forgotten"
        );
    }
}
