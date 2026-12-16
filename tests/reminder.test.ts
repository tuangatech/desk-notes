import { describe, expect, it } from "vitest";
import {
  CATCH_UP_MS,
  judge,
  lastTime,
  reminderOf,
  type Rung,
  standings,
  timeText,
  untilNextMinute,
} from "../src/reminder";

// Local time, so that the tests mean the same in every time zone.
const at = (day: number, hour: number, minute: number, second = 0) =>
  new Date(2026, 11, day, hour, minute, second).getTime();

const open = (text: string) => ({ text, done: false });
const done = (text: string) => ({ text, done: true });

describe("reminderOf", () => {
  it("reads a time at the start of a task", () => {
    expect(reminderOf("[14:30] Call Sam")).toEqual({ hour: 14, minute: 30, label: "Call Sam" });
    expect(reminderOf("[9:05] Pills")).toEqual({ hour: 9, minute: 5, label: "Pills" });
    expect(reminderOf("[00:00] Midnight")).toMatchObject({ hour: 0, minute: 0 });
    expect(reminderOf("[23:59]   Late  ")).toEqual({ hour: 23, minute: 59, label: "Late" });
  });

  it("names a reminder with only a time", () => {
    expect(reminderOf("[14:30]")?.label).toBe("Reminder");
  });

  it("leaves everything else a plain task", () => {
    for (const text of [
      "Call Sam",
      "Call Sam [14:30]",
      "[24:00] Too late",
      "[14:60] No such minute",
      "[14:3] One digit",
      "[14:30]Call",
      "[1430] No colon",
      "[x] done",
      "[ ] open",
    ]) {
      expect(reminderOf(text), text).toBeNull();
    }
  });

  it("shows a time with two digits", () => {
    expect(timeText({ hour: 9, minute: 5, label: "" })).toBe("09:05");
  });
});

describe("lastTime", () => {
  const reminder = { hour: 14, minute: 30, label: "x" };

  it("is today once the time has come", () => {
    expect(lastTime(at(17, 14, 30), reminder)).toBe(at(17, 14, 30));
    expect(lastTime(at(17, 20, 0), reminder)).toBe(at(17, 14, 30));
  });

  it("is yesterday before it, also across the end of a month", () => {
    expect(lastTime(at(17, 9, 0), reminder)).toBe(at(16, 14, 30));
    expect(lastTime(new Date(2026, 11, 1, 9, 0).getTime(), reminder)).toBe(
      new Date(2026, 10, 30, 14, 30).getTime(),
    );
  });
});

describe("untilNextMinute", () => {
  it("is a moment past the next whole minute", () => {
    const wait = untilNextMinute(at(17, 14, 29, 40));
    expect(wait).toBeGreaterThan(20_000);
    expect(wait).toBeLessThan(21_000);
    expect(untilNextMinute(at(17, 14, 30, 0))).toBeGreaterThan(60_000);
  });
});

describe("judge", () => {
  const tasks = [open("Plain task"), open("[14:30] Call Sam")];

  it("waits before the time and does not ring", () => {
    const found = judge(tasks, "n1", at(17, 14, 29, 59), {});
    expect(found.ring).toBe(false);
    expect(found.standing).toEqual([null, "waiting"]);
    expect(found.rung).toEqual({});
  });

  it("rings when the time comes, once, and stays due", () => {
    const first = judge(tasks, "n1", at(17, 14, 30, 1), {});
    expect(first.ring).toBe(true);
    expect(first.standing).toEqual([null, "due"]);
    const next = judge(tasks, "n1", at(17, 14, 31, 1), first.rung);
    expect(next.ring).toBe(false);
    expect(next.standing).toEqual([null, "due"]);
    // Later in the day, with nothing new: still due, still quiet.
    const late = judge(tasks, "n1", at(17, 20, 0), next.rung);
    expect(late.ring).toBe(false);
    expect(late.standing).toEqual([null, "due"]);
  });

  it("rings a time that passed up to ten minutes ago, as after a sleep", () => {
    expect(judge(tasks, "n1", at(17, 14, 40), {}).ring).toBe(true);
    expect(judge(tasks, "n1", at(17, 14, 30) + CATCH_UP_MS + 1000, {}).ring).toBe(false);
    // Past that, it is not due: it will ring at its next time.
    expect(judge(tasks, "n1", at(17, 15, 0), {}).standing).toEqual([null, "waiting"]);
  });

  it("rings again at the same time the next day if it is still open", () => {
    const first = judge(tasks, "n1", at(17, 14, 30, 5), {});
    const day = judge(tasks, "n1", at(18, 14, 30, 5), first.rung);
    expect(day.ring).toBe(true);
    expect(day.standing).toEqual([null, "due"]);
  });

  it("does not ring a ticked reminder, and forgets it so that running it again starts afresh", () => {
    const rang = judge(tasks, "n1", at(17, 14, 30, 5), {});
    const ticked = judge([open("Plain task"), done("[14:30] Call Sam")], "n1", at(17, 14, 35), rang.rung);
    expect(ticked.ring).toBe(false);
    expect(ticked.standing).toEqual([null, null]);
    expect(ticked.rung).toEqual({});
    // Un-ticked again half an hour later: not due until its next time.
    const again = judge(tasks, "n1", at(17, 15, 0), ticked.rung);
    expect(again.ring).toBe(false);
    expect(again.standing).toEqual([null, "waiting"]);
  });

  it("keeps the reminders of one Focus apart from another's, and by their words", () => {
    const rang = judge(tasks, "n1", at(17, 14, 30, 5), {});
    expect(judge(tasks, "n2", at(17, 14, 31), rang.rung).ring).toBe(true);
    const other = [open("[14:30] Call Pat")];
    expect(judge(other, "n1", at(17, 14, 31), rang.rung).ring).toBe(true);
  });

  it("rings once for several reminders due together", () => {
    const two = [open("[14:30] One"), open("[14:30] Two")];
    const found = judge(two, "n1", at(17, 14, 30, 2), {});
    expect(found.ring).toBe(true);
    expect(found.standing).toEqual(["due", "due"]);
    expect(judge(two, "n1", at(17, 14, 31), found.rung).ring).toBe(false);
  });

  it("drops what it rang for long ago", () => {
    const old: Rung = { "n1|08:00|Old": at(10, 8, 0) };
    expect(judge([], "n1", at(17, 12, 0), old).rung).toEqual({});
  });

  it("does not change what it was given", () => {
    const before: Rung = {};
    judge(tasks, "n1", at(17, 14, 30, 1), before);
    expect(before).toEqual({});
  });
});

describe("standings", () => {
  it("reads without ringing", () => {
    const rung = { "n1|14:30|Call Sam": at(17, 14, 30) };
    expect(standings([open("[14:30] Call Sam"), done("[14:30] Call Sam")], "n1", at(17, 15, 0), rung)).toEqual([
      "due",
      null,
    ]);
  });
});
