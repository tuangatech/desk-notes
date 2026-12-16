// What the card of a Focus in All notes says: the task it is at and how far it has got
// (functional spec 13.3). No DOM or Tauri imports.

import { type Clock, matched } from "./clock";
import { reminderOf } from "./reminder";
import { tasksOf } from "./tasks";

/** What a task is called on a card: a reminder without its time. */
const nameOf = (text: string): string => reminderOf(text)?.label ?? text;

export type FocusCard = {
  /** The task to name; null for a Focus with no task. */
  title: string | null;
  /** The named task is ticked. */
  done: boolean;
  /** Null when this computer does not have the whole text. */
  progress: { done: number; of: number } | null;
};

/**
 * `copy` is the text and clocks this computer has; without it there is only the first line,
 * as Andy lists it. The task is the one the Focus window has at its top, the one whose clock
 * runs or is paused, else the first that is not done.
 */
export function focusCard(
  firstLine: string,
  copy: { text: string; clocks: Clock[] } | null,
): FocusCard {
  if (!copy) {
    const [first] = tasksOf(firstLine);
    return { title: first ? nameOf(first.text) : null, done: first?.done ?? false, progress: null };
  }
  const tasks = tasksOf(copy.text);
  if (tasks.length === 0) return { title: null, done: false, progress: null };
  const top = matched(copy.clocks, tasks, null).findIndex(
    (clock) => clock !== undefined && clock.phase !== "stopped",
  );
  const current = tasks[top] ?? tasks.find((task) => !task.done);
  return {
    title: current ? nameOf(current.text) : "All done",
    done: false,
    progress: { done: tasks.filter((task) => task.done).length, of: tasks.length },
  };
}
