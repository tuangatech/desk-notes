// A Focus in its window: the showing view, one card for each task with its clock, and the
// editing view, the plain text with its limits (functional spec 14.3, 14.4). A note is left as
// it is.

import { chime, readyChime, ring } from "./chime";
import { heroOf, rowOf, showTime } from "./cards";
import {
  type Clock,
  doneEdit,
  followed,
  leftOf,
  matched,
  paused,
  reopenEdit,
  started,
} from "./clock";
import { element } from "./dom";
import { limitTyping } from "./limits";
import {
  judge,
  keyOf,
  loadRung,
  reminderOf,
  saveRung,
  standings,
  untilNextMinute,
} from "./reminder";
import { lengthAt, type Task, tasksOf } from "./tasks";

export type Kind = "note" | "focus";

/** The settings of Focus, which Rust keeps (functional spec 14.5): a task's time, and the limits. */
export type FocusSettings = { minutes: number; chars: number; tasks: number };

/** Past this many tasks, from elsewhere, the header counts them without a mark for each. */
const MOST_SEGMENTS = 8;

/** How often a running clock is drawn. */
const TICK_MS = 250;

/** Characters in a task until this computer's settings arrive; the same as Rust's default. */
const DEFAULT_CHARS = 40;

/** How long a reminder's row glows after it rings. */
const GLOW_MS = 10_000;

export function focusView(
  editor: HTMLTextAreaElement,
  /** True while the palette's menu is open: Escape is for it. */
  menuOpen: () => boolean,
  /** Gives Rust this note's clocks to keep. */
  save: (clocks: Clock[]) => void,
  /** The note, which tells its reminders from those of another Focus. */
  uid: string,
  /** Brings the window in front of the others when a reminder is due. */
  bringForward: () => void,
) {
  // The defaults, until Rust has said what was chosen. `limits` is changed in place: the
  // typing limit reads it.
  // Until this computer's settings arrive: the app's defaults, not the web page's.
  const limits = { tasks: window.StickyFocus.MAX_TASKS, chars: DEFAULT_CHARS };
  let taskMs = 20 * 60 * 1000;
  const cards = element("#cards");
  const editButton = element("#edit");
  const doneButton = element("#done");
  const editingTitle = element("#editing-title");
  const newButton = element("#new-note");
  const pinButton = element("#pin");
  const counter = element("#limits");
  const length = element("#length");
  const count = element("#count");
  const progress = element("#progress");
  const segments = element("#segments");
  const tally = element("#tally");
  let focus = false;
  let editing = false;
  let clocks: Clock[] = [];
  /** The note's text is in the editor: until then no clock is matched to it, or dropped. */
  let ready = false;
  /** How many tasks there were when the clocks were last matched. */
  let counted: number | null = null;
  let ticking: ReturnType<typeof setInterval> | undefined;
  /** The wait for the next whole minute, while a reminder is open. */
  let reminding: ReturnType<typeof setTimeout> | undefined;
  let unlocked = false;
  /** The reminders whose rows glow now, by key, until the time given. */
  const glowing = new Map<string, number>();
  /** The done task whose card is asking whether to run it again. */
  let asking: Task | null = null;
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

  function keep(next: Clock[]): void {
    clocks = next;
    save(clocks);
  }

  /** Keeps each clock with its task after the text has changed. */
  function follow(): void {
    if (!focus || !ready || (editor.readOnly && editor.value === "")) return;
    const tasks = tasksOf(editor.value);
    const next = followed(clocks, tasks, counted);
    counted = tasks.length;
    if (next.changed) keep(next.clocks);
  }

  function start(task: Task): void {
    // A reminder has no clock.
    if (reminderOf(task.text)) return;
    // The click that starts a clock is what lets it sound at zero.
    readyChime();
    keep(started(clocks, task, taskMs, Date.now()));
    redraw();
  }

  /** Changes the text the same way as typing, so that it is saved. */
  function write(edit: ListEdit): void {
    editor.setRangeText(edit.insert, edit.from, edit.to, "preserve");
    editor.dispatchEvent(new Event("input", { bubbles: true }));
  }

  function ask(task: Task | null): void {
    asking = task;
    draw();
    // Enter should not start anything.
    cards.querySelector<HTMLButtonElement>(".again .no")?.focus();
  }

  /** The tick goes, and a new clock starts. */
  function again(task: Task): void {
    asking = null;
    if (editor.readOnly) return draw();
    write(reopenEdit(editor.value, task));
    // A reminder is asked again at its next time; nothing starts.
    if (reminderOf(task.text)) return;
    const open = tasksOf(editor.value).find((one) => one.line === task.line);
    if (open && !open.done) start(open);
  }

  const pause = () => {
    keep(paused(clocks, Date.now()));
    redraw();
  };

  /** "1 of 3 done" in the header, with a mark for each task. */
  function drawProgress(): void {
    const tasks = tasksOf(editor.value);
    const done = tasks.filter((task) => task.done).length;
    progress.hidden = !focus || editing || tasks.length === 0;
    tally.textContent = `${done} of ${tasks.length} done`;
    const marks = tasks.length > MOST_SEGMENTS ? 0 : tasks.length;
    segments.replaceChildren(
      ...Array.from({ length: marks }, (_, at) => {
        const mark = document.createElement("i");
        mark.classList.toggle("on", at < done);
        return mark;
      }),
    );
  }

  /** A click on the circle of an open task. */
  function markDone(task: Task): void {
    if (editor.readOnly) return;
    write(doneEdit(editor.value, task));
    chime();
  }

  function drawCards(): void {
    const tasks = tasksOf(editor.value);
    const list = document.createElement("ul");
    list.className = "tasks";
    list.setAttribute("aria-label", "Tasks");
    if (tasks.length === 0) {
      const none = document.createElement("li");
      none.className = "none";
      none.textContent = "No tasks yet";
      list.append(none);
      cards.replaceChildren(list);
      return;
    }
    const own = matched(clocks, tasks, counted);
    const now = Date.now();
    const standing = standings(tasks, uid, now, loadRung()).map((one, at) => {
      const reminder = reminderOf(tasks[at].text);
      const until = reminder ? glowing.get(keyOf(uid, reminder)) : undefined;
      return one === "rang" && until !== undefined && until > now ? "glow" : one;
    });
    // Nothing can be started until the note has arrived.
    const actions = {
      start: editor.readOnly ? null : start,
      pause,
      tick: editor.readOnly ? null : markDone,
      ask: editor.readOnly ? null : ask,
      again,
      cancel: () => ask(null),
    };
    // A question about a task that has changed meanwhile is gone.
    const asked = tasks.find(
      (task) => task.done && task.line === asking?.line && task.text === asking.text,
    );
    asking = asked ?? null;
    // The task whose clock runs or is paused goes to the top; the rest keep their order.
    const top = own.findIndex((clock) => clock !== undefined && clock.phase !== "stopped");
    list.append(
      ...tasks.flatMap((task, at) =>
        at === top ? [] : [rowOf(task, own[at], actions, now, task === asked, standing[at])],
      ),
    );
    const clock = own[top];
    cards.replaceChildren(...(clock ? [heroOf(tasks[top], clock, actions, now), list] : [list]));
  }

  /** A clock at zero: its task is ticked, the same way as by typing, so that it is saved. */
  function finish(): boolean {
    if (editor.readOnly) return false;
    const tasks = tasksOf(editor.value);
    const own = matched(clocks, tasks, counted);
    const now = Date.now();
    const at = own.findIndex((clock) => clock !== undefined && leftOf(clock, now) === 0);
    if (at < 0) return false;
    write(doneEdit(editor.value, tasks[at]));
    chime();
    return true;
  }

  /** Moves the running clock on, and ticks a task whose time is up. */
  function tick(): void {
    if (!focus) return;
    if (finish()) return;
    if (editing) return;
    for (const clock of clocks) {
      if (clock.phase !== "running") continue;
      const hero = cards.querySelector(`.hero[data-line="${clock.line}"]`);
      if (hero) showTime(hero, clock, Date.now());
    }
  }

  /** Runs the tick only while there is something for it to do. */
  function watch(): void {
    const now = Date.now();
    const needed =
      focus && clocks.some((clock) => clock.phase === "running" || leftOf(clock, now) === 0);
    if (needed && ticking === undefined) ticking = setInterval(tick, TICK_MS);
    if (!needed && ticking !== undefined) {
      clearInterval(ticking);
      ticking = undefined;
    }
  }

  /** Looks at the clock: a reminder whose time has come rings, and its row turns due. */
  function look(): void {
    // What is being typed is not a reminder yet; it is looked at when the editing is done.
    if (!focus || !ready || editing) return;
    const before = loadRung();
    const found = judge(tasksOf(editor.value), uid, Date.now(), before);
    if (JSON.stringify(found.rung) !== JSON.stringify(before)) saveRung(found.rung);
    if (!found.ring) return;
    ring();
    bringForward();
    // The row glows for a few seconds, then rests as a reminder that has rung.
    for (const key of found.fresh) {
      glowing.set(key, Date.now() + GLOW_MS);
      setTimeout(() => {
        glowing.delete(key);
        if (focus && !editing) draw();
      }, GLOW_MS + 50);
    }
    draw();
  }

  /** Wakes at each whole minute while a reminder is open, and not at all otherwise. */
  function wake(): void {
    clearTimeout(reminding);
    reminding = undefined;
    const open = focus && tasksOf(editor.value).some((task) => !task.done && reminderOf(task.text));
    if (!open) return;
    reminding = setTimeout(() => {
      look();
      wake();
    }, untilNextMinute(Date.now()));
  }

  function draw(): void {
    const showing = focus && !editing;
    const writing = focus && editing;
    // A Note has its own box.
    editor.hidden = !writing;
    cards.hidden = !showing;
    editButton.hidden = !showing;
    doneButton.hidden = !writing;
    editingTitle.hidden = !writing;
    counter.hidden = !writing;
    newButton.hidden = writing;
    pinButton.hidden = writing;
    drawProgress();
    if (showing) drawCards();
    if (writing) drawCounter();
    watch();
    wake();
  }

  function redraw(): void {
    follow();
    draw();
  }

  function setEditing(on: boolean): void {
    editing = on;
    asking = null;
    draw();
    if (!on) look();
    if (on) {
      editor.focus();
      editor.setSelectionRange(editor.value.length, editor.value.length);
      drawCounter();
    }
  }

  editor.addEventListener("input", () => {
    if (focus) redraw();
  });
  document.addEventListener("selectionchange", () => {
    if (focus && editing) drawCounter();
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
      if (event.key !== "Escape" || event.isComposing || !focus || menuOpen()) return;
      if (editing) setEditing(false);
      else if (asking) ask(null);
    },
    true,
  );

  return {
    /** Says what the note is; it is known before Andy has answered. */
    show(kind: Kind): void {
      focus = kind === "focus";
      document.documentElement.dataset.kind = kind;
      if (focus && !unlocked) {
        // A web view may keep a sound quiet until a click or a key has asked for sound: the first
        // one in this window is what lets a reminder ring later.
        unlocked = true;
        for (const type of ["pointerdown", "keydown"]) {
          window.addEventListener(type, readyChime, { once: true, capture: true });
        }
      }
      newButton.title = focus ? "New focus (Ctrl+N)" : "New note (Ctrl+N)";
      newButton.setAttribute("aria-label", focus ? "New focus" : "New note");
      redraw();
    },
    /** The app put text in the editor. */
    textSet(): void {
      typing.reset();
      if (focus) {
        redraw();
        look();
      }
    },
    /** A new time is for tasks not yet started; a lower limit cuts no text. */
    settings(chosen: FocusSettings): void {
      taskMs = chosen.minutes * 60 * 1000;
      limits.tasks = chosen.tasks;
      limits.chars = chosen.chars;
      if (focus) draw();
    },
    /** The clocks as Rust has them: at the start, and after it stopped one. */
    clocks(kept: Clock[]): void {
      clocks = kept;
      redraw();
    },
    /** The local copy is in the editor. */
    loaded(): void {
      ready = true;
      if (focus) {
        redraw();
        look();
      }
    },
    /** Whether the note can be edited has changed: so has what can be started. */
    editableChanged(): void {
      if (focus) redraw();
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
