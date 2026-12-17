// The clock of a task: starting, pausing, finding its task again after an edit, and ticking it
// at the end.
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import focusRules from "../public/sticky-focus.js?raw";
import listRules from "../public/sticky-list.js?raw";
import {
  type Clock,
  doneEdit,
  followed,
  goneOf,
  leftOf,
  matched,
  paused,
  reopenEdit,
  started,
  timeText,
} from "../src/clock";
import { tasksOf } from "../src/tasks";

const page = {} as Window;

beforeAll(() => {
  new Function("window", listRules)(page);
  new Function("window", focusRules)(page);
});

beforeEach(() => vi.stubGlobal("window", page));
afterEach(() => vi.unstubAllGlobals());

const MINUTE = 60_000;
const TOTAL = 20 * MINUTE;
const NOW = 1_000_000;

/** A clock started on the task at `at` of `text`. */
const run = (text: string, at = 0, clocks: Clock[] = [], now = NOW) =>
  started(clocks, tasksOf(text)[at], TOTAL, now);

const summary = (clocks: Clock[], now = NOW) =>
  clocks.map((clock) => [clock.text, clock.phase, leftOf(clock, now) / MINUTE]);

describe("starting and pausing", () => {
  it("counts down from the task time", () => {
    const clocks = run("Reply");
    expect(summary(clocks, NOW + 5 * MINUTE)).toEqual([["Reply", "running", 15]]);
    expect(leftOf(clocks[0], NOW + 30 * MINUTE)).toBe(0);
  });

  it("keeps the time left over a pause, and goes on from it", () => {
    const stopped = paused(run("Reply"), NOW + 5 * MINUTE);
    expect(summary(stopped, NOW + 60 * MINUTE)).toEqual([["Reply", "paused", 15]]);
    const again = started(stopped, tasksOf("Reply")[0], TOTAL, NOW + 60 * MINUTE);
    expect(summary(again, NOW + 61 * MINUTE)).toEqual([["Reply", "running", 14]]);
  });

  it("fills the dial with the time gone, and goes on from there after a pause", () => {
    const fresh = run("Reply");
    expect(goneOf(fresh[0], NOW)).toBe(0);
    const stopped = paused(fresh, NOW + 5 * MINUTE);
    expect(goneOf(stopped[0], NOW + 60 * MINUTE)).toBe(0.25);
    const again = started(stopped, tasksOf("Reply")[0], TOTAL, NOW + 60 * MINUTE);
    expect(goneOf(again[0], NOW + 70 * MINUTE)).toBe(0.75);
    expect(goneOf(again[0], NOW + 90 * MINUTE)).toBe(1);
  });

  it("stops the other clocks of the note, running or paused, with their time", () => {
    const text = "Reply\nStretch\nEmail";
    let clocks = run(text, 0);
    clocks = run(text, 1, clocks, NOW + 2 * MINUTE);
    clocks = run(text, 2, paused(clocks, NOW + 3 * MINUTE), NOW + 3 * MINUTE);
    expect(summary(clocks, NOW + 3 * MINUTE)).toEqual([
      ["Reply", "stopped", 18],
      ["Stretch", "stopped", 19],
      ["Email", "running", 20],
    ]);
  });
});

describe("a clock and the text", () => {
  const follow = (clocks: Clock[], text: string, before: number) =>
    followed(clocks, tasksOf(text), before);
  const where = (clocks: Clock[]) => clocks.map((clock) => [clock.text, clock.line]);

  it("changes nothing when its task is as it was", () => {
    expect(follow(run("Reply\nStretch", 1), "Reply\nStretch", 2).changed).toBe(false);
  });

  it("stays with its task when lines are added above", () => {
    const next = follow(run("Reply"), "Email\n\nReply", 1);
    expect(where(next.clocks)).toEqual([["Reply", 2]]);
    expect(next.changed).toBe(true);
  });

  it("stays with its task while its text is edited", () => {
    expect(where(follow(run("Reply\nStretch", 1), "Reply\nStretch and", 2).clocks)).toEqual([
      ["Stretch and", 1],
    ]);
  });

  it("goes with its task, not to the one that moves up to its line", () => {
    expect(follow(run("Reply\nStretch"), "Stretch", 2)).toEqual({ clocks: [], changed: true });
  });

  it("takes the task on its own line among two of the same text", () => {
    expect(where(follow(run("Email\nEmail", 1), "Email\nEmail", 2).clocks)).toEqual([
      ["Email", 1],
    ]);
  });

  it("is dropped when its task is done", () => {
    expect(follow(run("Reply"), "[x] Reply", 1).clocks).toEqual([]);
  });

  it("is dropped when its task is edited into a reminder", () => {
    expect(follow(run("Reply"), "[21:25] Reply", 1)).toEqual({ clocks: [], changed: true });
  });

  it("is not given to a reminder by the line it is on", () => {
    const clocks = run("Reply");
    expect(matched(clocks, tasksOf("[21:25] Sleep"), null)).toEqual([undefined]);
  });
});

describe("the end of a clock", () => {
  const ticked = (text: string, at = 0) => {
    const edit = doneEdit(text, tasksOf(text)[at]);
    return text.slice(0, edit.from) + edit.insert + text.slice(edit.to);
  };

  it("fills the box of the task, or puts one before its text", () => {
    expect(ticked("Reply")).toBe("[x] Reply");
    expect(ticked("a\n[ ] Stretch\nb", 1)).toBe("a\n[x] Stretch\nb");
    expect(ticked("  - [ ] Stretch")).toBe("  - [x] Stretch");
    expect(ticked("x\n2) Email", 1)).toBe("x\n2) [x] Email");
    expect(ticked("- Việt 👍")).toBe("- [x] Việt 👍");
    // Typed as letters followed by their marks.
    expect(tasksOf(ticked(`- ${"Việt".normalize("NFD")}`))).toMatchObject([{ done: true }]);
  });

  it("writes the time left in minutes and seconds", () => {
    expect([20 * MINUTE, 9_000, 8_001, 0].map(timeText)).toEqual(["20:00", "0:09", "0:09", "0:00"]);
  });
});

describe("running a done task again", () => {
  const reopened = (text: string, at = 0) => {
    const edit = reopenEdit(text, tasksOf(text)[at]);
    return text.slice(0, edit.from) + edit.insert + text.slice(edit.to);
  };

  it("takes the ticked box out, and leaves the rest of the line", () => {
    expect(reopened("[x] Reply")).toBe("Reply");
    expect(reopened("a\n[x] Stretch\nb", 1)).toBe("a\nStretch\nb");
    expect(reopened("  - [x] Stretch")).toBe("  - Stretch");
    expect(reopened("x\n2) [X] Email", 1)).toBe("x\n2) Email");
    expect(tasksOf(reopened("[x] Reply"))).toMatchObject([{ text: "Reply", done: false }]);
  });

  it("is the reverse of ticking it", () => {
    const text = "- Việt 👍";
    const edit = doneEdit(text, tasksOf(text)[0]);
    const ticked = text.slice(0, edit.from) + edit.insert + text.slice(edit.to);
    expect(reopened(ticked)).toBe(text);
  });
});
