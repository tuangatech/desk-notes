//! What is true of every note without a window or a file: its name, its window label, its
//! file, and what Andy's list says about its colour (technical design 15.1, 15.2, 15.5).

use uuid::Uuid;

/// The note that exists from the start. Andy keeps it forever.
pub const MAIN: &str = "main";

/// The one Focus and the one Reminders have ids of their own, the same on every computer
/// (functional spec 18.3). Andy's page uses them too.
pub const FOCUS: &str = "focus";
pub const REMINDERS: &str = "reminders";

/// True for the two that the app always has: they are not deleted from it.
pub fn is_fixed(uid: &str) -> bool {
    uid == FOCUS || uid == REMINDERS
}

/// True when the app does not offer to delete a note: the main one, the two it always has,
/// and `row`, the one that stands in the row of its kind (functional spec 18.3).
pub fn is_kept(uid: &str, row: Option<&str>) -> bool {
    uid == MAIN || is_fixed(uid) || row == Some(uid)
}

/// The note a row at the top of My desk stands for, chosen as Andy's page chooses it (spec
/// 18.3): the one of the fixed id, else the one of that kind changed last, else the fixed id,
/// which is not made yet. `notes` are those Andy lists, newest change first, then those with
/// unsent text that only this computer has. A Note has no row.
pub fn home_of(kind: Kind, notes: &[(String, Kind)]) -> Option<&str> {
    let fixed = match kind {
        Kind::Note => return None,
        Kind::Focus => FOCUS,
        Kind::Reminder => REMINDERS,
    };
    if notes.iter().any(|(uid, _)| uid == fixed) {
        return Some(fixed);
    }
    let other = notes.iter().find(|(_, of)| *of == kind);
    Some(other.map_or(fixed, |(uid, _)| uid))
}

/// How many notes Andy allows that are not deleted.
pub const MAX_NOTES: usize = 20;

/// What a note is (functional spec 14): chosen when it is made, and never changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Note,
    /// A very short task list.
    Focus,
    /// A list of things to be reminded of.
    Reminder,
}

impl Kind {
    /// The name Andy uses.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Note => "note",
            Kind::Focus => "focus",
            Kind::Reminder => "reminder",
        }
    }

    /// A list of one item on each line: its card in All notes needs the whole text.
    pub fn is_list(self) -> bool {
        matches!(self, Kind::Focus | Kind::Reminder)
    }

    /// A missing name, or one this version does not have, is a note.
    pub fn named(name: Option<&str>) -> Kind {
        match name {
            Some("focus") => Kind::Focus,
            Some("reminder") => Kind::Reminder,
            _ => Kind::Note,
        }
    }
}

/// A note's public id, as Andy takes it: 1 to 36 of lowercase letters, digits and dashes. It
/// is lowercase only because Windows and macOS do not tell `Main` from `main` in file names.
pub fn is_uid(text: &str) -> bool {
    (1..=36).contains(&text.len())
        && text
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

/// A fresh uid for a note made here: a lowercase hyphenated UUID.
pub fn new_uid() -> String {
    Uuid::new_v4().hyphenated().to_string()
}

/// The label of the window that shows a note. The main note keeps `main`, so its saved place
/// stays.
pub fn label_of(uid: &str) -> String {
    if uid == MAIN {
        MAIN.to_owned()
    } else {
        format!("note-{uid}")
    }
}

/// The note a window label stands for, if it stands for one.
pub fn uid_of(label: &str) -> Option<&str> {
    if label == MAIN {
        return Some(MAIN);
    }
    // `note-main` would be a second window for the main note.
    label
        .strip_prefix("note-")
        .filter(|uid| is_uid(uid) && *uid != MAIN)
}

/// The local copy of a note. A file name made only of a checked uid cannot leave the folder
/// or be mistaken for a set-aside file, whose names start with `old-`.
pub fn file_of(uid: &str) -> Option<String> {
    match uid {
        MAIN => Some("buffer.json".to_owned()),
        _ if is_uid(uid) => Some(format!("note-{uid}.json")),
        _ => None,
    }
}

/// What a note remembers about its colour.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shade {
    /// `None` until one was picked here or taken from Andy: the note is blue.
    pub name: Option<String>,
    /// The name is not yet stored in Andy.
    pub pending: bool,
}

/// What Andy's list says about a note's colour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Listed<'a> {
    /// The note is not on the list, or its entry has no `color` field.
    Nothing,
    /// The field is there and `null`: nobody picked one.
    Unset,
    Named(&'a str),
}

/// What to do after reading the list.
#[derive(Debug, PartialEq)]
pub enum Colour {
    /// Nothing changes.
    Keep,
    /// Show this name; the settings changed.
    Take(String),
    /// Send the colour this computer has.
    Send(String),
}

/// The rules of 15.5. `known` says whether this version has the colour. A name it does not
/// have shows as blue and is never sent back.
pub fn reconcile(shade: &mut Shade, listed: Listed, known: impl Fn(&str) -> bool) -> Colour {
    if shade.pending {
        // Own pick first: the listed colour is ignored until Andy has it.
        return shade.name.clone().map_or(Colour::Keep, Colour::Send);
    }
    match listed {
        Listed::Nothing => Colour::Keep,
        Listed::Unset => match shade.name.clone() {
            Some(name) => {
                shade.pending = true;
                Colour::Send(name)
            }
            None => Colour::Keep,
        },
        Listed::Named(name) => {
            let name = if known(name) { name } else { "blue" };
            if shade.name.as_deref() == Some(name) {
                Colour::Keep
            } else {
                shade.name = Some(name.to_owned());
                Colour::Take(name.to_owned())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn palette(name: &str) -> bool {
        ["yellow", "pink", "blue"].contains(&name)
    }

    fn own(name: &str, pending: bool) -> Shade {
        Shade {
            name: Some(name.to_owned()),
            pending,
        }
    }

    #[test]
    fn a_kind_goes_by_andys_name_and_anything_else_is_a_note() {
        for kind in [Kind::Note, Kind::Focus, Kind::Reminder] {
            assert_eq!(Kind::named(Some(kind.name())), kind);
        }
        for name in [None, Some("Focus"), Some("list"), Some("")] {
            assert_eq!(Kind::named(name), Kind::Note, "{name:?}");
        }
    }

    #[test]
    fn what_stands_in_a_row_is_not_deleted() {
        assert!(is_kept(MAIN, None));
        assert!(is_kept(FOCUS, Some(FOCUS)));
        // The fixed one, also before the list has it and another still has the row.
        assert!(is_kept(REMINDERS, Some("older")));
        // An older one that fills the row, and one that does not.
        assert!(is_kept("older", Some("older")));
        assert!(!is_kept("another", Some("older")));
        // A Note has no row.
        assert!(!is_kept("note", None));
    }

    #[test]
    fn a_row_of_my_desk_takes_the_fixed_note_else_the_one_changed_last() {
        let notes = |list: &[(&str, Kind)]| -> Vec<(String, Kind)> {
            list.iter()
                .map(|(uid, kind)| (uid.to_string(), *kind))
                .collect()
        };
        // Nothing yet: the fixed id, to be made.
        assert_eq!(home_of(Kind::Focus, &[]), Some("focus"));
        assert_eq!(home_of(Kind::Reminder, &[]), Some("reminders"));
        // Older ones: the first listed of the kind.
        let older = notes(&[
            ("main", Kind::Note),
            ("b-2", Kind::Focus),
            ("a-1", Kind::Focus),
        ]);
        assert_eq!(home_of(Kind::Focus, &older), Some("b-2"));
        assert_eq!(home_of(Kind::Reminder, &older), Some("reminders"));
        // The fixed one wins, however long ago it changed.
        let both = notes(&[("b-2", Kind::Focus), ("focus", Kind::Focus)]);
        assert_eq!(home_of(Kind::Focus, &both), Some("focus"));
        assert_eq!(home_of(Kind::Note, &both), None);
    }

    #[test]
    fn a_uid_is_what_andy_accepts() {
        for uid in [
            "main",
            "a",
            "0f5e1c6e-9d3a-4f0b-8c1e-2b7a4d5e6f70",
            &"x".repeat(36),
        ] {
            assert!(is_uid(uid), "{uid}");
        }
        for uid in [
            "",
            "Main",
            "a_b",
            "a b",
            "a/b",
            "..",
            "a.b",
            "é",
            "a\n",
            &"x".repeat(37),
        ] {
            assert!(!is_uid(uid), "{uid:?}");
        }
    }

    #[test]
    fn a_new_uid_is_one_andy_accepts_and_does_not_repeat() {
        let first = new_uid();
        assert!(is_uid(&first));
        assert_eq!(first.len(), 36);
        assert_ne!(first, new_uid());
    }

    #[test]
    fn labels_and_uids_go_both_ways() {
        let uid = "0f5e1c6e-9d3a-4f0b-8c1e-2b7a4d5e6f70";
        assert_eq!(label_of(MAIN), "main");
        assert_eq!(label_of(uid), format!("note-{uid}"));
        assert_eq!(uid_of("main"), Some("main"));
        assert_eq!(uid_of(&label_of(uid)), Some(uid));
        for label in [
            "notes",
            "note-",
            "note-main",
            "note-A",
            "note-a/b",
            "other",
            "",
        ] {
            assert_eq!(uid_of(label), None, "{label}");
        }
    }

    #[test]
    fn a_file_name_is_built_only_from_a_checked_uid() {
        assert_eq!(file_of("main").as_deref(), Some("buffer.json"));
        assert_eq!(file_of("abc-1").as_deref(), Some("note-abc-1.json"));
        for uid in ["", "../buffer", "A", "a.json", "a/b"] {
            assert_eq!(file_of(uid), None, "{uid:?}");
        }
        // Set-aside files start with `old-`, which no note file does.
        assert!(!file_of("old-x").unwrap().starts_with("old-"));
    }

    #[test]
    fn the_listed_colour_is_shown_when_nothing_waits_to_be_sent() {
        let mut shade = own("yellow", false);
        assert_eq!(
            reconcile(&mut shade, Listed::Named("pink"), palette),
            Colour::Take("pink".into())
        );
        assert_eq!(shade, own("pink", false));
        assert_eq!(
            reconcile(&mut shade, Listed::Named("pink"), palette),
            Colour::Keep
        );
        let mut new = Shade::default();
        assert_eq!(
            reconcile(&mut new, Listed::Named("blue"), palette),
            Colour::Take("blue".into())
        );
    }

    #[test]
    fn an_unknown_name_is_blue_and_never_sent_back() {
        let mut shade = own("yellow", false);
        assert_eq!(
            reconcile(&mut shade, Listed::Named("darkblue"), palette),
            Colour::Take("blue".into())
        );
        assert!(!shade.pending);
        assert_eq!(
            reconcile(&mut shade, Listed::Named("darkblue"), palette),
            Colour::Keep
        );
    }

    #[test]
    fn a_pick_waiting_to_be_sent_beats_the_list() {
        let mut shade = own("yellow", true);
        for listed in [Listed::Named("pink"), Listed::Unset, Listed::Nothing] {
            assert_eq!(
                reconcile(&mut shade, listed, palette),
                Colour::Send("yellow".into())
            );
            assert_eq!(shade, own("yellow", true));
        }
    }

    #[test]
    fn the_first_colour_picked_is_given_to_andy() {
        let mut shade = own("yellow", false);
        assert_eq!(
            reconcile(&mut shade, Listed::Unset, palette),
            Colour::Send("yellow".into())
        );
        assert!(shade.pending);
        // With none picked here, the note stays blue and nothing is sent.
        let mut none = Shade::default();
        assert_eq!(reconcile(&mut none, Listed::Unset, palette), Colour::Keep);
        assert_eq!(none, Shade::default());
    }

    #[test]
    fn an_older_andy_or_a_note_off_the_list_changes_nothing() {
        let mut shade = own("yellow", false);
        assert_eq!(
            reconcile(&mut shade, Listed::Nothing, palette),
            Colour::Keep
        );
        assert_eq!(shade, own("yellow", false));
    }
}
