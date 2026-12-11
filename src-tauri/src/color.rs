//! The note's color behind the page, so that the window does not show blue around another
//! color while it starts or is resized.

use tauri::window::Color;
use tauri::{AppHandle, Manager};

use crate::{state, window};

/// The note area of each color in src/styles.css. Blue is also in tauri.conf.json.
///
/// The names are what Andy stores, so each is 1 to 20 lowercase letters (Andy spec 13.7): a
/// new color is `darkblue`, not `dark-blue`. The list is in src/preferences.ts too.
const PAPERS: [(&str, u32); 7] = [
    ("yellow", 0xfff7c6),
    ("green", 0xe2f6dc),
    ("pink", 0xffe6f2),
    ("purple", 0xf1e7ff),
    ("blue", 0xd8efff),
    ("gray", 0xf1f1f1),
    ("charcoal", 0x4a4a4a),
];

const DEFAULT: u32 = 0xd8efff;

/// Blue for a name that is not in the list.
fn paper(name: &str) -> Color {
    let rgb = PAPERS
        .iter()
        .find(|(known, _)| *known == name)
        .map_or(DEFAULT, |(_, rgb)| *rgb);
    let [_, red, green, blue] = rgb.to_be_bytes();
    Color(red, green, blue, 255)
}

/// The color named in settings.json.
fn named_in(settings: &str) -> Option<String> {
    let settings: serde_json::Value = serde_json::from_str(settings).ok()?;
    settings.get("color")?.as_str().map(str::to_owned)
}

fn paint(app: &AppHandle, name: &str) -> Result<(), String> {
    let window = app.get_webview_window(window::LABEL).ok_or("no window")?;
    window
        .set_background_color(Some(paper(name)))
        .map_err(|error| error.to_string())
}

/// Before the window is first shown. Without a saved color it stays blue.
pub fn paint_saved(app: &AppHandle) {
    let saved = state::saved(app, "settings.json");
    let Some(name) = saved.as_deref().and_then(named_in) else {
        return;
    };
    if let Err(error) = paint(app, &name) {
        eprintln!("could not set the window color: {error}");
    }
}

#[tauri::command]
pub fn paint_window(app: AppHandle, color: String) -> Result<(), String> {
    paint(&app, &color)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_colors_are_those_of_the_page() {
        let styles = include_str!("../../src/styles.css");
        for (name, rgb) in PAPERS {
            let selector = match name {
                "blue" => ":root {".to_owned(),
                _ => format!(":root[data-color=\"{name}\"]"),
            };
            let block = styles.split_once(&selector).expect(name).1;
            let value = block.split_once("--paper: #").expect(name).1;
            assert_eq!(value[..6], format!("{rgb:06x}"), "{name}");
        }
    }

    #[test]
    fn the_names_are_what_andy_accepts() {
        for (name, _) in PAPERS {
            assert!((1..=20).contains(&name.len()), "{name}");
            assert!(name.bytes().all(|byte| byte.is_ascii_lowercase()), "{name}");
        }
    }

    #[test]
    fn reads_the_saved_color() {
        assert_eq!(
            named_in(r#"{"schema":1,"color":"pink"}"#).as_deref(),
            Some("pink")
        );
        for settings in [r#"{"schema":1}"#, r#"{"color":7}"#, "not json"] {
            assert_eq!(named_in(settings), None, "{settings}");
        }
    }

    #[test]
    fn an_unknown_name_is_blue() {
        assert_eq!(paper("plaid"), paper("blue"));
        assert_eq!(paper("charcoal"), Color(0x4a, 0x4a, 0x4a, 255));
    }
}
