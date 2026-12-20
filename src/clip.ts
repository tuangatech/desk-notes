// The clipboard history window (functional spec 16, technical design 18). Rust gives it a short
// preview of each text, and picks by number: the text itself never comes to this page.

import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";

import { clipClear, clipClose, clipList, clipPick, type ClipRow } from "./api";
import { element } from "./dom";
import { firstChoice, keyAction } from "./clip-keys";

// The corners follow the system: round on a Mac, smaller on Windows 11 (clip.css).
if (/Windows/.test(navigator.userAgent)) document.documentElement.dataset.os = "windows";

const list = element("#rows");
const empty = element("#empty");
const clear = element<HTMLButtonElement>("#clear");

let rows: ClipRow[] = [];
let selected = 0;
// A pick has been sent: nothing more is.
let done = false;

function show(): void {
  list.replaceChildren(
    ...rows.map((row, index) => {
      const item = document.createElement("li");
      item.setAttribute("role", "option");
      item.setAttribute("aria-selected", String(index === selected));
      const number = document.createElement("span");
      number.className = index === 0 ? "number newest" : "number";
      number.textContent = String(index + 1);
      const text = document.createElement("span");
      text.className = "text";
      text.textContent = row.preview;
      item.append(number, text);
      item.addEventListener("mousemove", () => choose(index));
      item.addEventListener("click", () => pick(index));
      return item;
    }),
  );
  empty.hidden = rows.length > 0;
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
  void clipPick(row.id).catch(() => {
    done = false;
  });
}

/** A short fade-in each time the window is shown. */
function pop(): void {
  document.body.classList.remove("pop");
  void document.body.offsetWidth;
  document.body.classList.add("pop");
}

async function refresh(): Promise<void> {
  done = false;
  rows = await clipList();
  selected = firstChoice(rows.length);
  show();
  list.scrollTop = 0;
}

document.addEventListener("keydown", (event) => {
  if (event.metaKey || event.ctrlKey || event.altKey) return;
  const action = keyAction(event.key, selected, rows.length);
  if (!action) return;
  event.preventDefault();
  if (action.kind === "move") {
    choose(action.to);
    list.children[action.to]?.scrollIntoView({ block: "nearest" });
  } else if (action.kind === "pick") pick(action.index);
  else void clipClose();
});

clear.addEventListener("click", () => {
  void clipClear().then((now) => {
    rows = now;
    selected = 0;
    show();
  });
});

// Rust says when the window is shown again with a new list.
void getCurrentWebviewWindow().listen("clip-show", () => {
  pop();
  void refresh();
});
void refresh();
