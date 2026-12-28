// The My desk window: the Focus, the Reminders, the list of notes, and the Settings page (start at login and the
// connection to Andy).

import { getCurrentWindow } from "@tauri-apps/api/window";

import {
  appVersion,
  autostart,
  clipFavoritesClear,
  clipOpen,
  clipSetHotkey,
  clipSetPaste,
  clipState,
  clipSwitch,
  connect,
  connection,
  deleteNote,
  focusSettings,
  listNotes,
  newNote,
  onList,
  onListChangedLocally,
  openCaptureSettings,
  openList,
  openNote,
  openReleases,
  openWeb,
  refreshList,
  restoreSize,
  savedOpen,
  savedShow,
  type Desk,
  type Row,
  setFocusSettings,
  setRemindersFront,
  remindersFront,
  recOpen,
  startCapture,
  wouldSetAside,
} from "./api";
import { captureTitle, isCaptureKey, isRecordKey, recordTitle } from "./capture-key";
import { captureNote } from "./capture-reply";
import { chooseHotkey } from "./clip-hotkey";
import { element } from "./dom";
import { type Card, focusCard, openOf, reminderCard } from "./focus-card";
import { isList, type ListKind } from "./kind";
import { loadRung, untilNextMinute } from "./reminder";
import { type ApiResult, deleteProblem, problem } from "./reply";
import { installEdgeGrips } from "./edge-grips";
import { restoreOnDoubleClick } from "./restore";
import { showUpdateLine } from "./update-line";
import { when } from "./when";

const DEFAULT_ADDRESS = "https://andy-service-production.up.railway.app";

const window_ = getCurrentWindow();
restoreOnDoubleClick(element("header"), restoreSize);
installEdgeGrips();
const lists = element("#lists");
const rows = element("#rows");
const trashIcon = element<HTMLTemplateElement>("#trash-icon");
const checkIcon = element<HTMLTemplateElement>("#check-icon");
const notesLabel = element("#notes-label");
const empty = element("#empty");
const status = element("#status");
const listPage = element("#list-page");
const page = element("#settings");
const add = element<HTMLButtonElement>("#add");
const deskBar = element("#desk-bar");
const back = element<HTMLButtonElement>("#back");
const title = element("#title");
const gear = element("#open-settings");
const form = element<HTMLFormElement>("#connect-form");
const address = element<HTMLInputElement>("#server-url");
const token = element<HTMLInputElement>("#token");
const message = element("#settings-message");
const connectButton = element<HTMLButtonElement>("#connect");
const state = element("#connection-state");
const heading = element("#connection-state").parentElement as HTMLElement;
const toggle = element<HTMLButtonElement>("#connection-toggle");
const backupsMessage = element("#backups-message");
const saved = element("#token-saved");
const autostartBox = element<HTMLInputElement>("#autostart");
const clipSection = element("#clip-section");
const clipHeading = element("#clip-heading");
const clipToggle = element<HTMLButtonElement>("#clip-toggle");
const clipBody = element("#clip-body");
const clipBox = element<HTMLInputElement>("#clip-on");
const clipMore = element("#clip-more");
const clipKey = element<HTMLButtonElement>("#clip-key");
const clipPaste = element<HTMLInputElement>("#clip-paste");
const favClear = element<HTMLButtonElement>("#fav-clear");
const optionsMessage = element("#options-message");
const backups = element<HTMLButtonElement>("#backups");
const minutesBox = element<HTMLSelectElement>("#focus-minutes");
const charsBox = element<HTMLSelectElement>("#focus-chars");
const focusMessage = element("#focus-message");
const frontBox = element<HTMLInputElement>("#reminders-front");

const say = (error: unknown) => {
  status.textContent = error instanceof Error ? error.message : String(error);
};

// ---- The list ----

/** The note whose card is asking whether to delete it. */
let asking: string | null = null;

function answer(kind: string, label: string, chosen: () => void): HTMLButtonElement {
  const button = document.createElement("button");
  button.type = "button";
  button.className = kind;
  button.textContent = label;
  button.addEventListener("click", chosen);
  return button;
}

const cardOf = (row: Row): Card | null => {
  if (!isList(row.kind)) return null;
  return row.kind === "focus"
    ? focusCard(row.title, row.focus)
    : reminderCard(row.title, row.focus, row.uid, Date.now(), loadRung());
};

/** What a card is called: a note by its first line, a list by the line it is at. */
const nameOf = (row: Row): string => {
  const card = cardOf(row);
  return card ? (card.title ?? "") : row.title;
};

/**
 * The tag of a Focus or of a Reminders: how many items are still open, in a pill; with none
 * open a light grey check. Nothing when this computer cannot count (functional spec 18.11).
 */
function countOf(open: number | null): HTMLElement | null {
  if (open === null) return null;
  const tag = document.createElement("span");
  if (open === 0) {
    tag.className = "count none";
    tag.title = "Nothing open";
    tag.setAttribute("aria-label", "Nothing open");
    tag.append(checkIcon.content.cloneNode(true));
    return tag;
  }
  tag.className = "count";
  tag.textContent = String(open);
  tag.title = `${open} open`;
  tag.setAttribute("aria-label", `${open} open`);
  return tag;
}

/**
 * The question takes the card's place. It is part of the page: a web view's own pop-up is
 * cut off in a window this narrow, and macOS shows none at all.
 */
function questionOf(row: Row): HTMLElement {
  const box = document.createElement("div");
  box.className = "ask";
  const question = document.createElement("span");
  question.textContent = `Delete "${nameOf(row) || "this note"}"? It can be restored on the web page.`;
  const answers = document.createElement("span");
  answers.className = "answers";
  answers.append(
    answer("yes", "Delete", () => void remove_(row)),
    answer("no", "Cancel", () => void ask(null)),
  );
  box.append(question, answers);
  return box;
}

/** The dot of a window that is open, and what has not reached Andy. */
function marksOf(row: Row): HTMLElement[] {
  const marks: HTMLElement[] = [];
  if (row.open) {
    const dot = document.createElement("span");
    dot.className = "on-screen";
    dot.title = "Open on screen";
    marks.push(dot);
  }
  if (row.unsent) {
    const badge = document.createElement("span");
    badge.className = "badge";
    badge.textContent = "Not saved";
    marks.push(badge);
  }
  return marks;
}

const NAMES: Record<ListKind, string> = { focus: "Focus", reminder: "Reminders" };

/**
 * The row of the Focus or of the Reminders, on one line (functional spec 18.11): its sign, its
 * name, what it is at, and the tag with how many items are open. An empty one is its name alone.
 */
function listRow(kind: ListKind, row: Row): HTMLElement {
  const item = document.createElement("li");
  item.className = "row home";
  item.dataset.color = row.color;
  item.dataset.kind = kind;
  const open = document.createElement("button");
  open.type = "button";
  open.className = "open";
  const name = document.createElement("span");
  name.className = "title-text";
  name.textContent = NAMES[kind];
  open.append(element<HTMLTemplateElement>(`#${kind}-sign`).content.cloneNode(true), name);
  open.addEventListener("click", () => {
    status.textContent = "";
    void openList(kind).catch(say);
  });
  item.append(open);
  const card = cardOf({ ...row, kind });
  if (card && card.title !== null) {
    const line = document.createElement("span");
    line.className = "line";
    line.classList.toggle("done", card.done);
    line.textContent = card.title;
    open.append(line);
    if (card.at) {
      const at = document.createElement("span");
      at.className = "due";
      at.textContent = card.at;
      open.append(at);
    }
  }
  open.append(...marksOf(row));
  const count = card ? countOf(openOf(card, row.focus !== null)) : null;
  if (count) open.append(count);
  // An empty row has no line, so its tag is pushed to the right here.
  if (!card || card.title === null) count?.classList.add("alone");
  return item;
}

/** A note in the list: a card in the note's color. */
function rowOf(row: Row): HTMLElement {
  const item = document.createElement("li");
  item.className = "row";
  // The stylesheet knows the colors by name; any other name shows blue.
  item.dataset.color = row.color;
  item.dataset.kind = row.kind;
  if (row.uid === asking) {
    item.append(questionOf(row));
    return item;
  }
  const open = document.createElement("button");
  open.type = "button";
  open.className = "open";
  const meta = document.createElement("span");
  meta.className = "meta";
  // The time comes first, so that it stands at the same place on every card.
  const time = document.createElement("span");
  time.textContent = when(row.updatedAt, new Date());
  const [dot, badge] = [marksOf({ ...row, unsent: false }), marksOf({ ...row, open: false })];
  meta.append(time, ...dot);
  const card = cardOf(row);
  const name = nameOf(row);
  const text = document.createElement("span");
  text.className = name ? "title-text" : "title-text empty";
  text.classList.toggle("done", card?.done === true);
  text.textContent = name || `Empty ${row.kind}`;
  open.append(text, meta);
  if (card?.at) {
    const at = document.createElement("span");
    at.className = "due";
    at.textContent = card.at;
    meta.append(at);
  }
  meta.append(...badge);
  // An older Focus or Reminders that is a card of its own counts as the two rows do.
  const count = card && isList(row.kind) ? countOf(openOf(card, row.focus !== null)) : null;
  if (count) meta.append(count);
  // "Main" says why this card has no delete button.
  if (row.uid === "main") {
    const tag = document.createElement("span");
    tag.className = "tag";
    tag.textContent = "Main";
    tag.title = "Always first in this list. It can't be deleted.";
    meta.append(tag);
  }
  open.addEventListener("click", () => void openNote(row.uid).catch(say));
  item.append(open);
  if (row.uid !== "main") {
    const remove = document.createElement("button");
    remove.type = "button";
    remove.className = "remove";
    remove.title = "Delete";
    remove.setAttribute("aria-label", "Delete");
    remove.append(trashIcon.content.cloneNode(true));
    remove.addEventListener("click", () => void wantRemove(row.uid));
    item.append(remove);
  }
  return item;
}

/** Shows the question on one card, or takes it away. */
async function ask(uid: string | null): Promise<void> {
  asking = uid;
  await showList();
  // Enter should not delete.
  rows.querySelector<HTMLButtonElement>(".ask .no")?.focus();
}

/**
 * The bin of a card: an empty note goes at once, any other asks first. The list is read
 * again, as the note may have been typed in since its card was drawn.
 */
async function wantRemove(uid: string): Promise<void> {
  let row: Row | undefined;
  try {
    row = (await listNotes()).notes.find((one) => one.uid === uid);
  } catch (error) {
    say(error);
    return;
  }
  await (row?.blank ? remove_(row) : ask(uid));
}

/** A note with a window sends its own unsent text first. */
async function remove_(row: Row): Promise<void> {
  status.textContent = "";
  await ask(null);
  try {
    status.textContent = deleteProblem(await deleteNote(row.uid)) ?? "";
  } catch (error) {
    say(error);
  }
  await showList();
}

async function showList(): Promise<void> {
  let desk: Desk;
  try {
    desk = await listNotes();
  } catch (error) {
    say(error);
    return;
  }
  lists.replaceChildren(listRow("focus", desk.focus), listRow("reminder", desk.reminders));
  rows.replaceChildren(...desk.notes.map(rowOf));
  empty.hidden = desk.notes.length > 0;
  notesLabel.hidden = desk.notes.length === 0;
  add.disabled = desk.full;
  add.title = desk.full ? "20 notes already" : "New note";
}

add.addEventListener("click", () => {
  status.textContent = "";
  void newNote().catch(say);
});
// ---- Capture the screen ----

const captureButton = element<HTMLButtonElement>("#capture");
const captureSettings = element<HTMLButtonElement>("#capture-settings");

const onMac = /Mac/i.test(navigator.userAgent);
captureButton.title = captureTitle(onMac);
captureButton.setAttribute("aria-label", captureTitle(onMac));
captureButton.setAttribute("aria-keyshortcuts", onMac ? "Control+Meta+S" : "Control+Shift+S");

/** The message goes where the page being looked at has a line for it. */
const tellCapture = (text: string) => {
  (page.hidden ? status : message).textContent = text;
};

/** `hide`: My desk steps aside; in Settings it stays, so that Settings is what is photographed. */
function capture(hide: boolean): void {
  if (captureButton.disabled) return;
  tellCapture("");
  captureSettings.hidden = true;
  captureButton.disabled = true;
  void startCapture(hide)
    .then((answer) => {
      const note = captureNote(answer);
      if (!note) return;
      tellCapture(note.text);
      captureSettings.hidden = !note.settings || !page.hidden;
    })
    .catch((error: unknown) => tellCapture(error instanceof Error ? error.message : String(error)))
    .finally(() => {
      captureButton.disabled = false;
    });
}

captureButton.addEventListener("click", () => capture(true));

// ---- Record the screen ----

const recordButton = element<HTMLButtonElement>("#record-screen");

recordButton.title = recordTitle(onMac);
recordButton.setAttribute("aria-label", recordTitle(onMac));
recordButton.setAttribute("aria-keyshortcuts", onMac ? "Control+Meta+R" : "Control+Shift+R");

/** Opens the frame; My desk steps aside until the frame closes (spec 19.1). */
function record(): void {
  if (recordButton.disabled) return;
  tellCapture("");
  captureSettings.hidden = true;
  recordButton.disabled = true;
  void recOpen()
    .then((answer) => {
      const note = captureNote(answer);
      if (!note) return;
      tellCapture(note.text);
      captureSettings.hidden = !note.settings || !page.hidden;
    })
    .catch((error: unknown) => tellCapture(error instanceof Error ? error.message : String(error)))
    .finally(() => {
      recordButton.disabled = false;
    });
}

recordButton.addEventListener("click", record);
captureSettings.addEventListener("click", () => void openCaptureSettings().catch(say));

// ---- A picture or a recording was saved: its file, opened or shown (functional spec 15.2, 19.5a) ----

const savedLine = element("#saved-line");
const savedName = element("#saved-name");
/** How long the line stays. */
const SAVED_MS = 15000;
let savedTimer: number | undefined;

function sayFile(text: string): void {
  savedName.textContent = text;
}

void getCurrentWindow().listen<string>("file-saved", (event) => {
  sayFile(`Saved ${event.payload}`);
  savedLine.hidden = false;
  element("#saved-open").hidden = false;
  element("#saved-show").hidden = false;
  window.clearTimeout(savedTimer);
  savedTimer = window.setTimeout(() => (savedLine.hidden = true), SAVED_MS);
});

/** Rust's own sentence when it has one (the file is not there any more), in place of the links. */
const fileTrouble = (fallback: string) => (error: unknown) => {
  sayFile(typeof error === "string" && error ? error : fallback);
  element("#saved-open").hidden = true;
  element("#saved-show").hidden = true;
};

element("#saved-open").addEventListener("click", () => {
  void savedOpen().catch(fileTrouble("Couldn't open it"));
});
element("#saved-show").addEventListener("click", () => {
  void savedShow().catch(fileTrouble("Couldn't show it"));
});

// ---- A newer version is out (functional spec 20) ----

showUpdateLine(element("#update-line"), element("#update-text"), element("#update-get"), element("#update-close"));

// ---- Clipboard history ----

/** Opens the list of copied texts beside the pointer (functional spec 18.11); it says so when the history is off. */
element<HTMLButtonElement>("#clip-open").addEventListener("click", () => {
  tellCapture("");
  void clipOpen().catch((error: unknown) => tellCapture(error instanceof Error ? error.message : String(error)));
});

// ---- Settings ----

type Health = "none" | "ok" | "offline" | "signed-out" | "locked";
let health: Health = "none";
let saveAddress: string | null = null;
let connecting = false;
/** The address the owner was warned about; a second Connect goes ahead. */
let warned: string | null = null;
/** Whether the fields of the connection show. */
let unfolded = false;

const HEALTH: Record<Health, string> = {
  none: "Not connected",
  ok: "Connected",
  offline: "Can't reach the server",
  "signed-out": "Signed out",
  locked: "Locked for now",
};

/** What the last answer about the list shows of the connection. */
function healthOf(status: number): Health {
  if (status === 200 || status === 304) return "ok";
  if (status === 401) return "signed-out";
  if (status === 429) return "locked";
  return "offline";
}

function refresh(): void {
  const text = HEALTH[saveAddress === null ? "none" : health];
  if (state.textContent !== text) state.textContent = text;
  state.dataset.state = saveAddress === null ? "none" : health;
  saved.hidden = saveAddress === null;
  // The backups are on the server, so they need a connection.
  backups.disabled = saveAddress === null;
  token.placeholder = saveAddress === null ? "Paste your token" : "Paste a new token to change it";
  showConnection();
}

/**
 * The fields are folded away while there is nothing to type in them. Without a token that
 * works they show, and they stay until Settings is left: a later answer does not fold them
 * under the owner's hands.
 */
function showConnection(): void {
  const needed = saveAddress === null || health === "signed-out";
  if (needed) unfolded = true;
  form.hidden = !unfolded;
  toggle.disabled = needed || connecting;
  toggle.setAttribute("aria-expanded", String(unfolded));
  heading.classList.toggle("folds", !toggle.disabled);
}

function renderForm(): void {
  connectButton.disabled = connecting || token.value.trim() === "";
  back.disabled = connecting;
  showConnection();
}

const sayFocus = (error: unknown) => {
  focusMessage.textContent = error instanceof Error ? error.message : String(error);
};

/** Shows the settings of Focus as Rust has them. */
async function showFocusSettings(): Promise<void> {
  const chosen = await focusSettings();
  minutesBox.value = String(chosen.minutes);
  charsBox.value = String(chosen.chars);
}

function chooseFocus(): void {
  focusMessage.textContent = "";
  const chosen = {
    minutes: Number(minutesBox.value),
    chars: Number(charsBox.value),
  };
  void setFocusSettings(chosen).catch((error: unknown) => {
    sayFocus(error);
    return showFocusSettings().catch(sayFocus);
  });
}

function openSettings(): void {
  if (page.hidden) {
    address.value = saveAddress ?? DEFAULT_ADDRESS;
    message.textContent = "";
    focusMessage.textContent = "";
    backupsMessage.textContent = "";
    unfolded = false;
    clipUnfolded = false;
    void showFocusSettings().catch(sayFocus);
    void remindersFront().then(
      (on) => (frontBox.checked = on),
      () => {},
    );
    void clipState().then((state) => {
      clipSection.hidden = !state.available;
      clipBox.checked = state.on;
      showClip(state.on);
      clipKey.textContent = state.hotkey;
      clipPaste.checked = state.paste;
      showFavorites(state.favorites);
    }, () => {});
    void autostart.isEnabled().then((on) => {
      autostartBox.checked = on;
    }, (error: unknown) => {
      optionsMessage.textContent = error instanceof Error ? error.message : String(error);
    });
  }
  listPage.hidden = true;
  page.hidden = false;
  back.hidden = false;
  deskBar.hidden = true;
  gear.hidden = true;
  // Capture belongs to the list of notes, not to the settings.
  title.textContent = "Settings";
  refresh();
  renderForm();
  if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
  // At the bottom of the page, fields that are asked for could be out of sight.
  if (unfolded) form.scrollIntoView({ block: "nearest" });
}

function closeSettings(): void {
  if (connecting) return;
  token.value = "";
  warned = null;
  page.hidden = true;
  listPage.hidden = false;
  back.hidden = true;
  deskBar.hidden = false;
  gear.hidden = false;
  title.textContent = "My desk";
  void showList();
}

/** Resolves to null on success, or to what to tell the owner. */
async function connectTo(url: string, secret: string): Promise<string | null> {
  let result: ApiResult;
  try {
    result = await connect(url, secret);
  } catch (error) {
    return error instanceof Error ? error.message : String(error);
  }
  const list = result.body?.notes;
  if (result.status !== 200 || !Array.isArray(list)) return problem(result);
  saveAddress = await connection().catch(() => null);
  health = "ok";
  return null;
}

token.addEventListener("input", renderForm);
form.addEventListener("submit", (event) => {
  event.preventDefault();
  if (connectButton.disabled) return;
  void (async () => {
    if (warned !== address.value && (await wouldSetAside(address.value).catch(() => false))) {
      warned = address.value;
      message.textContent =
        "The unsent text on this computer will be set aside in a file. Press Connect again to go on.";
      return;
    }
    connecting = true;
    renderForm();
    message.textContent = "Connecting…";
    const problemText = await connectTo(address.value, token.value);
    connecting = false;
    renderForm();
    message.textContent = problemText ?? "";
    if (problemText === null) closeSettings();
  })();
});

frontBox.addEventListener("change", () => {
  const wanted = frontBox.checked;
  void setRemindersFront(wanted).catch(() => (frontBox.checked = !wanted));
});

autostartBox.addEventListener("change", () => {
  const wanted = autostartBox.checked;
  optionsMessage.textContent = "";
  const done = wanted ? autostart.enable() : autostart.disable();
  void done.catch((error: unknown) => {
    autostartBox.checked = !wanted;
    optionsMessage.textContent = error instanceof Error ? error.message : String(error);
  });
});

/** Whether the clipboard history rows show (the section is folded until it is opened). */
let clipUnfolded = false;

/** Shows the section as folded or open; the hotkey and paste rows show while it is on. */
function showClip(on: boolean): void {
  clipBody.hidden = !clipUnfolded;
  clipToggle.setAttribute("aria-expanded", String(clipUnfolded));
  clipMore.hidden = !on;
}

// The whole heading line folds and unfolds, as the Andy connection's does; its switch does not.
clipHeading.addEventListener("click", (event) => {
  if (event.target === clipBox) return;
  clipUnfolded = !clipUnfolded;
  showClip(clipBox.checked);
  if (clipUnfolded) clipBody.scrollIntoView({ block: "nearest" });
});

const clipFail = (error: unknown, fallback: string): void => {
  optionsMessage.textContent = typeof error === "string" ? error : fallback;
};

clipBox.addEventListener("change", () => {
  const wanted = clipBox.checked;
  optionsMessage.textContent = "";
  void clipSwitch(wanted).then(
    () => {
      // Switched on: its rows open, so that the hotkey is seen. Off: they fold away again.
      clipUnfolded = wanted;
      showClip(wanted);
      if (wanted) clipBody.scrollIntoView({ block: "nearest" });
      // The hotkey shown is the one in use.
      if (wanted) void clipState().then((state) => (clipKey.textContent = state.hotkey), () => {});
    },
    (error: unknown) => {
      clipBox.checked = !wanted;
      clipFail(error, "Clipboard history could not be switched.");
    },
  );
});

/** The Favorites row: how many are saved, and a button to forget them (it asks first). */
let favAsk = 0;
function showFavorites(count: number): void {
  window.clearTimeout(favAsk);
  favClear.disabled = count === 0;
  favClear.dataset.count = String(count);
  favClear.classList.remove("choosing");
  favClear.textContent = count === 0 ? "None saved" : `Clear ${count} saved`;
}

favClear.addEventListener("click", () => {
  const count = Number(favClear.dataset.count ?? "0");
  if (!favClear.classList.contains("choosing")) {
    favClear.classList.add("choosing");
    favClear.textContent = "Click to confirm";
    favAsk = window.setTimeout(() => showFavorites(count), 4000);
    return;
  }
  window.clearTimeout(favAsk);
  void clipFavoritesClear().then(
    () => showFavorites(0),
    (error: unknown) => {
      showFavorites(count);
      clipFail(error, "The favorites could not be cleared.");
    },
  );
});

clipPaste.addEventListener("change", () => {
  void clipSetPaste(clipPaste.checked).catch((error: unknown) => clipFail(error, "That could not be kept."));
});

// The hotkey is chosen by pressing it: click, press the keys, Esc to leave it as it is.
let choosing: ((event: KeyboardEvent) => void) | null = null;
/** What the button said before the choice began. */
let previous = "";

function stopChoosing(shown: string): void {
  if (choosing) document.removeEventListener("keydown", choosing, true);
  choosing = null;
  clipKey.textContent = shown;
  clipKey.classList.remove("choosing");
}

clipKey.addEventListener("click", () => {
  if (choosing) return;
  previous = clipKey.textContent ?? "";
  optionsMessage.textContent = "";
  clipKey.textContent = "Press the keys…";
  clipKey.classList.add("choosing");
  choosing = (event: KeyboardEvent) => {
    event.preventDefault();
    event.stopPropagation();
    if (event.key === "Escape") return stopChoosing(previous);
    const chosen = chooseHotkey(event);
    if (chosen.kind === "waiting") return;
    if (chosen.kind === "refused") {
      optionsMessage.textContent = `Press Ctrl, Alt or ${onMac ? "Cmd" : "Win"} with a letter, a digit or F1 to F12.`;
      return;
    }
    stopChoosing(previous);
    void clipSetHotkey(chosen.hotkey).then(
      (label) => {
        clipKey.textContent = label;
      },
      (error: unknown) => clipFail(error, "That hotkey could not be used."),
    );
  };
  document.addEventListener("keydown", choosing, true);
});
// Leaving the button leaves the choice.
clipKey.addEventListener("blur", () => {
  if (choosing) stopChoosing(previous);
});

for (const box of [minutesBox, charsBox]) box.addEventListener("change", chooseFocus);

// The whole heading line folds and unfolds; the button in it is for the keyboard.
heading.addEventListener("click", () => {
  if (toggle.disabled) return;
  unfolded = !unfolded;
  showConnection();
  if (unfolded) form.scrollIntoView({ block: "nearest" });
});
gear.addEventListener("click", openSettings);
back.addEventListener("click", closeSettings);
element("#hide").addEventListener("click", () => void window_.close());
backups.addEventListener("click", () => {
  void openWeb().catch((error: unknown) => {
    backupsMessage.textContent = error instanceof Error ? error.message : String(error);
  });
});
element("#releases").addEventListener("click", () => void openReleases().catch(() => {}));
window.addEventListener("keydown", (event) => {
  // The capture key does what the camera does, also in Settings (which is then in the picture),
  // but not while the question about deleting a note is open.
  if (isCaptureKey(event, onMac)) {
    event.preventDefault();
    if (asking === null) capture(Boolean(page.hidden));
    return;
  }
  // The record key does what the film button does: in My desk, where the button is, not in Settings.
  if (isRecordKey(event, onMac)) {
    event.preventDefault();
    if (page.hidden && asking === null) record();
    return;
  }
  if (event.key !== "Escape" || event.isComposing) return;
  if (!page.hidden) closeSettings();
  else if (asking !== null) void ask(null);
});

void appVersion()
  .then((version) => {
    element("#version").textContent = `Version ${version}`;
  })
  .catch(() => {});

async function start(): Promise<void> {
  await onList((round) => {
    health = healthOf(round.status);
    refresh();
    void showList();
  });
  await onListChangedLocally(() => void showList());
  // A reminder's time on a card is said from now: it is said again as the minutes pass.
  const eachMinute = () => {
    window.setTimeout(() => {
      void showList();
      eachMinute();
    }, untilNextMinute(Date.now()));
  };
  eachMinute();
  // The cards first: the next line waits while macOS asks about the keychain.
  await showList();
  saveAddress = await connection().catch(() => null);
  // Settings may have been opened while that was waiting.
  if (!page.hidden && saveAddress !== null) address.value = saveAddress;
  refresh();
  // The state of the connection is what the list's last answer said: ask for one now.
  if (saveAddress !== null) void refreshList().catch(() => {});
  if (saveAddress === null) openSettings();
}

start().catch(say);
