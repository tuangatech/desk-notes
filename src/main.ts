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
  deleteOffered,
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
  startCapture,
  writeClocks,
  bringForward,
} from "./api";
import { isCaptureKey } from "./capture-key";
import { captureNote } from "./capture-reply";
import { checkboxes, textareaBoxes } from "./checkbox";
import { colorPicker } from "./color";
import { element } from "./dom";
import { listKeys, type TextBox } from "./editor";
import { focusTasks } from "./focus";
import { isList, type Kind, NEW_NAMES } from "./kind";
import { listView } from "./list-view";
import { noteEditor } from "./note-editor";
import { options } from "./options";
import { isColor } from "./preferences";
import { reminderItems } from "./reminder-view";
import { movedCursor } from "./reply";
import { installEdgeGrips } from "./edge-grips";
import { restoreOnDoubleClick } from "./restore";
import { Session } from "./session";
import { isRoutine } from "./sync";

// A Note is typed in CodeMirror, which gives its first line a heading; a list in a textarea.
const plain = element<HTMLTextAreaElement>("#note");
const richHost = element("#rich");
const rich = noteEditor(richHost, element<HTMLStyleElement>("#editor-style").nonce ?? "");
/** The box in use, which holds the note. */
let editor: TextBox = isList(startOptions().kind) ? plain : rich.box;
richHost.hidden = editor !== rich.box;
const status = element("#status");
const window_ = getCurrentWindow();
restoreOnDoubleClick(element("header"), restoreSize);
installEdgeGrips();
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
  list.textSet();
  titled();
}

/** The window's name, in the taskbar and Alt+Tab, is the note's first line. */
function titled(): void {
  const first = editor.value.split("\n").find((line) => line.trim() !== "");
  void window_.setTitle(first ? first.trim().slice(0, 60) : NEW_NAMES[list.kind]).catch(() => {});
}

/** `quiet` lets a list leave the line out while nothing is wrong. */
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
      if (changed) list.editableChanged();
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
const list = listView(plain, colors.isOpen);
const focus = focusTasks(list.host, (clocks) => void writeClocks(clocks).catch(say));
list.use({
  focus: focus.behaviour,
  reminder: reminderItems(
    list.host,
    uid,
    () => void bringForward().catch(() => {}),
    () => session.latest(),
  ),
});
const deleteRow = element("#delete-row");
const confirmRow = element("#confirm-row");
/** The main note, and what stands in the Focus or Reminders row of My desk, are not deleted. */
let deletable = false;

function drawDelete(): void {
  if (!deletable) confirmRow.hidden = true;
  deleteRow.hidden = !deletable || !confirmRow.hidden;
}

async function offerDelete(): Promise<void> {
  deletable = await deleteOffered();
  drawDelete();
}

drawDelete();
element("#colors").addEventListener("click", () => void offerDelete().catch(say));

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
  drawDelete();
});
element("#delete-yes").addEventListener("click", () => {
  confirmRow.hidden = true;
  drawDelete();
  colors.close();
  void deleteThisNote().catch(say);
});

// Closing is how the note is put away: Rust hides the window and destroys it later.
const close = () => {
  session.push();
  void window_.close();
};
element("#hide").addEventListener("click", close);

// The capture keys take the picture of the screen with this window in it (the window stays).
const onMac = /Mac/i.test(navigator.userAgent);
let capturing = false;
window.addEventListener("keydown", (event) => {
  if (!isCaptureKey(event, onMac)) return;
  event.preventDefault();
  if (capturing) return;
  capturing = true;
  void startCapture(false)
    .then((answer) => {
      const note = captureNote(answer);
      if (note) say(note.text);
    })
    .catch(say)
    .finally(() => {
      capturing = false;
    });
});

window.addEventListener("keydown", (event) => {
  if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return;
  if (event.key === "n") {
    event.preventDefault();
    if (isList(list.kind)) list.add();
    else void newNote().catch(say);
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
  const next: TextBox = isList(view.kind) ? plain : rich.box;
  if (next !== editor) {
    next.value = editor.value;
    editor = next;
  }
  richHost.hidden = editor !== rich.box;
  list.show(view.kind);
  extras.show(view);
  rich.measure();
  colors.show(isColor(view.color) ? view.color : "blue");
}

async function start(): Promise<void> {
  // First, so that Quit does not have to wait for the timeout even if loading fails.
  await onFlush(() => {
    list.keepWords();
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
    // Words still in the box of "+ Focus" go into the text first.
    list.keepWords();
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
  await offerDelete().catch(say);
  await focusSettings().then(focus.settings, say);
  await readClocks().then(focus.clocks, say);
  await session.start();
  list.loaded();
  titled();
  editor.focus();
}

start().catch(() => {
  showStatus("The app did not start properly. Quit it and start it again.");
});
