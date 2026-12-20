// What a Focus and a Reminder share in their window: the showing view, one card for each line,
// and the editing view, the plain text (functional spec 14.3, 17.4). A note is left as it is.
// What only one of them does is in focus.ts and reminder-view.ts.

import { chime, readyChime } from "./chime";
import { clearDone } from "./clear-done";
import { element } from "./dom";
import { isList, type Kind, type ListKind } from "./kind";
import { doneEdit, reopenEdit, type Task, tasksOf } from "./tasks";

/** Past this many tasks, from elsewhere, the header counts them without a mark for each. */
const MOST_SEGMENTS = 8;

export type ListActions = {
  /** Null when nothing can be ticked: the note has not arrived. */
  tick: ((task: Task) => void) | null;
  /** The checkmark of a done one was clicked, to be asked about. */
  ask: ((task: Task) => void) | null;
  /** The tick goes: the answer to the question, or a click where none is asked. */
  again: (task: Task) => void;
  cancel: () => void;
};

/** What the view tells a kind of list. */
export type ListHost = {
  readonly editor: HTMLTextAreaElement;
  kind(): Kind;
  /** The note's text is in the editor. */
  ready(): boolean;
  editing(): boolean;
  /** Changes the text the same way as typing, so that it is saved. */
  write(edit: ListEdit): void;
  draw(): void;
  /** Scrolls the list to its end, where a line was just added. */
  showLast(): void;
};

/** What one kind of list does in its own way. */
export type ListBehaviour = {
  /** What the list is called, and what it says with nothing in it. */
  label: string;
  none: string;
  /** The header has a mark for each task beside the count. */
  marks: boolean;
  /** What the header says of them all; without it, how many are done. */
  tally?(tasks: Task[]): string;
  /** The lines "Clear done" takes; without it, every ticked one. */
  clearable?(tasks: Task[]): Task[];
  /** The showing view, for a list that is not empty. `asked` is the done one being asked about. */
  cards(tasks: Task[], asked: Task | null, actions: ListActions): Node[];
  /** Draws the counts of the editing view; without it there are none. */
  counter?(): void;
  /** After the text changed, keeps what belongs to a task with it. */
  follow?(): void;
  /** A tick was taken off again. */
  reopened?(task: Task): void;
  /** The app put text in the editor. */
  textSet?(): void;
  /** The window is looked at again, or has new text: time may have passed. */
  look?(): void;
  /** After each drawing: whether its cards are what is shown. */
  drawn?(shown: boolean): void;
  /** Starts or stops its timers: they run only while the window is of this kind. */
  schedule(): void;
  /** What the button that adds, and Ctrl+N, do. */
  add(): void;
  /** Writes words still in a box of its own, before the box goes. */
  keepWords?(): void;
};

export function listView(
  editor: HTMLTextAreaElement,
  /** True while the palette's menu is open: Escape is for it. */
  menuOpen: () => boolean,
) {
  const cards = element("#cards");
  const editButton = element("#edit");
  const doneButton = element("#done");
  const editingTitle = element("#editing-title");
  const newButton = element("#new-note");
  const pinButton = element("#pin");
  const counter = element("#limits");
  const progress = element("#progress");
  const segments = element("#segments");
  const tally = element("#tally");
  let kind: Kind = "note";
  let editing = false;
  /** The note's text is in the editor. */
  let ready = false;
  let unlocked = false;
  /** The done task whose card is asking whether to do it again. */
  let asking: Task | null = null;
  const behaviours: Partial<Record<ListKind, ListBehaviour>> = {};

  const current = (): ListBehaviour | undefined =>
    isList(kind) ? behaviours[kind] : undefined;

  const host: ListHost = {
    editor,
    kind: () => kind,
    ready: () => ready,
    editing: () => editing,
    write(edit) {
      editor.setRangeText(edit.insert, edit.from, edit.to, "preserve");
      editor.dispatchEvent(new Event("input", { bubbles: true }));
    },
    draw: () => draw(),
    showLast() {
      const list = cards.querySelector(".tasks");
      if (list) list.scrollTop = list.scrollHeight;
    },
  };

  const clearing = clearDone(
    editor,
    (edit) => host.write(edit),
    () => draw(),
  );

  function ask(task: Task | null): void {
    asking = task;
    draw();
    // Enter should not start anything.
    cards.querySelector<HTMLButtonElement>(".again .no")?.focus();
  }

  /** The tick goes. */
  function again(task: Task): void {
    asking = null;
    if (editor.readOnly) return draw();
    host.write(reopenEdit(editor.value, task));
    current()?.reopened?.(task);
  }

  /** A click on the circle of an open task. */
  function markDone(task: Task): void {
    if (editor.readOnly) return;
    host.write(doneEdit(editor.value, task));
    chime();
  }

  /** The count in the header, with a mark for each task where the kind has them. */
  function drawProgress(): void {
    const tasks = tasksOf(editor.value);
    const done = tasks.filter((task) => task.done).length;
    const words = current()?.tally?.(tasks) ?? `${done} of ${tasks.length} done`;
    progress.hidden = !isList(kind) || editing || tasks.length === 0 || words === "";
    tally.textContent = words;
    const marks = current()?.marks && tasks.length <= MOST_SEGMENTS ? tasks.length : 0;
    segments.replaceChildren(
      ...Array.from({ length: marks }, (_, at) => {
        const mark = document.createElement("i");
        mark.classList.toggle("on", at < done);
        return mark;
      }),
    );
  }

  function drawCards(behaviour: ListBehaviour): void {
    const tasks = tasksOf(editor.value);
    // A question about a task that has changed meanwhile is gone.
    const asked =
      tasks.find(
        (task) => task.done && task.line === asking?.line && task.text === asking.text,
      ) ?? null;
    asking = asked;
    if (tasks.length === 0) {
      const list = document.createElement("ul");
      list.className = "tasks";
      list.setAttribute("aria-label", behaviour.label);
      const none = document.createElement("li");
      none.className = "none";
      none.textContent = behaviour.none;
      list.append(none);
      cards.replaceChildren(list);
      return;
    }
    const actions: ListActions = {
      tick: editor.readOnly ? null : markDone,
      ask: editor.readOnly ? null : ask,
      again,
      cancel: () => ask(null),
    };
    // The list is made anew each time: it stays where it was scrolled to.
    const at = cards.querySelector(".tasks")?.scrollTop ?? 0;
    cards.replaceChildren(...behaviour.cards(tasks, asked, actions));
    const list = cards.querySelector(".tasks");
    if (list) list.scrollTop = at;
  }

  function draw(): void {
    const behaviour = current();
    const showing = behaviour !== undefined && !editing;
    const writing = behaviour !== undefined && editing;
    // A Note has its own box.
    editor.hidden = !writing;
    cards.hidden = !showing;
    editButton.hidden = !showing;
    doneButton.hidden = !writing;
    editingTitle.hidden = !writing;
    counter.hidden = !writing || !behaviour.counter;
    // Only a Note window makes another note: there is one Focus and one Reminders.
    newButton.hidden = isList(kind);
    pinButton.hidden = writing;
    drawProgress();
    const tasks = showing ? tasksOf(editor.value) : [];
    clearing.offer(showing, behaviour?.clearable?.(tasks) ?? tasks.filter((task) => task.done));
    if (showing) drawCards(behaviour);
    if (writing) behaviour.counter?.();
    for (const one of Object.values(behaviours)) {
      one.drawn?.(showing && one === behaviour);
      one.schedule();
    }
  }

  function redraw(): void {
    current()?.follow?.();
    draw();
  }

  function look(): void {
    current()?.look?.();
  }

  /** Words still in a box are written into the text. */
  function keepWords(): void {
    current()?.keepWords?.();
  }

  function setEditing(on: boolean): void {
    // Before the view changes, so that the editing view has them.
    if (on) keepWords();
    editing = on;
    asking = null;
    draw();
    if (!on) look();
    if (on) {
      editor.focus();
      editor.setSelectionRange(editor.value.length, editor.value.length);
      current()?.counter?.();
    }
  }

  editor.addEventListener("input", () => {
    if (isList(kind)) redraw();
  });
  document.addEventListener("selectionchange", () => {
    if (editing) current()?.counter?.();
  });
  // A computer asleep or a window behind others still counts its reminders: look again when it
  // wakes, is shown or is clicked.
  window.addEventListener("focus", look);
  document.addEventListener("visibilitychange", () => {
    if (!document.hidden) look();
  });
  editButton.addEventListener("click", () => setEditing(true));
  doneButton.addEventListener("click", () => setEditing(false));
  // Captured, so that it sees the ⋯ menu before Escape closes it.
  window.addEventListener(
    "keydown",
    (event) => {
      if (event.key !== "Escape" || event.isComposing || !isList(kind) || menuOpen()) return;
      if (editing) setEditing(false);
      else if (asking) ask(null);
    },
    true,
  );

  return {
    host,
    /** What each kind of list does in its own way. */
    use(made: Record<ListKind, ListBehaviour>): void {
      Object.assign(behaviours, made);
    },
    /** Says what the note is; it is known before Andy has answered. */
    show(next: Kind): void {
      kind = next;
      document.documentElement.dataset.kind = kind;
      if (isList(kind) && !unlocked) {
        // A web view may keep a sound quiet until a click or a key has asked for sound: the first
        // one in this window is what lets a reminder ring later.
        unlocked = true;
        for (const type of ["pointerdown", "keydown"]) {
          window.addEventListener(type, readyChime, { once: true, capture: true });
        }
      }
      redraw();
    },
    /** The app put text in the editor. */
    textSet(): void {
      current()?.textSet?.();
      if (isList(kind)) {
        redraw();
        look();
      }
    },
    /** The local copy is in the editor. */
    loaded(): void {
      ready = true;
      if (isList(kind)) {
        redraw();
        look();
      }
    },
    /** Whether the note can be edited has changed: so has what can be clicked. */
    editableChanged(): void {
      if (isList(kind)) redraw();
    },
    /** Ctrl+N: what the window's button that adds does. */
    add(): void {
      current()?.add();
    },
    keepWords,
    redraw,
    get isList(): boolean {
      return isList(kind);
    },
    get kind(): Kind {
      return kind;
    },
  };
}
