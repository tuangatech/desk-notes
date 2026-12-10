import { getCurrentWindow } from "@tauri-apps/api/window";

import { files, onOpenSettings, onQuitRequested, quitApp, server } from "./api";
import { element } from "./dom";
import { Session } from "./session";
import { settingsPage } from "./settings";

const editor = element<HTMLTextAreaElement>("#note");
const status = element("#status");

const session = new Session(files, server, {
  text: () => editor.value,
  show: (text) => {
    editor.value = text;
  },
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
element("#open-settings").addEventListener("click", () => settings.toggle());

// Closing is how the window is hidden: the Rust side cancels the close and hides it.
element("#hide").addEventListener("click", () => {
  void getCurrentWindow().close();
});

window.addEventListener("focus", () => {
  if (!element("#note-page").hidden) editor.focus();
  void session.refresh();
});

async function start(): Promise<void> {
  // First, so that Quit does not have to wait for the timeout even if loading fails.
  await onQuitRequested(() => {
    void session.flush().finally(quitApp);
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
