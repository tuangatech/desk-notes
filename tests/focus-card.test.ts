// The card of a Focus in All notes. What counts as a task is Andy's rule, run as the page runs it.
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import focusRules from "../public/sticky-focus.js?raw";
import listRules from "../public/sticky-list.js?raw";
import type { Clock, Phase } from "../src/clock";
import { focusCard } from "../src/focus-card";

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
    });
  });

  it("has only the first line for a Focus this computer has no copy of", () => {
    expect(focusCard("[x] Finish infra change", null)).toEqual({
      title: "Finish infra change",
      done: true,
      progress: null,
    });
    expect(focusCard("Stretch", null).done).toBe(false);
  });

  it("names a reminder by what it says, without its time", () => {
    expect(focusCard("", { text: "[ ] [14:30] Call Sam\n[ ] Stretch", clocks: [] }).title).toBe(
      "Call Sam",
    );
    expect(focusCard("[14:30] Call Sam", null).title).toBe("Call Sam");
  });

  it("names nothing for a Focus with no task", () => {
    expect(focusCard("", null).title).toBeNull();
    expect(focusCard("[ ]", { text: "[ ] ", clocks: [] }).title).toBeNull();
  });
});
