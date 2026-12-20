//! The note's color behind the page, so that a window does not show blue around another
//! color while it starts or is resized.

use tauri::window::Color;

use crate::notes::Kind;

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

/// The same colors as the paper of a Focus, which is lighter and has dots.
const FOCUS_PAPERS: [(&str, u32); 7] = [
    ("yellow", 0xfffbe0),
    ("green", 0xeefaea),
    ("pink", 0xfff0f7),
    ("purple", 0xf7f1ff),
    ("blue", 0xe8f5ff),
    ("gray", 0xf7f7f7),
    ("charcoal", 0x4a4a4a),
];

/// Whether this version has the colour.
pub fn is_known(name: &str) -> bool {
    PAPERS.iter().any(|(known, _)| *known == name)
}

/// Blue for a name that is not in the list.
pub fn paper(name: &str, kind: Kind) -> Color {
    let papers = match kind {
        Kind::Note => &PAPERS,
        // A Reminder has the Focus papers, with lines in place of the dots.
        Kind::Focus | Kind::Reminder => &FOCUS_PAPERS,
    };
    let of = |wanted: &str| papers.iter().find(|(known, _)| *known == wanted);
    let rgb = of(name).or_else(|| of("blue")).map_or(0, |(_, rgb)| *rgb);
    let [_, red, green, blue] = rgb.to_be_bytes();
    Color(red, green, blue, 255)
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
    fn the_focus_colors_are_those_of_the_page() {
        let styles = include_str!("../../src/styles.css");
        for ((name, rgb), (note, _)) in FOCUS_PAPERS.into_iter().zip(PAPERS) {
            assert_eq!(name, note);
            let selector = match name {
                "blue" => ":root[data-kind=\"focus\"] {".to_owned(),
                _ => format!(":root[data-kind=\"focus\"][data-color=\"{name}\"]"),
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
    fn an_unknown_name_is_blue() {
        for kind in [Kind::Note, Kind::Focus] {
            assert_eq!(paper("plaid", kind), paper("blue", kind));
        }
        assert_eq!(paper("charcoal", Kind::Note), Color(0x4a, 0x4a, 0x4a, 255));
        assert_eq!(paper("blue", Kind::Focus), Color(0xe8, 0xf5, 0xff, 255));
    }
}
