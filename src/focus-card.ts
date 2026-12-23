// What the card of a list in All notes says: the line it is at and how far it has got
// (functional spec 13.3, 17.8). No DOM or Tauri imports.

import { type Clock, matched } from "./clock";
import { openCount, reminderOf, rowTime, type Rung, standings } from "./reminder";
import { next } from "./schedule";
import { tasksOf } from "./tasks";

export type Card = {
  /** What to name; null for a list with nothing in it. */
  title: string | null;
  /** The named one is ticked. */
  done: boolean;
  /** Null when this computer does not have the whole text. */
  progress: { done: number; of: number } | null;
  /** The time of the reminder named. */
  at: string | null;
};

const NOTHING: Card = { title: null, done: false, progress: null, at: null };

/**
 * `copy` is the text and clocks this computer has; without it there is only the first line,
 * as Andy lists it. The task is the one the Focus window has at its top, the one whose clock
 * runs or is paused, else the first that is not done.
 */
export function focusCard(
  firstLine: string,
  copy: { text: string; clocks: Clock[] } | null,
): Card {
  if (!copy) {
    const [first] = tasksOf(firstLine);
    return { ...NOTHING, title: first?.text ?? null, done: first?.done ?? false };
  }
  const tasks = tasksOf(copy.text);
  if (tasks.length === 0) return NOTHING;
  const top = matched(copy.clocks, tasks, null).findIndex(
    (clock) => clock !== undefined && clock.phase !== "stopped",
  );
  const current = tasks[top] ?? tasks.find((task) => !task.done);
  return {
    ...NOTHING,
    title: current?.text ?? "All done",
    progress: { done: tasks.filter((task) => task.done).length, of: tasks.length },
  };
}

/**
 * How many items of a Focus or of a Reminders are still open, for the tag of its row (functional
 * spec 18.11). `haveCopy`: this computer has the whole text. Null when it cannot tell: with the
 * first line only, the others are not known.
 */
export function openOf(card: Card, haveCopy: boolean): number | null {
  if (card.progress) return Math.max(card.progress.of - card.progress.done, 0);
  return haveCopy ? 0 : null;
}

/** A line of a Reminder, as its card names it. */
function named(text: string, now: number, rang = false): Pick<Card, "title" | "at"> {
  const reminder = reminderOf(text);
  return reminder
    ? { title: reminder.label, at: rowTime(reminder, now, rang) }
    : { title: text, at: null };
}

/**
 * The card of a Reminder counts the open ones and names one of them: with none open it says
 * nothing. It names the first one that has rung and is still open, else the one
 * whose time comes next, else the first plain item not done.
 */
export function reminderCard(
  firstLine: string,
  copy: { text: string } | null,
  uid: string,
  now: number,
  rung: Rung,
): Card {
  if (!copy) {
    const [first] = tasksOf(firstLine);
    return first && !first.done ? { ...NOTHING, ...named(first.text, now) } : NOTHING;
  }
  const tasks = tasksOf(copy.text);
  const open = tasks.filter((task) => !task.done);
  if (open.length === 0) return NOTHING;
  const standing = standings(tasks, uid, rung);
  const [soonest] = open
    .flatMap((task) => {
      const reminder = reminderOf(task.text);
      const time = reminder ? next(now, reminder.schedule) : null;
      return time === null ? [] : [{ task, time }];
    })
    .sort((a, b) => a.time - b.time);
  const rang = tasks.find((_, at) => standing[at] === "rang");
  const current =
    rang ??
    soonest?.task ??
    open.find((task) => !reminderOf(task.text)) ??
    open[0];
  return {
    ...NOTHING,
    ...named(current.text, now, rang !== undefined),
    progress: { done: 0, of: openCount(tasks) },
  };
}
