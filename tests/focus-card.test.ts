// The card of a Focus in All notes. What counts as a task is Andy's rule, run as the page runs it.
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import focusRules from "../public/sticky-focus.js?raw";
import listRules from "../public/sticky-list.js?raw";
import type { Clock, Phase } from "../src/clock";
import { focusCard, openOf, reminderCard } from "../src/focus-card";
import { judge } from "../src/reminder";

const page = {} as Window;

beforeAll(() => {
  new Function("window", listRules)(page);
  new Function("window", focusRules)(page);
});

beforeEach(() => vi.stubGlobal("window", page));
afterEach(() => vi.unstubAllGlobals());

const clock = (text: string, line: number, phase: Phase): Clock => ({
  text,
  line,
  total: 60_000,
  left: 30_000,
  endsAt: null,
  phase,
});

const text = "[x] Finish infra change\n[ ] Review comments\n[ ] Email the vendor";

describe("the card of a Focus", () => {
  it("names the first task that is not done, without its box", () => {
    expect(focusCard("[x] Finish infra change", { text, clocks: [] })).toEqual({
      title: "Review comments",
      done: false,
      progress: { done: 1, of: 3 },
      at: null,
    });
  });

  it("names the task whose clock is paused or runs, as the window has it on top", () => {
    const paused = [clock("Email the vendor", 2, "paused")];
    expect(focusCard("", { text, clocks: paused }).title).toBe("Email the vendor");
    const stopped = [clock("Email the vendor", 2, "stopped")];
    expect(focusCard("", { text, clocks: stopped }).title).toBe("Review comments");
  });

  it("says when every task is done", () => {
    expect(focusCard("", { text: "[x] one\n[x] two", clocks: [] })).toEqual({
      title: "All done",
      done: false,
      progress: { done: 2, of: 2 },
      at: null,
    });
  });

  it("has only the first line for a Focus this computer has no copy of", () => {
    expect(focusCard("[x] Finish infra change", null)).toEqual({
      title: "Finish infra change",
      done: true,
      progress: null,
      at: null,
    });
    expect(focusCard("Stretch", null).done).toBe(false);
  });

  it("shows a task that starts with a time as written: a Focus has no reminders", () => {
    expect(focusCard("", { text: "[ ] [14:30] Call Sam\n[ ] Stretch", clocks: [] }).title).toBe(
      "[14:30] Call Sam",
    );
  });

  it("names nothing for a Focus with no task", () => {
    expect(focusCard("", null).title).toBeNull();
    expect(focusCard("[ ]", { text: "[ ] ", clocks: [] }).title).toBeNull();
  });
});

describe("the card of a Reminder", () => {
  const now = new Date(2026, 11, 19, 12, 0).getTime();
  const card = (text: string, rung = {}) => reminderCard("", { text }, "r-1", now, rung);
  /** As this computer knows it when the line was there to ring at nine. */
  const rungFor = (line: string) =>
    judge([{ text: line, done: false }], "r-1", new Date(2026, 11, 19, 9, 0).getTime(), {}).rung;

  it("names the one whose time comes next, today before tomorrow", () => {
    expect(card("[9:00] Pills\n[15:00] Call Sam\nMilk")).toEqual({
      title: "Call Sam",
      done: false,
      progress: { done: 0, of: 3 },
      at: "15:00",
    });
  });

  it("names one that has rung and is still open first", () => {
    expect(card("[9:00] Pills\n[15:00] Call Sam", rungFor("[9:00] Pills"))).toMatchObject({
      title: "Pills",
      at: "09:00",
    });
  });

  it("names an item without a time when no reminder is open", () => {
    expect(card("[x] [15:00] Call Sam\nMilk")).toMatchObject({
      title: "Milk",
      at: null,
      progress: { done: 0, of: 1 },
    });
  });

  it("says nothing when none is open, also with only the first line known", () => {
    const nothing = { title: null, done: false, progress: null, at: null };
    expect(card("[x] [15:00] Call Sam\n[x] Milk")).toEqual(nothing);
    expect(reminderCard("[x] [15:00] Call Sam", null, "r-1", now, {})).toEqual(nothing);
  });

  it("counts one that repeats", () => {
    expect(card("[daily 11am] Stretch").progress).toEqual({ done: 0, of: 1 });
  });

  it("has only the first line without a copy, and nothing for an empty one", () => {
    expect(reminderCard("[15:00] Call Sam", null, "r-1", now, {})).toEqual({
      title: "Call Sam",
      done: false,
      progress: null,
      at: "15:00",
    });
    expect(reminderCard("", null, "r-1", now, {}).title).toBeNull();
  });
});

describe("the tag of a row of My desk", () => {
  const withCopy = (text: string) => ({ text, clocks: [] as Clock[] });

  it("counts the tasks of a Focus that are not done", () => {
    expect(openOf(focusCard("", withCopy(text)), true)).toBe(2);
    expect(openOf(focusCard("", withCopy("[x] One\n[x] Two")), true)).toBe(0);
    expect(openOf(focusCard("", withCopy("[x] One\n[ ] Two\n[ ] Three\n[ ] Four")), true)).toBe(3);
  });

  it("is none for an empty list with its text here, so a check shows", () => {
    expect(openOf(focusCard("", withCopy("")), true)).toBe(0);
    expect(openOf(reminderCard("", withCopy(""), "r-1", Date.now(), {}), true)).toBe(0);
  });

  it("counts the open items of the Reminders, a repeating one included", () => {
    const rows = "[daily 11am] Stretch\n[x] Milk\nCall Sam";
    expect(openOf(reminderCard("", withCopy(rows), "r-1", Date.now(), {}), true)).toBe(2);
  });

  it("cannot tell, so shows no tag and no check, with only the first line", () => {
    expect(openOf(focusCard("[ ] One", null), false)).toBeNull();
    expect(openOf(focusCard("", null), false)).toBeNull();
    expect(openOf(reminderCard("[15:00] Call Sam", null, "r-1", Date.now(), {}), false)).toBeNull();
  });
});
