//! Favorites of the clipboard history (functional spec 16.7, technical design 18.6): texts the
//! owner starred. Unlike the history they are saved, in plain text, in `favorites.json`; they are
//! never logged or sent anywhere, and the page gets previews only.
use serde::{Deserialize, Serialize};

use crate::clip::{LONGEST, Row, preview};

/// How many favorites there can be.
pub const MOST: usize = 12;

/// One favorite. The id lasts for this run only: the file holds the texts.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Fav {
    id: u64,
    text: String,
}

/// The starred texts, newest star first. The order stays as it is: copying a text again does not
/// move it, so the number keys always mean the same text.
pub struct Favorites {
    items: Vec<Fav>,
    next: u64,
}

#[derive(Serialize, Deserialize)]
struct File {
    schema: u32,
    items: Vec<String>,
}

impl Default for Favorites {
    fn default() -> Self {
        Favorites {
            items: Vec::new(),
            next: 1,
        }
    }
}

/// Whether a text can be a favorite: not blank, not longer than what the history keeps.
fn fits(text: &str) -> bool {
    !text.trim().is_empty() && text.len() <= LONGEST
}

impl Favorites {
    /// Reads the file's text. `None` when it is not a favorites file; the caller sets it aside.
    /// Texts that do not fit, repeats and those past the last place are left out.
    pub fn parse(json: &str) -> Option<Favorites> {
        let file: File = serde_json::from_str(json).ok()?;
        if file.schema != 1 {
            return None;
        }
        // Stored newest first: the first MOST good ones are kept.
        let mut kept: Vec<&String> = Vec::new();
        for text in &file.items {
            if fits(text) && !kept.contains(&text) && kept.len() < MOST {
                kept.push(text);
            }
        }
        let mut favorites = Favorites::default();
        for text in kept.into_iter().rev() {
            // The oldest goes in first, so that the newest ends on top.
            let _ = favorites.add(text);
        }
        Some(favorites)
    }

    pub fn to_json(&self) -> String {
        let file = File {
            schema: 1,
            items: self.items.iter().map(|fav| fav.text.clone()).collect(),
        };
        serde_json::to_string_pretty(&file).unwrap_or_default()
    }

    /// Makes a text a favorite, the newest. `Ok(false)` when it already is one.
    pub fn add(&mut self, text: &str) -> Result<bool, String> {
        if !fits(text) {
            return Err("That text cannot be a favorite.".into());
        }
        if self.contains(text) {
            return Ok(false);
        }
        if self.items.len() >= MOST {
            return Err(format!("{MOST} favorites already: remove one first."));
        }
        let id = self.next;
        self.next += 1;
        self.items.insert(
            0,
            Fav {
                id,
                text: text.to_owned(),
            },
        );
        Ok(true)
    }

    /// Removes the favorite with this id. False when there is none.
    pub fn remove(&mut self, id: u64) -> bool {
        let before = self.items.len();
        self.items.retain(|fav| fav.id != id);
        self.items.len() != before
    }

    /// Removes a favorite by its text (a star clicked on a history row).
    pub fn remove_text(&mut self, text: &str) -> bool {
        let before = self.items.len();
        self.items.retain(|fav| fav.text != text);
        self.items.len() != before
    }

    pub fn contains(&self, text: &str) -> bool {
        self.items.iter().any(|fav| fav.text == text)
    }

    pub fn text(&self, id: u64) -> Option<&str> {
        self.items
            .iter()
            .find(|fav| fav.id == id)
            .map(|fav| fav.text.as_str())
    }

    pub fn rows(&self) -> Vec<Row> {
        self.items
            .iter()
            .map(|fav| Row {
                id: fav.id,
                preview: preview(&fav.text),
                star: true,
            })
            .collect()
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(favorites: &Favorites) -> Vec<&str> {
        favorites
            .items
            .iter()
            .map(|fav| fav.text.as_str())
            .collect()
    }

    #[test]
    fn the_newest_star_comes_first() {
        let mut favorites = Favorites::default();
        assert_eq!(favorites.add("one"), Ok(true));
        assert_eq!(favorites.add("two"), Ok(true));
        assert_eq!(texts(&favorites), ["two", "one"]);
    }

    #[test]
    fn a_text_that_is_a_favorite_already_changes_nothing() {
        let mut favorites = Favorites::default();
        favorites.add("one").unwrap();
        favorites.add("two").unwrap();
        assert_eq!(favorites.add("one"), Ok(false));
        assert_eq!(texts(&favorites), ["two", "one"]);
    }

    #[test]
    fn a_thirteenth_is_refused_with_a_reason() {
        let mut favorites = Favorites::default();
        for number in 0..MOST {
            favorites.add(&number.to_string()).unwrap();
        }
        let error = favorites.add("one more").unwrap_err();
        assert!(error.contains("12"));
        assert_eq!(favorites.len(), MOST);
        // A text that is one already is not a new place.
        assert_eq!(favorites.add("3"), Ok(false));
    }

    #[test]
    fn blank_and_very_long_texts_are_refused() {
        let mut favorites = Favorites::default();
        assert!(favorites.add("").is_err());
        assert!(favorites.add(" \n\t").is_err());
        assert!(favorites.add(&"x".repeat(LONGEST + 1)).is_err());
        assert_eq!(favorites.add(&"x".repeat(LONGEST)), Ok(true));
    }

    #[test]
    fn a_favorite_is_removed_by_id_or_by_text() {
        let mut favorites = Favorites::default();
        favorites.add("one").unwrap();
        favorites.add("two").unwrap();
        let id = favorites.items[0].id;
        assert!(favorites.remove(id));
        assert!(!favorites.remove(id));
        assert!(favorites.remove_text("one"));
        assert!(!favorites.remove_text("one"));
        assert_eq!(favorites.len(), 0);
    }

    #[test]
    fn an_id_is_not_given_to_another_text() {
        let mut favorites = Favorites::default();
        favorites.add("one").unwrap();
        let gone = favorites.items[0].id;
        favorites.remove(gone);
        favorites.add("two").unwrap();
        assert_eq!(favorites.text(gone), None);
    }

    #[test]
    fn rows_are_previews_marked_with_a_star() {
        let mut favorites = Favorites::default();
        favorites.add(&"word ".repeat(200)).unwrap();
        let rows = favorites.rows();
        assert_eq!(rows.len(), 1);
        assert!(rows[0].star);
        assert!(rows[0].preview.ends_with('…'));
    }

    #[test]
    fn the_file_round_trips_in_the_same_order() {
        let mut favorites = Favorites::default();
        for text in ["one", "two", "tiếng việt 📝\nline two"] {
            favorites.add(text).unwrap();
        }
        let again = Favorites::parse(&favorites.to_json()).unwrap();
        assert_eq!(texts(&again), texts(&favorites));
    }

    #[test]
    fn a_file_with_bad_texts_keeps_the_good_ones() {
        let json = r#"{"schema":1,"items":["b","  ","a","b"]}"#;
        let favorites = Favorites::parse(json).unwrap();
        assert_eq!(texts(&favorites), ["b", "a"]);
    }

    #[test]
    fn a_file_longer_than_the_most_is_cut_at_the_oldest() {
        let items: Vec<String> = (0..20).map(|number| format!("\"{number}\"")).collect();
        let json = format!(r#"{{"schema":1,"items":[{}]}}"#, items.join(","));
        let favorites = Favorites::parse(&json).unwrap();
        assert_eq!(favorites.len(), MOST);
        assert_eq!(texts(&favorites)[0], "0");
        assert_eq!(texts(&favorites)[11], "11");
    }

    #[test]
    fn something_that_is_not_a_favorites_file_is_refused() {
        assert!(Favorites::parse("").is_none());
        assert!(Favorites::parse("not json").is_none());
        assert!(Favorites::parse(r#"{"schema":2,"items":[]}"#).is_none());
        assert!(Favorites::parse(r#"{"items":[]}"#).is_none());
    }

    #[test]
    fn clearing_forgets_all() {
        let mut favorites = Favorites::default();
        favorites.add("one").unwrap();
        favorites.clear();
        assert_eq!(favorites.len(), 0);
        assert!(
            Favorites::parse(&favorites.to_json())
                .unwrap()
                .items
                .is_empty()
        );
    }
}
