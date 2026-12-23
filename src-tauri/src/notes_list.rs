//! Andy's list of notes: asked as often as Andy says (30 s or 5 min, spec 13.9) and when
//! a window gets the focus, kept in
//! notes.json for the first moments of the next start, and the place where the shared colour
//! is settled (technical design 15.2, 15.5).

use std::collections::HashSet;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::{Value, json};
use tauri::{AppHandle, Emitter, Manager};

use crate::api::{Api, ApiResult};
use crate::clocks::{self, Clock};
use crate::notes::{self, Colour, Kind, Listed, Shade};
use crate::settings;
use crate::{color, state, windows};

const FILE: &str = "notes.json";
/// A focus event is not a reason to ask again right after an answer.
const MIN_GAP: Duration = Duration::from_secs(5);

/// A note as Andy lists it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub uid: String,
    pub title: String,
    pub version: u64,
    pub updated_at: Option<String>,
    pub device: Option<String>,
    pub kind: Kind,
}

/// What a window is told after each round.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Round {
    /// The last answer: 200, 304, 0 for no answer, or the error's status.
    pub status: u16,
    pub notes: Vec<Entry>,
}

#[derive(Default)]
struct Known {
    etag: Option<String>,
    notes: Vec<Entry>,
    /// The list had a `color` field, so this Andy stores colours.
    colors: bool,
    /// Counts colour picks and sends: a list asked for before the last one is not trusted.
    epoch: u64,
    asked_at: Option<Instant>,
    busy: bool,
    /// A question was skipped, being too soon or with another under way.
    skipped: bool,
    /// Notes whose colour is on its way to Andy.
    sending: HashSet<String>,
}

impl Known {
    /// Starts a question, unless one is under way or was just answered; `force` asks again
    /// however soon. Returns the epoch it is asked in.
    fn begin(&mut self, force: bool, now: Instant) -> Option<u64> {
        let recent = self
            .asked_at
            .is_some_and(|at| now.duration_since(at) < MIN_GAP);
        self.skipped = self.busy || (recent && !force);
        if self.skipped {
            return None;
        }
        self.busy = true;
        self.asked_at = Some(now);
        Some(self.epoch)
    }

    /// When the timer asks next: at `due`, or sooner when a window became active, its
    /// question was skipped and no request has told Andy since (`owed`).
    fn next_question(&self, due: Instant, owed: bool) -> Instant {
        match self.asked_at {
            Some(at) if self.skipped && owed => due.min(at + MIN_GAP),
            _ => due,
        }
    }

    /// Puts a note Andy has just stored at the head of the list, where Andy has it. Without
    /// this a new note is on no list until the next round, as its copy is no longer unsent.
    /// The next answer still has the last word.
    fn stored(&mut self, entry: Entry) {
        self.notes.retain(|known| known.uid != entry.uid);
        self.notes.insert(0, entry);
        // The next question gets the whole list. A note deleted elsewhere can leave Andy's
        // list as this ETag has it, and a `304` would keep the note here.
        self.etag = None;
        // A list asked for before this save does not have it.
        self.epoch += 1;
    }
}

#[derive(Default)]
pub struct List {
    inner: Mutex<Known>,
    /// Held while notes.json is written, which happens one write at a time.
    writing: Mutex<()>,
}

impl List {
    fn lock(&self) -> MutexGuard<'_, Known> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn entries(&self) -> Vec<Entry> {
        self.lock().notes.clone()
    }

    /// A note this computer deleted is gone from the list now, not at the next round.
    pub fn remove(&self, uid: &str) {
        self.lock().notes.retain(|entry| entry.uid != uid);
    }
}

fn text_of(entry: &Value, key: &str) -> Option<String> {
    entry.get(key)?.as_str().map(str::to_owned)
}

/// The notes of a list reply; `None` when it is not Andy's list.
fn entries_of(body: &serde_json::Map<String, Value>) -> Option<Vec<Entry>> {
    let mut entries = Vec::new();
    for note in body.get("notes")?.as_array()? {
        let uid = text_of(note, "uid").filter(|uid| notes::is_uid(uid))?;
        entries.push(Entry {
            title: text_of(note, "title").unwrap_or_default(),
            version: note.get("version")?.as_u64()?,
            // Andy's name, or the one the saved copy of the list uses.
            updated_at: text_of(note, "updated_at").or_else(|| text_of(note, "updatedAt")),
            device: text_of(note, "device"),
            kind: Kind::named(note.get("kind").and_then(Value::as_str)),
            uid,
        });
    }
    Some(entries)
}

/// What the list says about a note's colour.
fn listed_color<'a>(body: &'a serde_json::Map<String, Value>, uid: &str) -> Listed<'a> {
    let note = body
        .get("notes")
        .and_then(Value::as_array)
        .and_then(|notes| {
            notes
                .iter()
                .find(|note| note.get("uid") == Some(&json!(uid)))
        });
    match note.and_then(|note| note.get("color")) {
        None => Listed::Nothing,
        Some(Value::Null) => Listed::Unset,
        Some(Value::String(name)) => Listed::Named(name),
        // A value that is neither: treated like an Andy that does not store colours.
        Some(_) => Listed::Nothing,
    }
}

fn has_color_field(body: &serde_json::Map<String, Value>) -> bool {
    body.get("notes")
        .and_then(Value::as_array)
        .is_some_and(|notes| {
            notes.iter().all(|note| {
                note.get("color")
                    .is_some_and(|c| c.is_string() || c.is_null())
            })
        })
}

fn shade_of(note: &settings::NoteSettings) -> Shade {
    Shade {
        name: note.color.clone(),
        pending: note.color_pending,
    }
}

/// What the notes window and the tray list: Andy's notes, and notes only this computer has.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub uid: String,
    pub kind: Kind,
    pub title: String,
    pub color: String,
    pub unsent: bool,
    /// It has no text that this computer knows of, so it is deleted without a question.
    pub blank: bool,
    pub open: bool,
    /// When Andy last stored the text (UTC); none for a note it does not have.
    pub updated_at: Option<String>,
    /// A Focus whose whole text is here; the page names the task it is at.
    pub focus: Option<Focused>,
}

#[derive(Debug, Serialize)]
pub struct Focused {
    pub text: String,
    pub clocks: Vec<Clock>,
}

/// The entry for a save Andy answered; `None` when the reply says nothing was stored, as for
/// blank text of a note it does not have (`version` 0).
fn stored_entry(uid: &str, content: &str, kind: Kind, reply: &ApiResult) -> Option<Entry> {
    let body = reply.body.as_ref().filter(|_| reply.status == 200)?;
    Some(Entry {
        uid: uid.to_owned(),
        title: title_of(content),
        version: body.get("version")?.as_u64().filter(|&v| v > 0)?,
        updated_at: body
            .get("updated_at")
            .and_then(Value::as_str)
            .map(str::to_owned),
        device: Some(crate::api::DEVICE.to_owned()),
        kind,
    })
}

/// Takes in the reply to a save, so that the note keeps its card until the next round.
pub fn saved(app: &AppHandle, uid: &str, content: &str, kind: Kind, reply: &ApiResult) {
    let Some(entry) = stored_entry(uid, content, kind, reply) else {
        return;
    };
    app.state::<List>().lock().stored(entry);
    store_list(app);
}

/// True when this write of a note's copy changes its card in All notes, for a note made here
/// that Andy is about to get: the card comes with the first text, its title follows the first
/// line, and "Not saved" goes once it is sent.
pub fn card_changed(before: Option<&str>, after: &str) -> bool {
    let card = |json: &str| {
        let value: Value = serde_json::from_str(json).ok()?;
        let text = value.get("text")?.as_str()?;
        let unsent = value.get("dirty")?.as_bool()? && !text.trim().is_empty();
        let new = value.get("created_here") == Some(&json!(true));
        Some((new, unsent, title_of(text)))
    };
    let before = before.and_then(card);
    let after = card(after);
    let new = |card: &Option<(bool, bool, String)>| card.as_ref().is_some_and(|card| card.0);
    // The write that records the first save no longer says the note is new.
    (new(&before) || new(&after)) && before != after
}

/// The first non-blank line, cut to 60 characters, as Andy makes its titles.
pub fn title_of(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(|line| line.chars().take(60).collect())
        .unwrap_or_default()
}

/// What a note's local file says: its text and whether it is waiting to be sent.
pub fn local_note(app: &AppHandle, uid: &str) -> Option<(String, bool)> {
    local_copy(app, uid).map(|(text, dirty, _)| (text, dirty))
}

/// As `local_note`, with the version of Andy's that the text goes on from.
fn local_copy(app: &AppHandle, uid: &str) -> Option<(String, bool, u64)> {
    let json = state::saved(app, &notes::file_of(uid)?)?;
    let value: Value = serde_json::from_str(&json).ok()?;
    let text = value.get("text")?.as_str()?.to_owned();
    let dirty = value.get("dirty")?.as_bool()?;
    let base_version = value
        .get("base_version")
        .and_then(Value::as_u64)
        .unwrap_or(0);
    Some((text, dirty, base_version))
}

/// The copy here is Andy's text or newer, not one from before a change made elsewhere.
fn is_current(dirty: bool, base_version: u64, listed: Option<u64>) -> bool {
    dirty || listed.is_none_or(|version| base_version >= version)
}

/// The main note leads; the others keep their order.
fn main_first(rows: &mut [Row]) {
    // The sort is stable.
    rows.sort_by_key(|row| row.uid != notes::MAIN);
}

/// No title, and nothing written in the copy here, if there is one.
fn is_blank(title: &str, copy: Option<&str>) -> bool {
    title.is_empty() && copy.is_none_or(|text| text.trim().is_empty())
}

/// What My desk shows: the two rows at the top, and a card for each other note.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Desk {
    pub focus: Row,
    pub reminders: Row,
    pub notes: Vec<Row>,
    /// There are as many notes as Andy takes.
    pub full: bool,
}

/// Which note is the Focus, or the Reminders (functional spec 18.3).
pub fn home(app: &AppHandle, kind: Kind) -> Option<String> {
    let listed = app.state::<List>().entries();
    let mut known: Vec<(String, Kind)> = listed
        .iter()
        .map(|entry| (entry.uid.clone(), entry.kind))
        .collect();
    for uid in settings::store(app).get().notes.keys() {
        if !listed.iter().any(|entry| &entry.uid == uid)
            && local_note(app, uid).is_some_and(|(text, dirty)| dirty && !text.trim().is_empty())
        {
            known.push((uid.clone(), kind_of(app, uid)));
        }
    }
    notes::home_of(kind, &known).map(str::to_owned)
}

/// Takes the row of the Focus, or of the Reminders, out of the cards. With none yet, or one
/// that has no text anywhere, the row is there all the same, empty.
fn take_home(app: &AppHandle, rows: &mut Vec<Row>, kind: Kind) -> Row {
    let uid = home(app, kind).unwrap_or_default();
    if let Some(at) = rows.iter().position(|row| row.uid == uid) {
        return rows.remove(at);
    }
    let settings = settings::store(app).get();
    Row {
        color: settings.view(&uid).color,
        // Its window may be open, with nothing typed yet.
        open: settings.note(&uid).open,
        uid,
        kind,
        title: String::new(),
        unsent: false,
        blank: true,
        updated_at: None,
        focus: None,
    }
}

fn desk(app: &AppHandle) -> Desk {
    let mut notes = rows(app);
    Desk {
        focus: take_home(app, &mut notes, Kind::Focus),
        reminders: take_home(app, &mut notes, Kind::Reminder),
        notes,
        full: windows::is_full(app),
    }
}

/// One row for each note: the main note first, then newest change first as Andy lists them,
/// then those only here.
pub fn rows(app: &AppHandle) -> Vec<Row> {
    let settings = settings::store(app).get();
    let listed = app.state::<List>().entries();
    let row = |uid: &str, title: String, updated_at: Option<String>, version: Option<u64>| {
        let copy = local_copy(app, uid);
        let focus = match &copy {
            Some((text, dirty, base))
                if kind_of(app, uid).is_list() && is_current(*dirty, *base, version) =>
            {
                Some(Focused {
                    text: text.clone(),
                    clocks: clocks::of(app, uid),
                })
            }
            _ => None,
        };
        let local = copy.map(|(text, dirty, _)| (text, dirty));
        let note = settings.note(uid);
        let title = match &local {
            Some((text, true)) if !text.trim().is_empty() => title_of(text),
            _ => title,
        };
        Row {
            uid: uid.to_owned(),
            kind: kind_of(app, uid),
            blank: is_blank(&title, local.as_ref().map(|(text, _)| text.as_str())),
            title,
            color: settings.view(uid).color,
            unsent: local.is_some_and(|(text, dirty)| dirty && !text.trim().is_empty()),
            open: note.open,
            updated_at,
            focus,
        }
    };
    let mut rows: Vec<Row> = listed
        .iter()
        .map(|entry| {
            let (title, at) = (entry.title.clone(), entry.updated_at.clone());
            row(&entry.uid, title, at, Some(entry.version))
        })
        .collect();
    for uid in settings.notes.keys() {
        if !listed.iter().any(|entry| &entry.uid == uid)
            && let Some((text, true)) = local_note(app, uid)
            && !text.trim().is_empty()
        {
            rows.push(row(uid, title_of(&text), None, None));
        }
    }
    main_first(&mut rows);
    rows
}

/// What the list says a note is; `None` for a note it does not have.
pub fn listed_kind(app: &AppHandle, uid: &str) -> Option<Kind> {
    let list = app.state::<List>();
    let known = list.lock();
    known
        .notes
        .iter()
        .find(|entry| entry.uid == uid)
        .map(|entry| entry.kind)
}

/// What a note is: as this computer has it, else as Andy lists it, else a note.
pub fn kind_of(app: &AppHandle, uid: &str) -> Kind {
    match settings::store(app).get().notes.get(uid) {
        Some(note) => note.kind,
        None => listed_kind(app, uid).unwrap_or_default(),
    }
}

/// Keeps the listed kind of each note that has settings here. Andy has the last word: a note
/// whose kind was not known when its window opened is redrawn. No settings are made for a
/// note that has none: until it has some, `kind_of` takes the kind from the list.
fn take_kinds(app: &AppHandle, entries: &[Entry]) {
    let store = settings::store(app);
    for entry in entries {
        let differs = store
            .get()
            .notes
            .get(&entry.uid)
            .is_some_and(|note| note.kind != entry.kind);
        if differs {
            let view = store.update(app, &entry.uid, |note| note.kind = entry.kind);
            windows::apply_view(app, &entry.uid, &view);
        }
    }
}

/// Writes the list as it is now. A round and a save can both ask at once: the one that goes
/// second reads the list again, so an older list never lands last.
fn store_list(app: &AppHandle) {
    let list = app.state::<List>();
    let _writing = list.writing.lock().unwrap_or_else(PoisonError::into_inner);
    let json = {
        let known = list.lock();
        json!({ "schema": 1, "etag": known.etag, "notes": known.notes }).to_string()
    };
    if let Err(error) = state::write_file(app, FILE, &json) {
        eprintln!("could not save the list of notes: {error}");
    }
}

/// The list as it was at the last run, for the first moments before Andy answers.
pub fn load(app: &AppHandle) -> List {
    let list = List::default();
    if let Some(json) = state::saved(app, FILE)
        && let Ok(value) = serde_json::from_str::<Value>(&json)
        && let Some(body) = value.as_object()
        && let Some(entries) = entries_of(body)
    {
        // The ETag is not taken back: the first question gets the whole list.
        list.lock().notes = entries;
    }
    list
}

fn tell(app: &AppHandle, status: u16) {
    let round = Round {
        status,
        notes: app.state::<List>().entries(),
    };
    let _ = app.emit("list-changed", round);
}

/// Asks for the list now, unless one question is under way or was just answered. True when
/// it was asked.
pub async fn poll(app: &AppHandle, force: bool) -> bool {
    let api = app.state::<Api>();
    let begun = app.state::<List>().lock().begin(force, Instant::now());
    let Some(epoch) = begun else {
        // The timer may now have to ask sooner than it meant to.
        api.wait().wake();
        return false;
    };
    let etag = app.state::<List>().lock().etag.clone();
    let result = api.list(etag.as_deref()).await;
    let status = match &result {
        Ok(result) => settle(app, epoch, result).await,
        // Not connected, or the keychain could not be read.
        Err(_) => 0,
    };
    app.state::<List>().lock().busy = false;
    tell(app, status);
    send_pending(app).await;
    true
}

/// Takes in an answer; returns the status to report.
async fn settle(app: &AppHandle, epoch: u64, result: &ApiResult) -> u16 {
    if result.status != 200 {
        return result.status;
    }
    let Some(body) = result.body.as_ref() else {
        return 0;
    };
    let Some(entries) = entries_of(body) else {
        // A 200 that is not Andy's list, such as a sign-in page of a network.
        return 0;
    };
    let colors = has_color_field(body);
    let list = app.state::<List>();
    let current = {
        let mut known = list.lock();
        known.colors = colors;
        // Never from a list that was asked for before the last pick or send.
        let current = known.epoch == epoch;
        if current {
            known.etag = result.etag.clone();
            known.notes = entries.clone();
        }
        current
    };
    if current {
        store_list(app);
        if colors {
            take_colors(app, body, &entries);
        }
        // After the colours: taking one can make a note's settings, which need the kind.
        take_kinds(app, &entries);
        windows::keep_reminders(app);
    }
    200
}

/// Shows the listed colours, for each note that has no pick of its own waiting.
fn take_colors(app: &AppHandle, body: &serde_json::Map<String, Value>, entries: &[Entry]) {
    let store = settings::store(app);
    for entry in entries {
        let settings = store.get().note(&entry.uid);
        let mut shade = shade_of(&settings);
        let listed = listed_color(body, &entry.uid);
        let kept = shade.clone();
        let action = notes::reconcile(&mut shade, listed, color::is_known);
        if shade == kept && action == Colour::Keep {
            continue;
        }
        let view = store.update(app, &entry.uid, |note| {
            note.color = shade.name.clone();
            note.color_pending = shade.pending;
        });
        if matches!(action, Colour::Take(_)) {
            windows::apply_view(app, &entry.uid, &view);
        }
    }
}

/// Sends the colours picked here that Andy has not got, for notes that are on its list.
pub async fn send_pending(app: &AppHandle) {
    let wanted: Vec<(String, String)> = {
        let list = app.state::<List>();
        let known = list.lock();
        if !known.colors {
            return;
        }
        let settings = settings::store(app).get();
        known
            .notes
            .iter()
            .filter(|entry| !known.sending.contains(&entry.uid))
            .filter_map(|entry| {
                let note = settings.note(&entry.uid);
                (note.color_pending)
                    .then(|| note.color.map(|name| (entry.uid.clone(), name)))
                    .flatten()
            })
            .collect()
    };
    for (uid, name) in wanted {
        send_one(app, &uid, &name).await;
    }
}

async fn send_one(app: &AppHandle, uid: &str, name: &str) {
    let list = app.state::<List>();
    if !list.lock().sending.insert(uid.to_owned()) {
        return;
    }
    let result = app.state::<Api>().set_color(uid, name).await;
    {
        let mut known = list.lock();
        known.sending.remove(uid);
        known.epoch += 1;
    }
    let Ok(result) = result else { return };
    let drop_it = matches!(result.status, 404 | 410 | 422);
    if result.status != 200 && !drop_it {
        // Kept for the next round: Andy may be restarting.
        return;
    }
    // A pick made while this one was on its way stays pending, and goes next.
    let store = settings::store(app);
    store.update(app, uid, |note| {
        if drop_it || note.color.as_deref() == Some(name) {
            note.color_pending = false;
        }
    });
    if store.get().note(uid).color_pending {
        Box::pin(send_one(
            app,
            uid,
            name_now(app, uid).as_deref().unwrap_or(name),
        ))
        .await;
    }
}

fn name_now(app: &AppHandle, uid: &str) -> Option<String> {
    settings::store(app).get().note(uid).color
}

/// A colour was picked on this computer. It shows at once; this keeps it and sends it.
pub fn picked(app: &AppHandle, uid: &str, name: &str) -> settings::View {
    app.state::<List>().lock().epoch += 1;
    let view = settings::store(app).update(app, uid, |note| {
        note.color = Some(name.to_owned());
        note.color_pending = true;
    });
    let app = app.clone();
    tauri::async_runtime::spawn(async move { send_pending(&app).await });
    view
}

/// The connection was saved. A first connection opens the main note, and tells the windows that
/// are open already (a Reminders window kept from the list with no connection at the start) to
/// take it; another address means another set of notes; the same address with a new token only
/// restarts the engines.
pub fn connection_changed(app: &AppHandle, before: Option<&str>, after: &str) {
    if before == Some(after) {
        app.state::<List>().lock().etag = None;
        let _ = app.emit("connection-changed", ());
    } else {
        *app.state::<List>().lock() = Known::default();
        if before.is_none() {
            // Before the main note's window is made: that one starts with the connection.
            let _ = app.emit("connection-changed", ());
            let _ = windows::open_note(app, notes::MAIN);
        } else {
            windows::reset_for_new_server(app);
        }
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move { poll(&app, true).await });
}

/// Starts the rounds, each as long after the last reply as Andy asked for.
pub fn start(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            if !poll(&app, false).await {
                // Another question is under way or just answered.
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
            let api = app.state::<Api>();
            let next = |due| {
                let owed = api.caller().owed().is_some();
                app.state::<List>().lock().next_question(due, owed)
            };
            api.wait().until(next).await;
        }
    });
}

/// True when connecting to this address would set aside text that was never sent: another
/// server than the saved one, and a note with unsent text.
// Async, as it may read the keychain: a plain command would do that on the main thread.
#[tauri::command]
pub async fn would_set_aside(app: AppHandle, address: String) -> bool {
    let Ok(address) = crate::api::check_address(&address) else {
        return false;
    };
    if app.state::<Api>().server_url().ok().as_deref() == Some(address.as_str()) {
        return false;
    }
    settings::store(&app).get().notes.keys().any(|uid| {
        local_note(&app, uid).is_some_and(|(text, dirty)| dirty && !text.trim().is_empty())
    })
}

/// The rows, for the notes window.
#[tauri::command]
pub fn list_notes(app: AppHandle) -> Desk {
    desk(&app)
}

/// A window gained the focus, or the network is back.
#[tauri::command]
pub async fn refresh_list(app: AppHandle) {
    poll(&app, true).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(json: &str) -> serde_json::Map<String, Value> {
        serde_json::from_str::<Value>(json)
            .unwrap()
            .as_object()
            .unwrap()
            .clone()
    }

    #[test]
    fn the_main_note_leads_and_the_others_keep_their_order() {
        let row = |uid: &str| Row {
            uid: uid.to_owned(),
            kind: Kind::Note,
            title: String::new(),
            color: "blue".to_owned(),
            unsent: false,
            blank: true,
            open: true,
            updated_at: None,
            focus: None,
        };
        let mut rows = vec![row("b"), row("a"), row(notes::MAIN), row("c")];
        main_first(&mut rows);
        let uids: Vec<_> = rows.iter().map(|row| row.uid.as_str()).collect();
        assert_eq!(uids, [notes::MAIN, "b", "a", "c"]);
    }

    fn reply(status: u16, json: &str) -> ApiResult {
        ApiResult {
            status,
            retry_after: None,
            etag: None,
            body: Some(body(json)),
            poll: None,
        }
    }

    #[test]
    fn a_stored_save_is_what_the_list_will_say() {
        let answer = reply(200, r#"{"version":1,"updated_at":"2026-12-13 10:00:00"}"#);
        let entry = stored_entry("a-1", "\n milk \neggs", Kind::Focus, &answer).unwrap();
        assert_eq!(entry.uid, "a-1");
        assert_eq!(entry.title, "milk");
        assert_eq!(entry.version, 1);
        assert_eq!(entry.updated_at.as_deref(), Some("2026-12-13 10:00:00"));
        assert_eq!(entry.kind, Kind::Focus);
        for (status, json) in [
            // Blank text for a note Andy does not have: nothing is stored.
            (200, r#"{"version":0,"updated_at":null}"#),
            (200, r#"{"page":"sign in"}"#),
            (410, r#"{"error":"note deleted"}"#),
            (409, r#"{"error":"20 notes already"}"#),
            (502, r#"{"version":1}"#),
        ] {
            let answer = reply(status, json);
            assert_eq!(
                stored_entry("a-1", "x", Kind::Note, &answer),
                None,
                "{json}"
            );
        }
    }

    #[test]
    fn a_saved_note_is_listed_until_andy_says_otherwise() {
        let entry = |uid: &str, version| {
            let json = format!(r#"{{"version":{version}}}"#);
            stored_entry(uid, uid, Kind::Note, &reply(200, &json)).unwrap()
        };
        let mut known = Known {
            etag: Some("abc".to_owned()),
            notes: vec![entry(notes::MAIN, 3), entry("a", 1)],
            epoch: 4,
            ..Known::default()
        };
        let uids = |known: &Known| -> Vec<String> {
            known.notes.iter().map(|entry| entry.uid.clone()).collect()
        };
        known.stored(entry("b", 1));
        assert_eq!(uids(&known), ["b", notes::MAIN, "a"]);
        // A later save of it does not list it twice.
        known.stored(entry("a", 2));
        assert_eq!(uids(&known), ["a", "b", notes::MAIN]);
        assert_eq!(known.notes[0].version, 2);
        // With no ETag the next answer is the whole list, which drops a note deleted on
        // another device; one asked for before the save is not taken.
        assert_eq!(known.etag, None);
        assert_eq!(known.epoch, 6);
    }

    #[test]
    fn all_notes_is_drawn_again_for_a_note_made_here() {
        let copy = |text: &str, dirty: bool, new: bool| {
            let mut value = json!({ "text": text, "dirty": dirty });
            if new {
                value["created_here"] = json!(true);
            }
            value.to_string()
        };
        let changed = |before: &str, after: &str| card_changed(Some(before), after);
        let blank = copy("", false, true);
        // The card comes with the first text, and its title follows the first line.
        assert!(changed(&blank, &copy("m", true, true)));
        assert!(changed(&copy("m", true, true), &copy("mi", true, true)));
        // Not for each key after that.
        assert!(!changed(
            &copy("milk", true, true),
            &copy("milk\ne", true, true)
        ));
        // Sent: "Not saved" goes.
        assert!(changed(
            &copy("milk", true, true),
            &copy("milk", false, false)
        ));
        // Emptied before it was sent: the card goes.
        assert!(changed(&copy("m", true, true), &copy("", true, true)));
        // A note Andy already had keeps its card as it is until the next round.
        assert!(!changed(
            &copy("milk", false, false),
            &copy("tea", true, false)
        ));
        assert!(!card_changed(None, "not json"));
    }

    #[test]
    fn a_question_skipped_as_too_soon_is_asked_when_the_gap_ends_if_andy_was_not_told() {
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);
        let due = after(300);
        let mut known = Known::default();
        assert_eq!(known.begin(false, start), Some(0));
        known.busy = false;
        assert_eq!(known.next_question(due, true), due);
        // A window gets the focus 2 s after an answer: not asked, but not forgotten.
        assert_eq!(known.begin(false, after(2)), None);
        assert_eq!(known.next_question(due, true), after(5));
        // A request of the window's note told Andy meanwhile: nothing to hurry for.
        assert_eq!(known.next_question(due, false), due);
        // A wait that ends sooner still does.
        assert_eq!(known.next_question(after(3), true), after(3));
        // Asked: the timer goes back to what Andy said.
        assert!(known.begin(false, after(5)).is_some());
        assert_eq!(known.next_question(due, true), due);
        // Skipped because one is under way: asked again after the gap too.
        assert_eq!(known.begin(true, after(6)), None);
        assert_eq!(known.next_question(due, true), after(10));
    }

    #[test]
    fn a_note_is_blank_only_with_no_title_and_no_text_here() {
        assert!(is_blank("", None));
        assert!(is_blank("", Some(" \n\t ")));
        // Typed and sent here, before Andy's list says so.
        assert!(!is_blank("", Some("milk")));
        // Cleared here, but Andy still lists the old title.
        assert!(!is_blank("milk", Some("")));
        assert!(!is_blank("milk", None));
    }

    #[test]
    fn a_copy_from_before_a_change_elsewhere_is_not_current() {
        assert!(is_current(false, 3, Some(3)));
        // Sent, and the list not asked for since.
        assert!(is_current(false, 4, Some(3)));
        assert!(!is_current(false, 3, Some(4)));
        assert!(is_current(true, 3, Some(4)));
        // Andy does not list it.
        assert!(is_current(true, 0, None));
    }

    #[test]
    fn the_saved_list_keeps_the_times() {
        let listed =
            body(r#"{"notes":[{"uid":"main","version":1,"updated_at":"2026-12-11 14:02:11"}]}"#);
        let entries = entries_of(&listed).unwrap();
        let saved = json!({ "schema": 1, "notes": entries }).to_string();
        let back = entries_of(&body(&saved)).unwrap();
        assert_eq!(back, entries);
        assert_eq!(back[0].updated_at.as_deref(), Some("2026-12-11 14:02:11"));
    }

    #[test]
    fn a_title_is_the_first_line_cut_to_sixty() {
        assert_eq!(title_of("\n  \n  hello \nworld"), "hello");
        assert_eq!(title_of(""), "");
        assert_eq!(title_of(&"é".repeat(70)).chars().count(), 60);
    }

    #[test]
    fn the_list_is_read_with_its_colour_field() {
        let list = body(
            r#"{"notes":[
                {"uid":"main","title":"hi","version":3,"updated_at":"2026-12-11 10:00:00","device":"windows","color":null},
                {"uid":"a-1","title":"","version":1,"updated_at":null,"device":null,"color":"pink"}]}"#,
        );
        let entries = entries_of(&list).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].version, 3);
        assert_eq!(entries[1].device, None);
        assert!(has_color_field(&list));
        assert_eq!(listed_color(&list, "main"), Listed::Unset);
        assert_eq!(listed_color(&list, "a-1"), Listed::Named("pink"));
        assert_eq!(listed_color(&list, "gone"), Listed::Nothing);
    }

    #[test]
    fn the_list_says_which_note_is_a_focus() {
        let list = body(
            r#"{"notes":[
                {"uid":"main","version":1},
                {"uid":"a-1","version":1,"kind":"focus"},
                {"uid":"a-2","version":1,"kind":"note"}]}"#,
        );
        let entries = entries_of(&list).unwrap();
        let kinds: Vec<_> = entries.iter().map(|entry| entry.kind).collect();
        assert_eq!(kinds, [Kind::Note, Kind::Focus, Kind::Note]);
        // The saved copy of the list keeps it.
        let saved = json!({ "schema": 1, "notes": entries }).to_string();
        assert_eq!(entries_of(&body(&saved)).unwrap(), entries);
    }

    #[test]
    fn an_andy_without_colours_is_noticed() {
        let list = body(r#"{"notes":[{"uid":"main","title":"","version":1}]}"#);
        assert!(!has_color_field(&list));
        assert_eq!(listed_color(&list, "main"), Listed::Nothing);
        // A list with no notes at all shows nothing either way.
        assert!(has_color_field(&body(r#"{"notes":[]}"#)));
    }

    #[test]
    fn a_reply_that_is_not_the_list_is_refused() {
        assert!(entries_of(&body(r#"{"notes":"none"}"#)).is_none());
        assert!(entries_of(&body(r#"{"notes":[{"uid":"Bad Uid","version":1}]}"#)).is_none());
        assert!(entries_of(&body(r#"{"notes":[{"uid":"main"}]}"#)).is_none());
        assert!(entries_of(&body(r#"{"content":"x","version":1}"#)).is_none());
    }
}
