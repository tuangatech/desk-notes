// "+ Focus": a one-line box at the bottom of a Focus that adds a task at the end of the list
// (functional spec 18.4). Words in it are saved when the box goes away any other way than by
// Cancel or Escape.

import { element } from "./dom";
import { limitTyping } from "./limits";
import { appendEdit } from "./tasks";

export function taskForm(
  editor: HTMLTextAreaElement,
  /** The characters a task takes; read at each keystroke. */
  limits: { chars: number },
  /** Changes the text the same way as typing. */
  write: (edit: ListEdit) => void,
  /** A task was added at the end. */
  written: () => void,
) {
  const add = element("#write-task");
  const form = element<HTMLFormElement>("#task-form");
  const what = element<HTMLInputElement>("#task-what");
  const typing = limitTyping(what, () => true, limits);
  /** The list is shown. */
  let offered = false;

  /** The button is there while the list is shown, can be changed, and the box is not open. */
  function draw(): void {
    add.hidden = !offered || editor.readOnly || !form.hidden;
  }

  function close(): void {
    form.hidden = true;
    what.value = "";
    typing.reset();
    draw();
  }

  /** Writes what is in the box, if it makes a task, and closes it. */
  function keep(): void {
    // While the note cannot be edited the words stay where they are.
    if (form.hidden || editor.readOnly) return;
    const words = what.value.trim();
    close();
    if (window.StickyFocus.taskLengths(words).length === 0) return;
    write(appendEdit(editor.value, words));
    written();
  }

  function open(): void {
    if (!offered || editor.readOnly) return;
    form.hidden = false;
    draw();
    what.focus();
  }

  add.addEventListener("click", open);
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    keep();
  });
  element("#task-cancel").addEventListener("click", close);
  form.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && !event.isComposing) close();
  });

  return {
    offer(shown: boolean): void {
      offered = shown;
      // Words that could not be written are still there when it is opened again.
      if (!shown) form.hidden = true;
      draw();
    },
    /** What the button and Ctrl+N do. */
    start(): void {
      if (form.hidden) open();
      else what.focus();
    },
    keep,
  };
}
