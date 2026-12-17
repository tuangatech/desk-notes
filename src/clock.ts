// The clock of a task: starting, pausing, what is left, and finding its task again after the
// text has changed (functional spec 14.4). No DOM or Tauri imports; Rust keeps the result and
// lets only one clock run across all windows.

import { reminderOf } from "./reminder";
import type { Task } from "./tasks";

export type Phase =
  | "running"
  /** Stopped by a click on it, or by closing: it still shows as a clock. */
  | "paused"
  /** Stopped because another task was started. */
  | "stopped";

/** As Rust keeps it (src-tauri/src/clocks.rs). Times are in milliseconds. */
export type Clock = {
  /** The task's text and line, by which it is found again. */
  text: string;
  line: number;
  /** The whole time, and what was left of it when the clock last stopped. */
  total: number;
  left: number;
  /** When a running clock ends, since 1970; null for one that is not running. */
  endsAt: number | null;
  phase: Phase;
};

export const leftOf = (clock: Clock, now: number): number =>
  clock.endsAt === null ? clock.left : Math.min(clock.total, Math.max(0, clock.endsAt - now));

function halted(clock: Clock, now: number, phase: Phase): Clock {
  return { ...clock, left: leftOf(clock, now), endsAt: null, phase };
}

/** How much of the time has gone, from 0 to 1: how far round the dial is filled. */
export const goneOf = (clock: Clock, now: number): number =>
  clock.total ? 1 - leftOf(clock, now) / clock.total : 1;

/** Runs the task's clock, a new one of `total` if it has none; the others stop. */
export function started(clocks: Clock[], task: Task, total: number, now: number): Clock[] {
  const own = clocks.find((clock) => clock.line === task.line && clock.text === task.text);
  const others = clocks
    .filter((clock) => clock !== own)
    .map((clock) => (clock.phase === "stopped" ? clock : halted(clock, now, "stopped")));
  const left = own ? leftOf(own, now) : total;
  const mine: Clock = {
    text: task.text,
    line: task.line,
    total: own?.total ?? total,
    left,
    endsAt: now + left,
    phase: "running",
  };
  return [...others, mine];
}

/** Pauses the running clock. */
export function paused(clocks: Clock[], now: number): Clock[] {
  return clocks.map((clock) =>
    clock.phase === "running" ? halted(clock, now, "paused") : clock,
  );
}

/**
 * The clock of each task, if it has one. Lines have no id: a clock goes to the task with its
 * text, the one on its own line first, so it stays with it when lines are added above. A task
 * whose text was edited is found by its line, but only while there are as many tasks as
 * `before`: after one was taken out, another has moved up to its line. A done task has none.
 */
export function matched(
  clocks: Clock[],
  tasks: Task[],
  before: number | null,
): (Clock | undefined)[] {
  const spare = new Set(clocks);
  const found: (Clock | undefined)[] = tasks.map(() => undefined);
  const give = (fits: (clock: Clock, task: Task) => boolean) => {
    tasks.forEach((task, at) => {
      // A reminder has no clock: a clock whose task has become one is dropped.
      if (task.done || found[at] || reminderOf(task.text)) return;
      const clock = [...spare].find((candidate) => fits(candidate, task));
      if (!clock) return;
      found[at] = clock;
      spare.delete(clock);
    });
  };
  give((clock, task) => clock.text === task.text && clock.line === task.line);
  give((clock, task) => clock.text === task.text);
  if (before === null || before === tasks.length) give((clock, task) => clock.line === task.line);
  return found;
}

/** The clocks after a change of the text: each with its task's text and line, the rest gone. */
export function followed(
  clocks: Clock[],
  tasks: Task[],
  before: number | null,
): { clocks: Clock[]; changed: boolean } {
  let changed = false;
  const next = matched(clocks, tasks, before).flatMap((clock, at) => {
    if (!clock) return [];
    const { text, line } = tasks[at];
    if (clock.text === text && clock.line === line) return [clock];
    changed = true;
    return [{ ...clock, text, line }];
  });
  return { clocks: next, changed: changed || next.length !== clocks.length };
}

/** "20:00", "0:09": the time left, a part of a second counting as one. */
export function timeText(left: number): string {
  const seconds = Math.ceil(left / 1000);
  return `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;
}

/** The edit that makes a done task open again: its ticked box goes, with the space after it. */
export function reopenEdit(text: string, task: Task): ListEdit {
  const lines = text.split("\n");
  const start = lines.slice(0, task.line).reduce((at, line) => at + line.length + 1, 0);
  const line = lines[task.line] ?? "";
  const [box] = window.StickyList.boxes(line);
  if (box === undefined) return { from: start, to: start, insert: "" };
  // The box is the three characters "[x]".
  const to = box + (line[box + 3] === " " ? 4 : 3);
  return { from: start + box, to: start + to, insert: "" };
}

/** The edit that ticks the task on a line: its box filled, or one put before its text. */
export function doneEdit(text: string, task: Task): ListEdit {
  const lines = text.split("\n");
  const start = lines.slice(0, task.line).reduce((at, line) => at + line.length + 1, 0);
  const line = lines[task.line] ?? "";
  const ticked = window.StickyList.toggleAction(line, 0);
  if (ticked) return { from: start + ticked.from, to: start + ticked.to, insert: "x" };
  // What comes before the task's own text is its indentation and bullet or number.
  const characters = Array.from(line.normalize("NFC"));
  const marker = characters.slice(0, characters.length - Array.from(task.text).length).join("");
  return { from: start + marker.length, to: start + marker.length, insert: "[x] " };
}
