// "Clear done" at the bottom right of a Focus and of a Reminders window: the ticked lines go,
// with a few seconds to take them back (functional spec 18.10).

import { element } from "./dom";
import { type Task, without } from "./tasks";

/** How long the removed lines can be taken back. */
const UNDO_MS = 8_000;

export function clearDone(
  editor: HTMLTextAreaElement,
  /** Changes the text the same way as typing. */
  write: (edit: ListEdit) => void,
  /** Draws the window again. */
  draw: () => void,
) {
  const bar = element("#clear-bar");
  const clear = element("#clear-done");
  const cleared = element("#cleared");
  const count = element("#cleared-count");
  const undo = element("#undo-clear");
  /** The lines that "Clear done" takes now. */
  let ticked: Task[] = [];
  /** The last clearing, while it can be taken back. */
  let last: { before: string; after: string; count: number } | null = null;
  let forgetting: ReturnType<typeof setTimeout> | undefined;

  function forget(): void {
    clearTimeout(forgetting);
    last = null;
  }

  clear.addEventListener("click", () => {
    if (editor.readOnly || ticked.length === 0) return;
    const before = editor.value;
    const after = without(before, ticked);
    forget();
    last = { before, after, count: ticked.length };
    forgetting = setTimeout(() => {
      last = null;
      draw();
    }, UNDO_MS);
    write({ from: 0, to: before.length, insert: after });
  });

  undo.addEventListener("click", () => {
    if (editor.readOnly || !last || editor.value !== last.after) return;
    const { before } = last;
    forget();
    editor.value = before;
    // Sent as the text box's own undo: a Focus does not cut what only comes back, such as a
    // line longer than this computer's limit that was written on another.
    editor.dispatchEvent(new InputEvent("input", { bubbles: true, inputType: "historyUndo" }));
  });

  return {
    /** `shown`: the list is what the window shows. `done`: the lines that can go. */
    offer(shown: boolean, done: Task[]): void {
      ticked = done;
      // Once the text has changed in another way, going back would lose that change.
      if (last && editor.value !== last.after) forget();
      const can = shown && !editor.readOnly;
      cleared.hidden = !(can && last);
      clear.hidden = !(can && !last && done.length > 0);
      bar.hidden = cleared.hidden && clear.hidden;
      if (last) count.textContent = `${last.count} cleared`;
    },
  };
}
