import { getCurrentWindow } from "@tauri-apps/api/window";

import {
  appVersion,
  colorServer,
  desktop,
  files,
  onOpenSettings,
  onPinned,
  onQuitRequested,
  openReleases,
  openWeb,
  paintWindow,
  quitApp,
  server,
} from "./api";
import { colorPicker } from "./color";
import { ColorSync } from "./colorsync";
import { element } from "./dom";
import { listKeys } from "./editor";
import { options } from "./options";
import { PreferenceStore } from "./preferences";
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
    status.classList.toggle("link", session.noticeShown);
    settings.changed();
  },
});

const preferences = new PreferenceStore(files);
const extras = options(preferences, desktop);
const colors = colorPicker(
  preferences,
  paintWindow,
  () => editor.focus(),
  (color) => void colorSync.pick(color),
);
const colorSync = new ColorSync(preferences, colorServer, {
  connected: () => session.connected,
  changed: () => colors.show(),
});
const settings = settingsPage(
  session,
  () => {
    colors.close();
    extras.opened();
  },
  () => editor.focus(),
  () => colorSync.resume(),
);

editor.addEventListener("input", () => session.edit());
listKeys(editor);
editor.addEventListener("compositionstart", () => {
  composing = true;
});
editor.addEventListener("compositionend", () => {
  composing = false;
});
status.addEventListener("click", () => {
  const backup = session.dismissNotice();
  if (backup !== null) void openWeb(backup).catch(() => {});
});
element("#releases").addEventListener("click", () => void openReleases().catch(() => {}));
element("#open-settings").addEventListener("click", () => settings.open());

// Closing is how the window is hidden: the Rust side cancels the close and hides it.
element("#hide").addEventListener("click", () => {
  session.push();
  void getCurrentWindow().close();
});

window.addEventListener("focus", () => {
  if (!element("#note-page").hidden) editor.focus();
  session.wake();
  void colorSync.tick();
});
// Leaving the window sends what was typed; this also covers hiding it from the tray or keys.
window.addEventListener("blur", () => session.push());
window.addEventListener("online", () => session.wake());

// Left empty if it cannot be read: nothing depends on it.
void appVersion()
  .then((version) => {
    element("#version").textContent = `Version ${version}`;
  })
  .catch(() => {});

async function start(): Promise<void> {
  // First, so that Quit does not have to wait for the timeout even if loading fails.
  await onQuitRequested(() => {
    void session.quit().finally(quitApp);
  });
  await onOpenSettings(() => settings.open());
  await onPinned((pinned) => extras.pinned(pinned));
  // Before the note is shown, so that its size does not jump.
  await extras.start();
  colors.show();
  const firstRun = await session.start();
  colorSync.start();
  if (firstRun) settings.open();
  else editor.focus();
}

start().catch(() => {
  status.textContent = "The app did not start properly. Quit it and start it again.";
});
