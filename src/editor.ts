// The list keys: a port of the handler on Andy's `/sticky` page, and ticking a
// checkbox. The rules are in public/sticky-list.js, which index.html loads before this.

/** What the app asks of a typing box: a textarea, or a Note's editor (note-editor.ts). */
export type TextBox = {
  value: string;
  readOnly: boolean;
  placeholder: string;
  scrollTop: number;
  readonly selectionStart: number;
  readonly selectionEnd: number;
  readonly selectionDirection: "forward" | "backward" | "none";
  setSelectionRange(from: number, to: number, direction?: "forward" | "backward" | "none"): void;
  focus(): void;
  addEventListener<K extends keyof HTMLElementEventMap>(
    type: K,
    listener: (event: HTMLElementEventMap[K]) => void,
  ): void;
  /** Where the box can replace its selection itself. A textarea asks the browser. */
  replaceSelection?(text: string): void;
};

/** Replaces the selection so that undo still works. */
function replaceSelection(box: TextBox, text: string): void {
  if (box.replaceSelection) return box.replaceSelection(text);
  const editor = box as HTMLTextAreaElement;
  const done =
    text === ""
      ? document.execCommand("delete")
      : document.execCommand("insertText", false, text);
  if (!done) {
    editor.setRangeText(text, editor.selectionStart, editor.selectionEnd, "end");
    editor.dispatchEvent(new Event("input", { bubbles: true }));
  }
}

function indent(editor: TextBox, event: KeyboardEvent): void {
  const { value, selectionStart, selectionEnd } = editor;
  const edit = window.StickyList.indentAction(value, selectionStart, selectionEnd, event.shiftKey);
  // Not on a list line: Tab moves the focus, so the keyboard is never trapped in the note.
  if (!edit) return;
  event.preventDefault();
  if ("unchanged" in edit) return;
  editor.setSelectionRange(edit.from, edit.to);
  replaceSelection(editor, edit.insert);
  editor.setSelectionRange(edit.selStart, edit.selEnd);
}

function enter(editor: TextBox, event: KeyboardEvent): void {
  // Shift+Enter, and Enter over a selection, stay a plain newline.
  if (event.shiftKey || editor.selectionStart !== editor.selectionEnd) return;
  const edit = window.StickyList.enterAction(editor.value, editor.selectionStart);
  if (!edit) return;
  event.preventDefault();
  editor.setSelectionRange(edit.from, edit.to);
  replaceSelection(editor, edit.insert);
}

/** Ticks or unticks the checkbox on the line at `pos`, if it has one. The cursor stays put. */
export function tick(editor: TextBox, pos: number): boolean {
  if (editor.readOnly) return false;
  const edit = window.StickyList.toggleAction(editor.value, pos);
  if (!edit) return false;
  const { selectionStart, selectionEnd, selectionDirection, scrollTop } = editor;
  editor.setSelectionRange(edit.from, edit.to);
  replaceSelection(editor, edit.insert);
  editor.setSelectionRange(selectionStart, selectionEnd, selectionDirection);
  editor.scrollTop = scrollTop;
  return true;
}

export function listKeys(editor: TextBox): void {
  editor.addEventListener("keydown", (event) => {
    // `setRangeText` would change a read-only note.
    if (editor.readOnly) return;
    // Vietnamese Telex and other input methods use these keys while composing.
    if (event.isComposing || event.keyCode === 229) return;
    if (event.altKey) return;
    if (event.ctrlKey || event.metaKey) {
      // Ctrl/Cmd+Enter ticks the box on the cursor's line.
      if (event.key === "Enter" && !event.shiftKey && tick(editor, editor.selectionStart)) {
        event.preventDefault();
      }
      return;
    }
    if (event.key === "Tab") indent(editor, event);
    else if (event.key === "Enter") enter(editor, event);
  });
}
