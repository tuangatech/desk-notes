// The All notes window: the list of notes, and the Settings page (start at login and the
// connection to Andy).

import { getCurrentWindow } from "@tauri-apps/api/window";

import {
  appVersion,
  autostart,
  connect,
  connection,
  deleteNote,
  listNotes,
  newNote,
  onList,
  onListChangedLocally,
  onOpenSettings,
  openNote,
  openReleases,
  refreshList,
  type Row,
  wouldSetAside,
} from "./api";
import { element } from "./dom";
import { type ApiResult, problem } from "./reply";

const DEFAULT_ADDRESS = "https://andy-service-production.up.railway.app";
const MAX_NOTES = 20;

const window_ = getCurrentWindow();
const rows = element("#rows");
const empty = element("#empty");
const status = element("#status");
const listPage = element("#list-page");
const page = element("#settings");
const add = element<HTMLButtonElement>("#add");
const back = element<HTMLButtonElement>("#back");
const title = element("#title");
const gear = element("#open-settings");
const form = element<HTMLFormElement>("#connect-form");
const address = element<HTMLInputElement>("#server-url");
const token = element<HTMLInputElement>("#token");
const message = element("#settings-message");
const connectButton = element<HTMLButtonElement>("#connect");
const state = element("#connection-state");
const saved = element("#token-saved");
const autostartBox = element<HTMLInputElement>("#autostart");
const optionsMessage = element("#options-message");

const say = (error: unknown) => {
  status.textContent = error instanceof Error ? error.message : String(error);
};

// ---- The list ----

/** The color class of a row's dot is one of the known names, never taken from the page. */
function dot(color: string): HTMLElement {
  const span = document.createElement("span");
  span.className = "dot";
  span.dataset.color = color;
  return span;
}

function rowOf(row: Row): HTMLElement {
  const item = document.createElement("li");
  item.className = "row";
  const open = document.createElement("button");
  open.type = "button";
  open.className = "open";
  const text = document.createElement("span");
  text.className = row.title ? "title-text" : "title-text empty";
  text.textContent = row.title || "Empty note";
  open.append(dot(row.color), text);
  if (row.unsent) {
    const badge = document.createElement("span");
    badge.className = "badge";
    badge.textContent = "Not saved";
    open.append(badge);
  }
  open.addEventListener("click", () => void openNote(row.uid).catch(say));
  item.append(open);
  if (row.uid !== "main") {
    const remove = document.createElement("button");
    remove.type = "button";
    remove.className = "remove";
    remove.title = "Delete";
    remove.setAttribute("aria-label", "Delete");
    remove.textContent = "×";
    remove.addEventListener("click", () => void remove_(row));
    item.append(remove);
  }
  return item;
}

/** Asks, then deletes. A note with a window sends its own unsent text first. */
async function remove_(row: Row): Promise<void> {
  const name = row.title || "this note";
  if (!window.confirm(`Delete "${name}"? It can be restored on the web page.`)) return;
  status.textContent = "";
  try {
    const result = await deleteNote(row.uid);
    if (result !== 0 && result !== 200) status.textContent = "Can't delete while offline";
  } catch (error) {
    say(error);
  }
}

async function showList(): Promise<void> {
  let all: Row[];
  try {
    all = await listNotes();
  } catch (error) {
    say(error);
    return;
  }
  rows.replaceChildren(...all.map(rowOf));
  empty.hidden = all.length > 0;
  add.disabled = all.length >= MAX_NOTES;
  add.title = add.disabled ? "20 notes already" : "New note";
}

add.addEventListener("click", () => {
  status.textContent = "";
  void newNote().catch(say);
});

// ---- Settings ----

type Health = "none" | "ok" | "offline" | "signed-out" | "locked";
let health: Health = "none";
let saveAddress: string | null = null;
let connecting = false;
/** The address the owner was warned about; a second Connect goes ahead. */
let warned: string | null = null;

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
  token.placeholder = saveAddress === null ? "Paste your token" : "Paste a new token to change it";
}

function renderForm(): void {
  connectButton.disabled = connecting || token.value.trim() === "";
  back.disabled = connecting;
}

function openSettings(): void {
  if (page.hidden) {
    address.value = saveAddress ?? DEFAULT_ADDRESS;
    message.textContent = "";
    void autostart.isEnabled().then((on) => {
      autostartBox.checked = on;
    }, (error: unknown) => {
      optionsMessage.textContent = error instanceof Error ? error.message : String(error);
    });
  }
  listPage.hidden = true;
  page.hidden = false;
  back.hidden = false;
  add.hidden = true;
  gear.hidden = true;
  title.textContent = "Settings";
  renderForm();
  refresh();
  if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
}

function closeSettings(): void {
  if (connecting) return;
  token.value = "";
  warned = null;
  page.hidden = true;
  listPage.hidden = false;
  back.hidden = true;
  add.hidden = false;
  gear.hidden = false;
  title.textContent = "All notes";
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

autostartBox.addEventListener("change", () => {
  const wanted = autostartBox.checked;
  optionsMessage.textContent = "";
  const done = wanted ? autostart.enable() : autostart.disable();
  void done.catch((error: unknown) => {
    autostartBox.checked = !wanted;
    optionsMessage.textContent = error instanceof Error ? error.message : String(error);
  });
});

gear.addEventListener("click", openSettings);
back.addEventListener("click", closeSettings);
element("#hide").addEventListener("click", () => void window_.close());
element("#releases").addEventListener("click", () => void openReleases().catch(() => {}));
window.addEventListener("keydown", (event) => {
  if (event.key === "Escape" && !event.isComposing && !page.hidden) closeSettings();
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
  await onOpenSettings(openSettings);
  saveAddress = await connection().catch(() => null);
  refresh();
  await showList();
  // The state of the connection is what the list's last answer said: ask for one now.
  if (saveAddress !== null) void refreshList().catch(() => {});
  if (new URLSearchParams(window.location.search).has("settings") || saveAddress === null) {
    openSettings();
  }
}

start().catch(say);
