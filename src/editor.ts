// The list keys: a port of the handler on Andy's `/sticky` page, and ticking a
// checkbox. The rules are in public/sticky-list.js, which index.html loads before this.

/** Replaces the selection through the browser, so that undo still works. */
function replaceSelection(editor: HTMLTextAreaElement, text: string): void {
  const done =
    text === ""
      ? document.execCommand("delete")
      : document.execCommand("insertText", false, text);
  if (!done) {
    editor.setRangeText(text, editor.selectionStart, editor.selectionEnd, "end");
    editor.dispatchEvent(new Event("input", { bubbles: true }));
  }
}

function indent(editor: HTMLTextAreaElement, event: KeyboardEvent): void {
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

function enter(editor: HTMLTextAreaElement, event: KeyboardEvent): void {
  // Shift+Enter, and Enter over a selection, stay a plain newline.
  if (event.shiftKey || editor.selectionStart !== editor.selectionEnd) return;
  const edit = window.StickyList.enterAction(editor.value, editor.selectionStart);
  if (!edit) return;
  event.preventDefault();
  editor.setSelectionRange(edit.from, edit.to);
  replaceSelection(editor, edit.insert);
}

/** Ticks or unticks the checkbox on the line at `pos`, if it has one. The cursor stays put. */
export function tick(editor: HTMLTextAreaElement, pos: number): boolean {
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

export function listKeys(editor: HTMLTextAreaElement): void {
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
