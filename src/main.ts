import { getCurrentWindow } from "@tauri-apps/api/window";

import { files, onOpenSettings, onQuitRequested, quitApp, server } from "./api";
import { element } from "./dom";
import { movedCursor } from "./reply";
import { Session } from "./session";
import { settingsPage } from "./settings";

const editor = element<HTMLTextAreaElement>("#note");
const status = element("#status");
let composing = false;

/** Puts text from elsewhere in the editor without moving the cursor away from where it was. */
function showText(text: string): void {
  const { value, selectionStart, selectionEnd, scrollTop } = editor;
  editor.value = text;
  editor.setSelectionRange(
    movedCursor(value, text, selectionStart),
    movedCursor(value, text, selectionEnd),
  );
  editor.scrollTop = scrollTop;
}

const session = new Session(files, server, {
  text: () => editor.value,
  show: showText,
  composing: () => composing,
  setEditable: (editable) => {
    editor.readOnly = !editable;
    editor.placeholder = editable ? "Type your note" : "";
  },
  status: (message) => {
    status.textContent = message;
    status.hidden = message === "";
  },
});
const settings = settingsPage(session, () => editor.focus());

editor.addEventListener("input", () => session.edit());
editor.addEventListener("compositionstart", () => {
  composing = true;
});
editor.addEventListener("compositionend", () => {
  composing = false;
});
status.addEventListener("click", () => session.dismissNotice());
element("#open-settings").addEventListener("click", () => settings.toggle());

// Closing is how the window is hidden: the Rust side cancels the close and hides it.
element("#hide").addEventListener("click", () => {
  session.push();
  void getCurrentWindow().close();
});

window.addEventListener("focus", () => {
  if (!element("#note-page").hidden) editor.focus();
  session.wake();
});
// Leaving the window sends what was typed; this also covers hiding it from the tray or keys.
window.addEventListener("blur", () => session.push());
window.addEventListener("online", () => session.wake());

async function start(): Promise<void> {
  // First, so that Quit does not have to wait for the timeout even if loading fails.
  await onQuitRequested(() => {
    void session.quit().finally(quitApp);
  });
  await onOpenSettings(() => settings.open());
  const firstRun = await session.start();
  if (firstRun) settings.open();
  else editor.focus();
}

start().catch(() => {
  status.textContent = "The app did not start properly. Quit it and start it again.";
  status.hidden = false;
});
