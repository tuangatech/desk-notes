// A note window: one note, its header, and its sync engine.

import { getCurrentWindow } from "@tauri-apps/api/window";

import {
  files,
  flushed,
  focusSettings,
  newNote,
  noteDeleted,
  noteState,
  noteUid,
  onClocks,
  onClosing,
  onConnectionChanged,
  onDeleteRequest,
  onFlush,
  onFocusSettings,
  onFontSize,
  onList,
  onNoteState,
  onOpened,
  openAllNotes,
  openWeb,
  readClocks,
  releaseNote,
  restoreSize,
  server,
  setColor,
  setFontSize,
  setPinned,
  start as startOptions,
  writeClocks,
  bringForward,
} from "./api";
import { checkboxes, textareaBoxes } from "./checkbox";
import { colorPicker } from "./color";
import { element } from "./dom";
import { listKeys, type TextBox } from "./editor";
import { focusView, type Kind } from "./focus";
import { noteEditor } from "./note-editor";
import { options } from "./options";
import { isColor } from "./preferences";
import { movedCursor } from "./reply";
import { restoreOnDoubleClick } from "./restore";
import { Session } from "./session";
import { isRoutine } from "./sync";

// A Note is typed in CodeMirror, which gives its first line a heading; a Focus in a textarea.
const plain = element<HTMLTextAreaElement>("#note");
const richHost = element("#rich");
const rich = noteEditor(richHost, element<HTMLStyleElement>("#editor-style").nonce ?? "");
/** The box in use, which holds the note. */
let editor: TextBox = startOptions().kind === "focus" ? plain : rich.box;
richHost.hidden = editor !== rich.box;
const status = element("#status");
const window_ = getCurrentWindow();
restoreOnDoubleClick(element("header"), restoreSize);
const uid = noteUid();
let composing = false;
/** The note was put away: its window goes as soon as nothing is unsent. */
let closing = false;
/** Said in place of the status for a few seconds, such as "20 notes already". */
let flash: string | null = null;
let flashTimer: ReturnType<typeof setTimeout> | undefined;

/** Puts text from elsewhere in the editor without moving the cursor away from where it was. */
function showText(text: string): void {
  const { value, selectionStart, selectionEnd, scrollTop } = editor;
  editor.value = text;
  editor.setSelectionRange(
    movedCursor(value, text, selectionStart),
    movedCursor(value, text, selectionEnd),
  );
  editor.scrollTop = scrollTop;
  focus.textSet();
  titled();
}

/** The window's name, in the taskbar and Alt+Tab, is the note's first line. */
function titled(): void {
  const first = editor.value.split("\n").find((line) => line.trim() !== "");
  const none = focus.isFocus ? "New focus" : "New note";
  void window_.setTitle(first ? first.trim().slice(0, 60) : none).catch(() => {});
}

/** `quiet` lets a Focus leave the line out while nothing is wrong. */
function showStatus(text: string): void {
  status.textContent = text;
  status.classList.toggle("quiet", isRoutine(text));
}

function say(message: unknown): void {
  flash = message instanceof Error ? message.message : String(message);
  clearTimeout(flashTimer);
  flashTimer = setTimeout(() => {
    flash = null;
    showStatus(lastStatus);
  }, 4_000);
  showStatus(flash);
}

let lastStatus = "";

const session = new Session(
  files,
  server,
  {
    text: () => editor.value,
    show: showText,
    composing: () => composing,
    setEditable: (editable) => {
      const changed = editor.readOnly === editable;
      for (const box of [plain, rich.box]) {
        box.readOnly = !editable;
        box.placeholder = editable ? "Type your note" : "";
      }
      if (changed) focus.editableChanged();
    },
    status: (message) => {
      lastStatus = message;
      showStatus(flash ?? message);
      status.classList.toggle("link", session.noticeShown);
      // A note put away goes once it has nothing left to send.
      if (closing && session.settled) void releaseNote().catch(() => {});
    },
    gone: () => void noteDeleted().catch(() => {}),
  },
  { uid, isNew: startOptions().isNew },
);

const extras = options({ setPinned, setFontSize }, say);
const colors = colorPicker(
  (color) => void setColor(color).catch(say),
  () => editor.focus(),
);

// Before the listener that saves: what a Focus cuts off is not saved.
const focus = focusView(
  plain,
  colors.isOpen,
  (clocks) => void writeClocks(clocks).catch(say),
  uid,
  () => void bringForward().catch(() => {}),
);
const deleteRow = element("#delete-row");
const confirmRow = element("#confirm-row");
if (uid === "main") deleteRow.hidden = true;

/** Deletes this note: the unsent text goes first, and nothing is deleted if that fails. */
async function deleteThisNote(): Promise<void> {
  const problem = await session.remove();
  if (problem !== null) {
    say(problem);
    return;
  }
  await noteDeleted();
}

for (const box of [plain, rich.box]) {
  box.addEventListener("input", () => {
    session.edit();
    titled();
  });
  listKeys(box);
  box.addEventListener("compositionstart", () => {
    composing = true;
  });
  box.addEventListener("compositionend", () => {
    composing = false;
  });
}
checkboxes(plain, textareaBoxes(plain), plain);
checkboxes(rich.box, rich.boxAt, rich.surface);
status.addEventListener("click", () => {
  const backup = session.dismissNotice();
  if (backup !== null) void openWeb(backup).catch(() => {});
});

element("#new-note").addEventListener("click", () => void newNote().catch(say));
element("#all-notes").addEventListener("click", () => {
  colors.close();
  void openAllNotes().catch(say);
});
deleteRow.addEventListener("click", () => {
  // Nothing to lose, so no question.
  if (session.isEmpty) {
    colors.close();
    void deleteThisNote().catch(say);
    return;
  }
  deleteRow.hidden = true;
  confirmRow.hidden = false;
});
element("#keep").addEventListener("click", () => {
  confirmRow.hidden = true;
  deleteRow.hidden = uid === "main";
});
element("#delete-yes").addEventListener("click", () => {
  confirmRow.hidden = true;
  deleteRow.hidden = uid === "main";
  colors.close();
  void deleteThisNote().catch(say);
});

// Closing is how the note is put away: Rust hides the window and destroys it later.
const close = () => {
  session.push();
  void window_.close();
};
element("#hide").addEventListener("click", close);

window.addEventListener("keydown", (event) => {
  if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return;
  if (event.key === "n") {
    event.preventDefault();
    void newNote().catch(say);
  } else if (event.key === "w") {
    event.preventDefault();
    close();
  }
});

window.addEventListener("focus", () => {
  document.body.classList.add("focused");
  editor.focus();
  session.wake();
});
// Leaving the window sends what was typed; this also covers hiding it from the tray or keys.
window.addEventListener("blur", () => {
  document.body.classList.remove("focused");
  session.push();
});
window.addEventListener("online", () => session.wake());

function show(view: { kind: Kind; color: string; pinned: boolean; font_size: number }): void {
  const next: TextBox = view.kind === "focus" ? plain : rich.box;
  if (next !== editor) {
    next.value = editor.value;
    editor = next;
  }
  richHost.hidden = editor !== rich.box;
  focus.show(view.kind);
  extras.show(view);
  rich.measure();
  colors.show(isColor(view.color) ? view.color : "blue");
}

async function start(): Promise<void> {
  // First, so that Quit does not have to wait for the timeout even if loading fails.
  await onFlush(() => {
    void session.quit().finally(() => void flushed());
  });
  await onNoteState(show);
  await onFontSize((size) => {
    extras.size(size);
    rich.measure();
  });
  await onList((round) => session.listed(round));
  await onClocks((clocks) => focus.clocks(clocks));
  await onFocusSettings((chosen) => focus.settings(chosen));
  await onConnectionChanged(() => void session.reconnected());
  await onDeleteRequest(() => void deleteThisNote().catch(say));
  await onOpened(() => {
    closing = false;
    editor.focus();
  });
  await onClosing(() => {
    closing = true;
    if (session.isBlankNew) {
      // Nothing was typed in a note made here: it is thrown away.
      void noteDeleted().catch(() => {});
      return;
    }
    session.push();
    if (session.settled) void releaseNote().catch(() => {});
  });
  // Before the note is shown, so that its size does not jump.
  await noteState().then(show, say);
  await focusSettings().then(focus.settings, say);
  await readClocks().then(focus.clocks, say);
  await session.start();
  focus.loaded();
  titled();
  // A new, empty Focus is there to be written.
  if (startOptions().isNew || session.isBlankNew) focus.edit();
  editor.focus();
}

start().catch(() => {
  showStatus("The app did not start properly. Quit it and start it again.");
});
