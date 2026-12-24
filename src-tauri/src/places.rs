//! Where each window stands, in points, on a Mac.
//!
//! The window-state plugin saves a window's place and size in pixels and gives them back as
//! pixels counted with the scale of the screen the window starts on, which is the main one. With
//! screens of two scales (a Retina one and a 1x one) a window saved on one came back on the
//! other at half or twice its size, and somewhere else, so My desk could open 144 points wide.
//! Points are the same on every screen, so this file keeps them and puts the window back after
//! the plugin has done its part. Windows counts in pixels on every screen: nothing is done there.

// Used on macOS only; built everywhere so its tests run everywhere.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tauri::AppHandle;
#[cfg(target_os = "macos")]
use tauri::{LogicalPosition, LogicalSize, Manager, WebviewWindow};

use crate::{notes, windows};

const FILE: &str = "places.json";

/// The biggest side a window is given back; a place of a screen long gone can say anything.
const LARGEST: f64 = 8000.0;

/// A window's outer place and inner size, in points.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Place {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// The place of each window, by label.
pub type Places = BTreeMap<String, Place>;

impl Place {
    /// A place worth giving back: numbers, and a window neither smaller than the smallest a
    /// note can be nor bigger than any screen.
    fn is_sane(&self) -> bool {
        let sides = |low: f64, side: f64| side.is_finite() && (low..=LARGEST).contains(&side);
        self.x.is_finite()
            && self.y.is_finite()
            && sides(windows::SMALLEST.0, self.width)
            && sides(windows::SMALLEST.1, self.height)
    }
}

/// The windows whose place is kept: All notes and the notes, not the pickers and editors.
fn is_remembered(label: &str) -> bool {
    label == windows::NOTES || notes::uid_of(label).is_some()
}

/// The saved places; a file that cannot be read gives none, and a place that makes no sense is
/// left out.
fn parse(text: &str) -> Places {
    let mut places: Places = serde_json::from_str(text).unwrap_or_default();
    places.retain(|label, place| is_remembered(label) && place.is_sane());
    places
}

fn to_json(places: &Places) -> String {
    serde_json::to_string_pretty(places).unwrap_or_default()
}

fn saved(app: &AppHandle) -> Places {
    crate::state::saved(app, FILE).map_or_else(Places::new, |text| parse(&text))
}

/// Where a window stands now. `None` for a window that is not on show in the usual way.
#[cfg(target_os = "macos")]
fn place_of(window: &WebviewWindow) -> Option<Place> {
    if window.is_minimized().unwrap_or(false) {
        return None;
    }
    let scale = window.scale_factor().ok()?;
    let at = window.outer_position().ok()?.to_logical::<f64>(scale);
    let size = window.inner_size().ok()?.to_logical::<f64>(scale);
    let place = Place {
        x: at.x,
        y: at.y,
        width: size.width,
        height: size.height,
    };
    place.is_sane().then_some(place)
}

/// Keeps the place of every window that is up. The place of a window that is gone stays, for
/// the next time it is opened.
pub fn save(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    {
        let mut places = saved(app);
        for (label, window) in app.webview_windows() {
            if let Some(place) = is_remembered(&label).then(|| place_of(&window)).flatten() {
                places.insert(label, place);
            }
        }
        if let Err(error) = crate::state::write_file(app, FILE, &to_json(&places)) {
            eprintln!("could not save the window places: {error}");
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = app;
}

/// Puts a window made just now at its saved place and size. The size comes first: on a Mac a
/// resize keeps a window's bottom edge, so it would move the top.
pub fn restore(app: &AppHandle, window: &tauri::WebviewWindow) {
    #[cfg(target_os = "macos")]
    if let Some(place) = saved(app).get(window.label()) {
        let _ = window.set_size(LogicalSize::new(place.width, place.height));
        let _ = window.set_position(LogicalPosition::new(place.x, place.y));
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (app, window);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(x: f64, y: f64, width: f64, height: f64) -> Place {
        Place {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn a_saved_place_reads_back_the_same() {
        let mut places = Places::new();
        places.insert("notes".into(), place(1796.0, -144.5, 340.0, 360.0));
        places.insert("main".into(), place(20.0, 30.0, 320.0, 360.0));
        assert_eq!(parse(&to_json(&places)), places);
    }

    #[test]
    fn a_file_that_makes_no_sense_gives_no_places() {
        assert!(parse("").is_empty());
        assert!(parse("not json").is_empty());
        assert!(parse("[1, 2]").is_empty());
        assert!(parse(r#"{"notes": {"x": 1}}"#).is_empty());
    }

    #[test]
    fn a_place_too_small_or_too_big_or_of_a_window_not_kept_is_left_out() {
        let text = r#"{
            "notes": {"x": 5, "y": 5, "width": 144, "height": 127},
            "main": {"x": 5, "y": 5, "width": 99999, "height": 360},
            "note-ab12": {"x": 5, "y": 5, "width": 320, "height": 360},
            "capture": {"x": 5, "y": 5, "width": 320, "height": 360},
            "note-main": {"x": 5, "y": 5, "width": 320, "height": 360}
        }"#;
        let places = parse(text);
        assert_eq!(
            places.keys().map(String::as_str).collect::<Vec<_>>(),
            ["note-ab12"]
        );
    }

    #[test]
    fn only_all_notes_and_notes_are_remembered() {
        assert!(is_remembered("notes"));
        assert!(is_remembered("main"));
        assert!(is_remembered("note-ab12"));
        assert!(!is_remembered("capture"));
        assert!(!is_remembered("clip"));
        assert!(!is_remembered("note-main"));
        assert!(!is_remembered(""));
    }
}
