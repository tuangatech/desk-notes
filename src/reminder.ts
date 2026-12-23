// When a reminder rings (functional spec 17.6): an item that starts with a schedule is due on
// this computer's clock. The text is the same on every computer, so each one works out for
// itself when it is due. No DOM; only the small store at the end touches `localStorage`.

import {
  describe,
  JUST_NOW_MS,
  last,
  next,
  read,
  repeats,
  type Schedule,
  shortWhen,
  write,
} from "./schedule";
import type { Task } from "./tasks";

export type Reminder = {
  schedule: Schedule;
  /** What the line says after the schedule. */
  label: string;
};

/** Seen from an open reminder: its time has not come, or it has rung and is still open. */
export type Standing = "waiting" | "rang";

/** What this computer knows of one reminder. Times are in ms since 1970. */
export type Seen = {
  /** When it first found this reminder, and when it last did. */
  seen: number;
  used: number;
  /** The time it last rang for. */
  rang: number | null;
  /** The ring that was answered, by a tick or a click: its chip is no longer filled. */
  cleared: number | null;
  /** It was ticked, or switched off, when last looked at. */
  done: boolean;
};

/** What this computer knows of each reminder, by its key. It is not shared. */
export type Rung = Record<string, Seen>;

/** What is not in any note that has been looked at for this long is dropped. */
const FORGET_MS = 400 * 24 * 60 * 60 * 1000;

const MINUTE_MS = 60 * 1000;

/** The reminder a line's text holds, or null for any other line. */
export function reminderOf(text: string): Reminder | null {
  const found = read(text);
  if (!found || found === "unreadable") return null;
  return { schedule: found.schedule, label: found.words || "Reminder" };
}

/** A date that passed this long ago, and is still open, was missed. */
const MISSED_MS = 24 * 60 * 60 * 1000;

/** A line that looks like it has a schedule, which is not understood. */
export const isUnread = (text: string): boolean => read(text) === "unreadable";

/** Whether there is nothing to tick on this line: its schedule comes round by itself. */
export function comesRound(text: string): boolean {
  const reminder = reminderOf(text);
  return reminder !== null && repeats(reminder.schedule);
}

/** How many are still open: what comes round by itself is, until it is switched off. */
export function openCount(tasks: Pick<Task, "done">[]): number {
  return tasks.filter((task) => !task.done).length;
}

/** "2 reminders", and nothing when none is open. */
export function countWords(open: number): string {
  return open === 0 ? "" : `${open} ${open === 1 ? "reminder" : "reminders"}`;
}

/**
 * The lines "Clear done" takes from the Reminders: the ticked ones, but not one that repeats,
 * where a tick says it is switched off and not that it is finished with.
 */
export function finished(tasks: Task[]): Task[] {
  return tasks.filter((task) => task.done && !comesRound(task.text));
}

/**
 * The open one-time reminders that have rung here. The app ticks them: the tick says it has
 * rung, not that anything was done.
 */
export function rungOnce(tasks: Task[], uid: string, rung: Rung): Task[] {
  const standing = standings(tasks, uid, rung);
  return tasks.filter((task, at) => standing[at] === "rang" && !comesRound(task.text));
}

/** Whether one of the reminders that just rang, by key, rings only once. */
export function anyOnce(
  tasks: Pick<Task, "text" | "done">[],
  uid: string,
  keys: string[],
): boolean {
  return tasks.some((task) => {
    const reminder = task.done ? null : reminderOf(task.text);
    return reminder !== null && !repeats(reminder.schedule) && keys.includes(keyOf(uid, reminder));
  });
}

/** A date whose day is long enough gone that it was missed; null for any other schedule. */
function missed(schedule: Schedule, now: number): boolean {
  const at = schedule.type === "date" ? last(now, schedule) : null;
  return at !== null && now - at >= MISSED_MS;
}

/**
 * When an open reminder rings, as a row of My desk says it: the next time, or, for one that
 * has rung and is still open (`rang`), the time it rang for.
 */
export function rowTime({ schedule }: Reminder, now: number, rang: boolean): string {
  const at = (rang ? null : next(now, schedule)) ?? last(now, schedule);
  if (at === null) return "";
  const text = shortWhen(at, now);
  return missed(schedule, now) ? `Missed ${text}` : text;
}

/** What the chip of a reminder says. One that is ticked was not missed. */
export function chipText({ schedule }: Reminder, now: number, done = false): string {
  const text = describe(schedule, now);
  return !done && missed(schedule, now) ? `Missed ${text}` : text;
}

/** How long until the next whole minute, a moment after it so that the clock has turned. */
export function untilNextMinute(now: number): number {
  return MINUTE_MS - (now % MINUTE_MS) + 250;
}

/** One reminder of one note. Two of a note differ in their schedule or their words. */
export function keyOf(uid: string, reminder: Reminder): string {
  return `${uid}|${write(reminder.schedule)}|${reminder.label}`;
}

/** Filled: it has rung and nothing has answered that ring yet. */
const filled = (entry: Seen | undefined): boolean =>
  entry !== undefined && entry.rang !== null && entry.cleared !== entry.rang;

const sameDay = (a: number, b: number): boolean =>
  new Date(a).toDateString() === new Date(b).toDateString();

/** Whether a time that has come, and has not rung here, should ring now. */
function due(schedule: Schedule, entry: Seen, time: number, now: number): boolean {
  // A date is a to-do that nobody has ticked: it rings once, however late.
  if (schedule.type === "date") return true;
  if (now - time <= JUST_NOW_MS) return true;
  // One that repeats, and was known before its time, rings later the same day.
  return repeats(schedule) && entry.seen < time && sameDay(time, now);
}

export type Judgement = {
  /** For each task, in order: null when it is no open reminder. */
  standing: (Standing | null)[];
  /** A reminder has just rung on this computer: it should sound. */
  ring: boolean;
  /** The keys of the reminders that rang just now. */
  fresh: string[];
  /** What this computer knows, after this. */
  rung: Rung;
};

/** What each task stands at: read only, for drawing. */
export function standings(
  tasks: Pick<Task, "text" | "done">[],
  uid: string,
  rung: Rung,
): (Standing | null)[] {
  return tasks.map((task) => {
    const reminder = task.done ? null : reminderOf(task.text);
    if (!reminder) return null;
    return filled(rung[keyOf(uid, reminder)]) ? "rang" : "waiting";
  });
}

/**
 * Looks at the clock. A reminder whose time has come rings once on this computer, or, when it
 * was missed, as `due` says. A tick answers its ring, so that taking the tick off, to be
 * reminded again, does not fill the chip or ring at once: it rings at its next time.
 */
export function judge(
  tasks: Pick<Task, "text" | "done">[],
  uid: string,
  now: number,
  before: Rung,
): Judgement {
  const own = `${uid}|`;
  const rung: Rung = {};
  for (const [key, entry] of Object.entries(before)) {
    // What this note no longer holds is gone; what another note holds is that note's.
    if (!key.startsWith(own) && now - entry.used < FORGET_MS) rung[key] = entry;
  }
  const fresh: string[] = [];
  for (const task of tasks) {
    const reminder = reminderOf(task.text);
    if (!reminder) continue;
    const key = keyOf(uid, reminder);
    const entry: Seen = {
      ...(rung[key] ?? before[key] ?? { seen: now, rang: null, cleared: null, done: false }),
      used: now,
    };
    rung[key] = entry;
    if (task.done) {
      entry.done = true;
      entry.cleared = entry.rang;
      continue;
    }
    // Switched on again: a time that passed while it was off is not rung late.
    if (entry.done) {
      entry.done = false;
      entry.seen = now;
    }
    const time = last(now, reminder.schedule);
    if (time === null || entry.rang === time || !due(reminder.schedule, entry, time, now)) continue;
    entry.rang = time;
    fresh.push(key);
  }
  return { standing: standings(tasks, uid, rung), ring: fresh.length > 0, fresh, rung };
}

/** A click on the sign of a repeating reminder that has rung: it is seen. */
export function answered(rung: Rung, key: string): Rung {
  const entry = rung[key];
  return entry ? { ...rung, [key]: { ...entry, cleared: entry.rang } } : rung;
}

const STORE = "desknotes-rung";

const isTime = (value: unknown): value is number =>
  typeof value === "number" && Number.isFinite(value);

/** What this computer knows from the last time: it outlives the window. */
export function loadRung(): Rung {
  try {
    const value: unknown = JSON.parse(localStorage.getItem(STORE) ?? "{}");
    if (typeof value !== "object" || value === null) return {};
    return Object.fromEntries(
      Object.entries(value as Record<string, Partial<Seen> | null>).flatMap(([key, entry]) =>
        entry && isTime(entry.seen) && isTime(entry.used)
          ? [
              [
                key,
                {
                  seen: entry.seen,
                  used: entry.used,
                  rang: isTime(entry.rang) ? entry.rang : null,
                  cleared: isTime(entry.cleared) ? entry.cleared : null,
                  done: entry.done === true,
                },
              ],
            ]
          : [],
      ),
    );
  } catch {
    return {};
  }
}

export function saveRung(rung: Rung): void {
  try {
    localStorage.setItem(STORE, JSON.stringify(rung));
  } catch {
    // Without a store, a reminder would ring once more after a restart.
  }
}
