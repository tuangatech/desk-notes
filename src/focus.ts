// What only a Focus does in its window: a clock for each task, one at a time, and the limits
// while it is typed in (functional spec 14.3, 14.4). The rest of the view is list-view.ts.

import { chime, readyChime } from "./chime";
import { heroOf, rowOf, showTime } from "./cards";
import { type Clock, followed, leftOf, matched, paused, started } from "./clock";
import { element } from "./dom";
import { limitTyping } from "./limits";
import type { ListActions, ListBehaviour, ListHost } from "./list-view";
import { doneEdit, lengthAt, type Task, tasksOf } from "./tasks";

/** The settings of Focus, which Rust keeps (functional spec 14.5): a task's time, and the limits. */
export type FocusSettings = { minutes: number; chars: number; tasks: number };

/** How often a running clock is drawn. */
const TICK_MS = 250;

/** Characters in a task until this computer's settings arrive; the same as Rust's default. */
const DEFAULT_CHARS = 40;

export function focusTasks(
  host: ListHost,
  /** Gives Rust this note's clocks to keep. */
  save: (clocks: Clock[]) => void,
) {
  const { editor } = host;
  // The defaults, until Rust has said what was chosen. `limits` is changed in place: the
  // typing limit reads it.
  // Until this computer's settings arrive: the app's defaults, not the web page's.
  const limits = { tasks: window.StickyFocus.MAX_TASKS, chars: DEFAULT_CHARS };
  let taskMs = 20 * 60 * 1000;
  const cards = element("#cards");
  const length = element("#length");
  const count = element("#count");
  let clocks: Clock[] = [];
  /** How many tasks there were when the clocks were last matched. */
  let counted: number | null = null;
  let ticking: ReturnType<typeof setInterval> | undefined;
  const isFocus = () => host.kind() === "focus";
  // First, so that what it cuts is not saved.
  const typing = limitTyping(editor, isFocus, limits);

  function keep(next: Clock[]): void {
    clocks = next;
    save(clocks);
  }

  /** Keeps each clock with its task after the text has changed. */
  function follow(): void {
    // Until the note's text is in the editor, no clock is matched to it, or dropped.
    if (!isFocus() || !host.ready() || (editor.readOnly && editor.value === "")) return;
    const tasks = tasksOf(editor.value);
    const next = followed(clocks, tasks, counted);
    counted = tasks.length;
    if (next.changed) keep(next.clocks);
  }

  function start(task: Task): void {
    // The click that starts a clock is what lets it sound at zero.
    readyChime();
    keep(started(clocks, task, taskMs, Date.now()));
    follow();
    host.draw();
  }

  const pause = () => {
    keep(paused(clocks, Date.now()));
    follow();
    host.draw();
  };

  function drawCards(tasks: Task[], asked: Task | null, actions: ListActions): Node[] {
    const own = matched(clocks, tasks, counted);
    const now = Date.now();
    // Nothing can be started until the note has arrived.
    const all = { ...actions, start: editor.readOnly ? null : start, pause };
    // The task whose clock runs or is paused goes to the top; the rest keep their order.
    const top = own.findIndex((clock) => clock !== undefined && clock.phase !== "stopped");
    const list = document.createElement("ul");
    list.className = "tasks";
    list.setAttribute("aria-label", "Tasks");
    list.append(
      ...tasks.flatMap((task, at) =>
        at === top ? [] : [rowOf(task, own[at], all, now, task === asked)],
      ),
    );
    const clock = own[top];
    return clock ? [heroOf(tasks[top], clock, all, now), list] : [list];
  }

  /** A clock at zero: its task is ticked, the same way as by typing, so that it is saved. */
  function finish(): boolean {
    if (editor.readOnly) return false;
    const tasks = tasksOf(editor.value);
    const own = matched(clocks, tasks, counted);
    const now = Date.now();
    const at = own.findIndex((clock) => clock !== undefined && leftOf(clock, now) === 0);
    if (at < 0) return false;
    host.write(doneEdit(editor.value, tasks[at]));
    chime();
    return true;
  }

  /** Moves the running clock on, and ticks a task whose time is up. */
  function tick(): void {
    if (!isFocus()) return;
    if (finish()) return;
    if (host.editing()) return;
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
      isFocus() && clocks.some((clock) => clock.phase === "running" || leftOf(clock, now) === 0);
    if (needed && ticking === undefined) ticking = setInterval(tick, TICK_MS);
    if (!needed && ticking !== undefined) {
      clearInterval(ticking);
      ticking = undefined;
    }
  }

  const behaviour: ListBehaviour = {
    label: "Tasks",
    none: "No tasks yet",
    marks: true,
    cards: drawCards,
    counter() {
      const here = lengthAt(editor.value, editor.selectionEnd);
      const tasks = tasksOf(editor.value).length;
      length.textContent = `${here} / ${limits.chars}`;
      length.classList.toggle("over", here > limits.chars);
      count.textContent = `${tasks} / ${limits.tasks} tasks`;
      count.classList.toggle("over", tasks > limits.tasks);
    },
    follow,
    /** A tick taken off starts a new clock. */
    reopened(task) {
      const open = tasksOf(editor.value).find((one) => one.line === task.line);
      if (open && !open.done) start(open);
    },
    textSet: () => typing.reset(),
    schedule: watch,
  };

  return {
    behaviour,
    /** A new time is for tasks not yet started; a lower limit cuts no text. */
    settings(chosen: FocusSettings): void {
      taskMs = chosen.minutes * 60 * 1000;
      limits.tasks = chosen.tasks;
      limits.chars = chosen.chars;
      if (isFocus()) host.draw();
    },
    /** The clocks as Rust has them: at the start, and after it stopped one. */
    clocks(kept: Clock[]): void {
      clocks = kept;
      follow();
      host.draw();
    },
  };
}
