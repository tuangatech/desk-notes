// Ticking with the pointer: a click on a "[ ]" in the note.

import { type TextBox, tick } from "./editor";

/** A box is the three characters "[ ]" or "[x]". */
const BOX_LENGTH = 3;
/** A press that moves further than this is a selection, not a click. */
const CLICK_SLOP = 4;

type Press = {
  at: number;
  x: number;
  y: number;
  text: string;
  selection: [number, number, "forward" | "backward" | "none"];
};

/** A textarea cannot say what is under the pointer, so a hidden copy of its text shows it. */
export function textareaBoxes(editor: HTMLTextAreaElement): (event: MouseEvent) => number | null {
  const copy = document.createElement("div");
  copy.className = "note-copy";
  editor.after(copy);
  const range = document.createRange();
  /** What the copy was last laid out for. */
  let laidOut = "";
  let starts: number[] = [];

  /** Fills the copy again when the text, the width or the text size has changed. */
  function layOut(): void {
    const key = `${editor.clientWidth} ${getComputedStyle(editor).fontSize} ${editor.value}`;
    if (key === laidOut) return;
    laidOut = key;
    starts = window.StickyList.boxes(editor.value);
    copy.style.width = `${editor.clientWidth}px`;
    copy.textContent = starts.length === 0 ? "" : editor.value;
  }

  /** Where the box at `at` is drawn, measured from the top left of the copy's text. */
  function rects(at: number): DOMRect[] {
    const origin = copy.getBoundingClientRect();
    range.setStart(copy.firstChild as Text, at);
    range.setEnd(copy.firstChild as Text, at + BOX_LENGTH);
    return [...range.getClientRects()].map(
      (r) => new DOMRect(r.x - origin.x, r.y - origin.y, r.width, r.height),
    );
  }

  return (event) => {
    if (editor.readOnly) return null;
    layOut();
    const bounds = editor.getBoundingClientRect();
    const x = event.clientX - bounds.x - editor.clientLeft + editor.scrollLeft;
    const y = event.clientY - bounds.y - editor.clientTop + editor.scrollTop;
    // The boxes run down the note in order, so only a few need measuring.
    let low = 0;
    let high = starts.length - 1;
    while (low <= high) {
      const middle = (low + high) >> 1;
      const drawn = rects(starts[middle]);
      if (y < drawn[0].top) high = middle - 1;
      else if (y >= drawn[drawn.length - 1].bottom) low = middle + 1;
      else {
        const under = (r: DOMRect) => x >= r.left && x < r.right && y >= r.top && y < r.bottom;
        return drawn.some(under) ? starts[middle] : null;
      }
    }
    return null;
  };
}

export function checkboxes(
  editor: TextBox,
  /** The position of the box under the pointer, or null. */
  boxAt: (event: MouseEvent) => number | null,
  /** What the pointer is over, to show a hand on a box. */
  surface: HTMLElement,
): void {
  let press: Press | null = null;

  editor.addEventListener("mousedown", (event) => {
    press = null;
    if (event.button !== 0 || event.shiftKey || event.ctrlKey || event.metaKey) return;
    const at = boxAt(event);
    if (at === null) return;
    press = {
      at,
      x: event.clientX,
      y: event.clientY,
      text: editor.value,
      // From before the browser moves the cursor to the pointer.
      selection: [editor.selectionStart, editor.selectionEnd, editor.selectionDirection],
    };
  });

  editor.addEventListener("click", (event) => {
    const pressed = press;
    press = null;
    if (!pressed || pressed.text !== editor.value) return;
    if (Math.hypot(event.clientX - pressed.x, event.clientY - pressed.y) > CLICK_SLOP) return;
    // The click was for the box: the cursor goes back to where it was.
    editor.setSelectionRange(...pressed.selection);
    tick(editor, pressed.at);
  });

  editor.addEventListener("mousemove", (event) => {
    surface.style.cursor = boxAt(event) === null ? "" : "pointer";
  });
}
