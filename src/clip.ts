// The clipboard history window (functional spec 16, technical design 18). Rust gives it a short
// preview of each text, and picks by number: the text itself never comes to this page.

import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";

import { clipClear, clipClose, clipList, clipPick, clipStar, type ClipRow, type ClipTab } from "./api";
import { element } from "./dom";
import { firstChoice, keyAction } from "./clip-keys";

// The corners follow the system: round on a Mac, smaller on Windows 11 (clip.css).
const windows = /Windows/.test(navigator.userAgent);
if (windows) document.documentElement.dataset.os = "windows";
// The key that stars the chosen row with D: Cmd on a Mac, Ctrl on Windows.
const commandKey = (event: KeyboardEvent): boolean => (windows ? event.ctrlKey : event.metaKey);

const list = element("#rows");
const empty = element("#empty");
const toast = element("#toast");
const clear = element<HTMLButtonElement>("#clear");
const tabButtons: Record<ClipTab, HTMLButtonElement> = {
  history: element<HTMLButtonElement>("#tab-history"),
  favorites: element<HTMLButtonElement>("#tab-favorites"),
};
const NOTHING: Record<ClipTab, string> = {
  history: "Nothing copied yet. Copy some text and it shows here.",
  favorites: "No favorites yet. Click the star on a text to keep it.",
};
const STAR =
  '<svg viewBox="0 0 16 16" aria-hidden="true"><path d="M8 1.6l1.9 4.1 4.5.5-3.3 3.1.9 4.4L8 11.4 4 13.7l.9-4.4L1.6 6.2l4.5-.5z"/></svg>';

let tab: ClipTab = "history";
let rows: ClipRow[] = [];
let selected = 0;
// A pick has been sent: nothing more is.
let done = false;
let toastTimer = 0;

function say(text: string): void {
  toast.textContent = text;
  toast.hidden = false;
  window.clearTimeout(toastTimer);
  toastTimer = window.setTimeout(() => (toast.hidden = true), 2600);
}

function show(): void {
  list.replaceChildren(
    ...rows.map((row, index) => {
      const item = document.createElement("li");
      item.setAttribute("role", "option");
      item.setAttribute("aria-selected", String(index === selected));
      const number = document.createElement("span");
      number.className = tab === "history" && index === 0 ? "number newest" : "number";
      number.textContent = String(index + 1);
      const text = document.createElement("span");
      text.className = "text";
      text.textContent = row.preview;
      const star = document.createElement("button");
      star.type = "button";
      star.className = row.star ? "star on" : "star";
      star.title = row.star ? "Remove from favorites" : "Make a favorite";
      star.setAttribute("aria-pressed", String(row.star));
      star.innerHTML = STAR;
      star.addEventListener("click", (event) => {
        event.stopPropagation();
        toggle(index);
      });
      item.append(number, text, star);
      item.addEventListener("mousemove", () => choose(index));
      item.addEventListener("click", () => pick(index));
      return item;
    }),
  );
  empty.textContent = NOTHING[tab];
  empty.hidden = rows.length > 0;
  clear.hidden = tab !== "history";
  for (const [name, button] of Object.entries(tabButtons)) button.setAttribute("aria-selected", String(name === tab));
}

function choose(index: number): void {
  if (index === selected) return;
  selected = index;
  for (const [at, item] of [...list.children].entries()) {
    item.setAttribute("aria-selected", String(at === selected));
  }
}

function pick(index: number): void {
  const row = rows[index];
  if (!row || done) return;
  done = true;
  void clipPick(row.id, tab).catch(() => {
    done = false;
  });
}

/** Stars or unstars a row; the rows come back as they are now. */
function toggle(index: number): void {
  const row = rows[index];
  if (!row || done) return;
  const shown = tab;
  void clipStar(row.id, shown, !row.star).then(
    (now) => {
      if (tab !== shown) return;
      rows = now;
      selected = Math.min(index, Math.max(rows.length - 1, 0));
      show();
    },
    (error: unknown) => say(typeof error === "string" ? error : "That could not be kept."),
  );
}

/** A short fade-in each time the window is shown. */
function pop(): void {
  document.body.classList.remove("pop");
  void document.body.offsetWidth;
  document.body.classList.add("pop");
}

async function open(next: ClipTab): Promise<void> {
  done = false;
  const now = await clipList(next);
  tab = next;
  rows = now;
  selected = firstChoice(rows.length, tab);
  show();
  list.scrollTop = 0;
}

document.addEventListener("keydown", (event) => {
  const command = commandKey(event);
  // Any other key of the system with a letter is not ours (Cmd+C, Ctrl+C...).
  if (event.altKey || (!command && (event.metaKey || event.ctrlKey))) return;
  const action = keyAction(event.key, selected, rows.length, tab, command);
  if (!action) return;
  event.preventDefault();
  if (action.kind === "move") {
    choose(action.to);
    list.children[action.to]?.scrollIntoView({ block: "nearest" });
  } else if (action.kind === "pick") pick(action.index);
  else if (action.kind === "star") toggle(action.index);
  else if (action.kind === "tab") void open(action.to);
  else void clipClose();
});

for (const [name, button] of Object.entries(tabButtons)) {
  button.addEventListener("click", () => {
    if (name !== tab) void open(name as ClipTab);
  });
}

clear.addEventListener("click", () => {
  void clipClear().then((now) => {
    if (tab !== "history") return;
    rows = now;
    selected = 0;
    show();
  });
});

// Rust says when the window is shown again with a new list: it opens on History.
void getCurrentWebviewWindow().listen("clip-show", () => {
  pop();
  toast.hidden = true;
  void open("history");
});
void open("history");
