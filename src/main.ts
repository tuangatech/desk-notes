import { getCurrentWindow } from "@tauri-apps/api/window";

import { files, onQuitRequested, quitApp } from "./api";
import { loadNote, type Note, NoteWriter } from "./buffer";

function element<T extends HTMLElement>(selector: string): T {
  const found = document.querySelector<T>(selector);
  if (!found) throw new Error(`index.html has no ${selector}`);
  return found;
}

const editor = element<HTMLTextAreaElement>("#note");
const status = element("#status");

function showStatus(message: string): void {
  status.textContent = message;
  status.hidden = message === "";
}

const writer = new NoteWriter(files, (saved) => {
  showStatus(saved ? "" : "Not saved on this computer, retrying…");
});

function edit(note: Note): void {
  note.text = editor.value;
  note.dirty = true;
  void writer.save(note);
}

async function start(): Promise<void> {
  // First, so that Quit does not have to wait for the timeout even if loading fails.
  await onQuitRequested(() => {
    void writer.flush().finally(quitApp);
  });

  const { note, damaged } = await loadNote(files);
  editor.value = note.text;
  editor.addEventListener("input", () => edit(note));
  // Read only until now, so nothing typed can replace a copy that is still being read.
  editor.readOnly = false;
  editor.placeholder = "Type your note";
  editor.focus();
  if (damaged) showStatus("Local copy was damaged and set aside");
}

// Closing is how the window is hidden: the Rust side cancels the close and hides it.
element("#hide").addEventListener("click", () => {
  void getCurrentWindow().close();
});

window.addEventListener("focus", () => editor.focus());

start().catch(() => showStatus("Can't read the local copy"));
