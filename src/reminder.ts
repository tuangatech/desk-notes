// Reminders (functional spec 14.9, 17): an item that starts with a time, `[14:30] Call
// Sam`, is due at that time on this computer's clock. The text is the same on every computer,
// so each one works out for itself when it is due. No DOM; only the small store at the end
// touches `localStorage`.

import type { Task } from "./tasks";

export type Reminder = {
  hour: number;
  minute: number;
  /** What the task says after the time. */
  label: string;
};

/** Seen from an open reminder: its time has not come, or it has rung and is still open. */
export type Standing = "waiting" | "rang";

/**
 * The time, as a task's text starts with it. A task is the end of its line, so no box. It is
 * forgiving: spaces inside the brackets, a dot for the colon, "am" or "pm" in any case (also
 * "a.m."), and the words with or without a space after the bracket.
 */
const TIME = /^\[ *(\d{1,2}) *[:.] *(\d{2}) *(?:([ap])\.?m\.?)? *\] *(.*)$/i;

/** A time that passed up to this long ago still rings when this computer finds it: it was
 *  asleep, or the app had not started. */
export const CATCH_UP_MS = 10 * 60 * 1000;
/** The ring of a reminder is kept this long, so that the store does not grow. */
const KEEP_MS = 3 * 24 * 60 * 60 * 1000;

const MINUTE_MS = 60 * 1000;

/** The reminder a task's text holds, or null for any other task. */
export function reminderOf(text: string): Reminder | null {
  const found = TIME.exec(text);
  if (!found) return null;
  let hour = Number(found[1]);
  const minute = Number(found[2]);
  const half = found[3]?.toLowerCase();
  if (half) {
    // A 12-hour time: 12 am is midnight and 12 pm is noon.
    if (hour < 1 || hour > 12) return null;
    hour = (hour % 12) + (half === "p" ? 12 : 0);
  }
  if (hour > 23 || minute > 59) return null;
  return { hour, minute, label: found[4].trim() || "Reminder" };
}

/** `09:05`, the way the card shows a time. */
export function timeText(reminder: Reminder): string {
  return `${String(reminder.hour).padStart(2, "0")}:${String(reminder.minute).padStart(2, "0")}`;
}

/** The latest time up to `now` that the reminder's hour and minute fell on, in ms. */
export function lastTime(now: number, reminder: Reminder): number {
  const day = new Date(now);
  const at = (back: number) =>
    new Date(
      day.getFullYear(),
      day.getMonth(),
      day.getDate() - back,
      reminder.hour,
      reminder.minute,
    ).getTime();
  const today = at(0);
  return today <= now ? today : at(1);
}

/** The next time after `now` that the reminder's hour and minute fall on, in ms. */
export function nextTime(now: number, reminder: Reminder): number {
  const day = new Date(now);
  const at = (on: number) =>
    new Date(
      day.getFullYear(),
      day.getMonth(),
      day.getDate() + on,
      reminder.hour,
      reminder.minute,
    ).getTime();
  const today = at(0);
  return today > now ? today : at(1);
}

/** How long until the next whole minute, a moment after it so that the clock has turned. */
export function untilNextMinute(now: number): number {
  return MINUTE_MS - (now % MINUTE_MS) + 250;
}

/**
 * What this computer has done about each reminder: the time of the last turn it rang for, by
 * the reminder's key. It is not shared; a tick shared through the text is what ends a reminder.
 */
export type Rung = Record<string, number>;

/** One reminder of one note. Two reminders of a note differ in their time or their words. */
export function keyOf(uid: string, reminder: Reminder): string {
  return `${uid}|${timeText(reminder)}|${reminder.label}`;
}

export type Judgement = {
  /** For each task, in order: null when it is no open reminder. */
  standing: (Standing | null)[];
  /** A reminder has just rung on this computer: it should sound. */
  ring: boolean;
  /** The keys of the reminders that rang just now. */
  fresh: string[];
  /** What this computer has rung for, after this. */
  rung: Rung;
};

/** What each task stands at: read only, for drawing. */
export function standings(
  tasks: Pick<Task, "text" | "done">[],
  uid: string,
  now: number,
  rung: Rung,
): (Standing | null)[] {
  return tasks.map((task) => {
    const reminder = task.done ? null : reminderOf(task.text);
    if (!reminder) return null;
    return rung[keyOf(uid, reminder)] === lastTime(now, reminder) ? "rang" : "waiting";
  });
}

/**
 * Looks at the clock. A reminder whose time has come, or passed up to ten minutes ago, and
 * that this computer has not rung for, rings once. It stays open until it is ticked, and rings
 * again at its time on the next day if it still is. What was rung for is kept when the task is
 * ticked, so that taking the tick off, to be reminded again, does not ring at once: it rings at
 * its next time.
 */
export function judge(
  tasks: Pick<Task, "text" | "done">[],
  uid: string,
  now: number,
  before: Rung,
): Judgement {
  const rung: Rung = {};
  for (const [key, at] of Object.entries(before)) if (now - at < KEEP_MS) rung[key] = at;
  const fresh: string[] = [];
  for (const task of tasks) {
    const reminder = reminderOf(task.text);
    if (!reminder || task.done) continue;
    const key = keyOf(uid, reminder);
    const time = lastTime(now, reminder);
    if (rung[key] !== time && now - time <= CATCH_UP_MS) {
      rung[key] = time;
      fresh.push(key);
    }
  }
  return { standing: standings(tasks, uid, now, rung), ring: fresh.length > 0, fresh, rung };
}

const STORE = "desknotes-rung";

/** What this computer has rung for, from the last time: it outlives the window. */
export function loadRung(): Rung {
  try {
    const value: unknown = JSON.parse(localStorage.getItem(STORE) ?? "{}");
    if (typeof value !== "object" || value === null) return {};
    return Object.fromEntries(
      Object.entries(value).filter(([, at]) => typeof at === "number" && Number.isFinite(at)),
    );
  } catch {
    return {};
  }
}

export function saveRung(rung: Rung): void {
  try {
    localStorage.setItem(STORE, JSON.stringify(rung));
  } catch {
    // Without a store, the reminder would ring once more after a restart.
  }
}
