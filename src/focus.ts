// A Focus in its window: the showing view, one card for each task, and the editing view, the
// plain text with its limits (functional spec 14.3). A note is left as it is.

import { element } from "./dom";
import { limitTyping } from "./limits";
import { lengthAt, type Task, tasksOf } from "./tasks";

export type Kind = "note" | "focus";

/** The check on a done task. */
const CHECK = "M3 8.5l3.5 3.5L13 4.5";

function checkmark(): SVGSVGElement {
  const namespace = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(namespace, "svg");
  svg.setAttribute("viewBox", "0 0 16 16");
  svg.setAttribute("role", "img");
  svg.setAttribute("aria-label", "Done");
  const path = document.createElementNS(namespace, "path");
  path.setAttribute("d", CHECK);
  svg.append(path);
  return svg;
}

function cardOf(task: Task): HTMLElement {
  const card = document.createElement("li");
  card.className = task.done ? "task done" : "task";
  const text = document.createElement("span");
  text.textContent = task.text;
  card.append(text);
  if (task.done) card.append(checkmark());
  return card;
}

export function focusView(
  editor: HTMLTextAreaElement,
  /** True while the ⋯ menu is open: Escape is for it. */
  menuOpen: () => boolean,
) {
  const limits = { tasks: window.StickyFocus.MAX_TASKS, chars: window.StickyFocus.MAX_CHARS };
  const cards = element("#cards");
  const editButton = element("#edit");
  const doneButton = element("#done");
  const editingTitle = element("#editing-title");
  const newButton = element("#new-note");
  const pinButton = element("#pin");
  const counter = element("#limits");
  const length = element("#length");
  const count = element("#count");
  let focus = false;
  let editing = false;
  // First, so that what it cuts is not saved.
  const typing = limitTyping(editor, () => focus, limits);

  function drawCounter(): void {
    const here = lengthAt(editor.value, editor.selectionEnd);
    const tasks = tasksOf(editor.value).length;
    length.textContent = `${here} / ${limits.chars}`;
    length.classList.toggle("over", here > limits.chars);
    count.textContent = `${tasks} / ${limits.tasks} tasks`;
    count.classList.toggle("over", tasks > limits.tasks);
  }

  function drawCards(): void {
    const tasks = tasksOf(editor.value);
    if (tasks.length === 0) {
      const none = document.createElement("li");
      none.className = "none";
      none.textContent = "No tasks yet";
      cards.replaceChildren(none);
    } else {
      cards.replaceChildren(...tasks.map(cardOf));
    }
  }

  function draw(): void {
    const showing = focus && !editing;
    const writing = focus && editing;
    editor.hidden = showing;
    cards.hidden = !showing;
    editButton.hidden = !showing;
    doneButton.hidden = !writing;
    editingTitle.hidden = !writing;
    counter.hidden = !writing;
    newButton.hidden = writing;
    pinButton.hidden = writing;
    if (showing) drawCards();
    if (writing) drawCounter();
  }

  function setEditing(on: boolean): void {
    editing = on;
    draw();
    if (on) {
      editor.focus();
      editor.setSelectionRange(editor.value.length, editor.value.length);
      drawCounter();
    }
  }

  editor.addEventListener("input", () => {
    if (focus) draw();
  });
  document.addEventListener("selectionchange", () => {
    if (focus && editing) drawCounter();
  });
  editButton.addEventListener("click", () => setEditing(true));
  doneButton.addEventListener("click", () => setEditing(false));
  // Captured, so that it sees the ⋯ menu before Escape closes it.
  window.addEventListener(
    "keydown",
    (event) => {
      if (event.key === "Escape" && !event.isComposing && focus && editing && !menuOpen()) {
        setEditing(false);
      }
    },
    true,
  );

  return {
    /** Says what the note is; it is known before Andy has answered. */
    show(kind: Kind): void {
      focus = kind === "focus";
      document.documentElement.dataset.kind = kind;
      newButton.title = focus ? "New focus (Ctrl+N)" : "New note (Ctrl+N)";
      newButton.setAttribute("aria-label", focus ? "New focus" : "New note");
      draw();
    },
    /** The app put text in the editor. */
    textSet(): void {
      typing.reset();
      if (focus) draw();
    },
    /** Opens the editing view: a new Focus starts in it. */
    edit(): void {
      if (focus) setEditing(true);
    },
    get isFocus(): boolean {
      return focus;
    },
  };
}
