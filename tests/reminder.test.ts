import { describe, expect, it } from "vitest";
import {
  answered,
  anyOnce,
  chipText,
  comesRound,
  countWords,
  finished,
  isUnread,
  judge,
  keyOf,
  openCount,
  reminderOf,
  type Rung,
  rungOnce,
  standings,
  untilNextMinute,
} from "../src/reminder";

// Local time, so that the tests mean the same in every time zone. 17 December 2026 is a Thursday.
const at = (day: number, hour: number, minute: number, second = 0) =>
  new Date(2026, 11, day, hour, minute, second).getTime();

const open = (text: string) => ({ text, done: false });
const done = (text: string) => ({ text, done: true });

/** Looks at one list at each of these times, and says at which it rang. */
function rings(text: string, ...times: number[]): boolean[] {
  let rung: Rung = {};
  return times.map((now) => {
    const found = judge([open(text)], "n1", now, rung);
    rung = found.rung;
    return found.ring;
  });
}

describe("reminderOf", () => {
  it("is the schedule and the words after it", () => {
    expect(reminderOf("[14:30] Call Sam")).toEqual({
      schedule: { type: "time", time: { hour: 14, minute: 30 } },
      label: "Call Sam",
    });
    expect(reminderOf("[14:30]")?.label).toBe("Reminder");
  });

  it("is null for a plain item and for one that is not read", () => {
    expect(reminderOf("Call Sam")).toBeNull();
    expect(reminderOf("[draft] Letter")).toBeNull();
    expect(reminderOf("[Thr 3pm] Call")).toBeNull();
    expect(isUnread("[Thr 3pm] Call")).toBe(true);
    expect(isUnread("[draft] Letter")).toBe(false);
  });

  it("knows which ones come round by themselves", () => {
    expect(comesRound("[daily 9am] Pills")).toBe(true);
    expect(comesRound("[3pm] Call")).toBe(false);
    expect(comesRound("Call")).toBe(false);
  });
});

describe("the count of a list", () => {
  it("counts the open ones, what comes round among them until it is switched off", () => {
    const tasks = [open("[9:00] Pills"), open("[daily 11am] ABC"), open("Milk")];
    expect(openCount(tasks)).toBe(3);
    expect(openCount([done("[9:00] Pills"), done("[daily 11am] ABC"), open("Milk")])).toBe(1);
  });

  it("says how many are open, and nothing when none is", () => {
    expect(countWords(1)).toBe("1 reminder");
    expect(countWords(2)).toBe("2 reminders");
    expect(countWords(0)).toBe("");
  });
});

describe("what the app ticks by itself", () => {
  const list = (...texts: string[]) =>
    texts.map((text, line) => ({ line, text, done: false }));

  it("is each one-time reminder that has rung, and no repeating one", () => {
    const tasks = list("[9:00] Pills", "[12/17 9:00] Renew", "[daily 9:00] Stretch", "Milk");
    const rung = judge(tasks, "n1", at(17, 9, 0), {}).rung;
    expect(rungOnce(tasks, "n1", rung).map((task) => task.line)).toEqual([0, 1]);
  });

  it("is none before its time", () => {
    const tasks = list("[9:00] Pills");
    const rung = judge(tasks, "n1", at(17, 8, 0), {}).rung;
    expect(rungOnce(tasks, "n1", rung)).toEqual([]);
  });

  it("is not one that was ticked and then taken back", () => {
    const tasks = list("[9:00] Pills");
    let rung = judge(tasks, "n1", at(17, 9, 0), {}).rung;
    rung = judge([{ ...tasks[0]!, done: true }], "n1", at(17, 9, 0, 5), rung).rung;
    const again = judge(tasks, "n1", at(17, 9, 1), rung);
    expect(again.ring).toBe(false);
    expect(rungOnce(tasks, "n1", again.rung)).toEqual([]);
  });

  it("has the done chime after a ring only when one that rang rings once", () => {
    const tasks = list("[9:00] Pills", "[daily 9:00] Stretch", "[10:00] Call");
    const { fresh } = judge(tasks, "n1", at(17, 9, 0), {});
    expect(anyOnce(tasks, "n1", fresh)).toBe(true);
    const repeating = list("[daily 9:00] Stretch", "[10:00] Call");
    const alone = judge(repeating, "n1", at(17, 9, 0), {}).fresh;
    expect(alone).toHaveLength(1);
    expect(anyOnce(repeating, "n1", alone)).toBe(false);
  });
});

describe("what Clear done takes from the Reminders", () => {
  const list = [
    { line: 0, text: "[9:00] Pills", done: true },
    { line: 1, text: "[daily 9:00] Stretch", done: true },
    { line: 2, text: "Milk", done: true },
    { line: 3, text: "[10:00] Call", done: false },
  ];

  it("is every ticked line but a repeating one, which a tick only switches off", () => {
    expect(finished(list).map((task) => task.line)).toEqual([0, 2]);
  });
});

describe("chipText", () => {
  const chip = (text: string, now: number, ticked = false) =>
    chipText(reminderOf(text)!, now, ticked);

  it("says Missed for a date a day or more late, unless it is ticked", () => {
    expect(chip("[12/17/2026 3pm] Renew", at(17, 16, 0))).toBe("Dec 17 15:00");
    expect(chip("[12/16/2026 3pm] Renew", at(17, 16, 0))).toBe("Missed Dec 16 15:00");
    expect(chip("[12/16/2026 3pm] Renew", at(17, 16, 0), true)).toBe("Dec 16 15:00");
    expect(chip("[daily 3pm] Stretch", at(17, 16, 0))).toBe("every day 15:00");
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

describe("a time only", () => {
  it("rings when the time comes, once, and stays due", () => {
    const line = "[14:30] Call Sam";
    expect(
      rings(line, at(17, 14, 29, 59), at(17, 14, 30, 1), at(17, 14, 31), at(17, 20, 0)),
    ).toEqual([false, true, false, false]);
    const rang = judge([open(line)], "n1", at(17, 14, 30, 1), {});
    expect(rang.standing).toEqual(["rang"]);
  });

  it("rings a time that passed up to ten minutes ago, as after a sleep", () => {
    expect(rings("[14:30] Call", at(17, 14, 40))).toEqual([true]);
    expect(rings("[14:30] Call", at(17, 14, 41))).toEqual([false]);
    // Also when it was known before: it waits for its next time.
    expect(rings("[14:30] Call", at(17, 9, 0), at(17, 15, 0))).toEqual([false, false]);
  });

  it("rings again at the same time the next day if it is still open", () => {
    expect(rings("[14:30] Call", at(17, 14, 30), at(18, 14, 30))).toEqual([true, true]);
  });
});

describe("one that repeats", () => {
  it("rings on its days only", () => {
    const times = [at(17, 9, 0), at(18, 9, 0), at(22, 9, 0)];
    // Thursday, Friday, the next Tuesday.
    expect(rings("[Tue Thu 9am] Standup", ...times)).toEqual([true, false, true]);
  });

  it("missed, rings later the same day if it was known before its time", () => {
    expect(rings("[daily 9am] Pills", at(17, 8, 0), at(17, 17, 0))).toEqual([false, true]);
    // Typed or received after its time: it waits for tomorrow.
    expect(rings("[daily 9am] Pills", at(17, 17, 0), at(18, 9, 0))).toEqual([false, true]);
    // Not on a later day.
    expect(rings("[Thu 9am] Report", at(17, 8, 0), at(18, 8, 0))).toEqual([false, false]);
  });

  it("is seen with a click, until it rings again", () => {
    const line = "[daily 9am] Pills";
    const rang = judge([open(line)], "n1", at(17, 9, 0), {});
    const seen = answered(rang.rung, keyOf("n1", reminderOf(line)!));
    expect(standings([open(line)], "n1", seen)).toEqual(["waiting"]);
    expect(judge([open(line)], "n1", at(17, 9, 1), seen).ring).toBe(false);
    expect(judge([open(line)], "n1", at(18, 9, 0), seen).standing).toEqual(["rang"]);
  });

  it("switched off and on again, does not ring late", () => {
    const line = "[daily 9am] Pills";
    let found = judge([open(line)], "n1", at(17, 8, 0), {});
    found = judge([done(line)], "n1", at(17, 8, 30), found.rung);
    expect(found.standing).toEqual([null]);
    found = judge([open(line)], "n1", at(17, 17, 0), found.rung);
    expect(found.ring).toBe(false);
    expect(judge([open(line)], "n1", at(18, 9, 0), found.rung).ring).toBe(true);
  });
});

describe("a date", () => {
  it("rings once on this computer, however late", () => {
    expect(rings("[12/10/2026 3pm] Renew", at(17, 9, 0), at(18, 15, 0))).toEqual([true, false]);
    expect(rings("[12/17/2026 3pm] Renew", at(17, 9, 0), at(17, 15, 0))).toEqual([false, true]);
  });

  it("stays filled until ticked", () => {
    const rang = judge([open("[12/10/2026 3pm] Renew")], "n1", at(17, 9, 0), {});
    expect(rang.standing).toEqual(["rang"]);
    const later = judge([open("[12/10/2026 3pm] Renew")], "n1", at(25, 9, 0), rang.rung);
    expect(later.standing).toEqual(["rang"]);
  });
});

describe("judge", () => {
  const tasks = [open("Plain task"), open("[14:30] Call Sam")];

  it("leaves a plain item alone", () => {
    expect(judge(tasks, "n1", at(17, 9, 0), {}).standing).toEqual([null, "waiting"]);
  });

  it("does not ring a ticked reminder, and keeps what it rang for", () => {
    const rang = judge(tasks, "n1", at(17, 14, 30, 5), {});
    const ticked = judge([done("[14:30] Call Sam")], "n1", at(17, 14, 35), rang.rung);
    expect(ticked.ring).toBe(false);
    expect(ticked.standing).toEqual([null]);
    // Un-ticked inside the ten minutes: not rung again, and no longer filled.
    const again = judge(tasks, "n1", at(17, 14, 36), ticked.rung);
    expect(again.ring).toBe(false);
    expect(again.standing).toEqual([null, "waiting"]);
    expect(judge(tasks, "n1", at(18, 14, 30, 5), again.rung).ring).toBe(true);
  });

  it("names the reminders that rang just now", () => {
    const found = judge([open("[14:30] One"), open("[16:00] Two")], "n1", at(17, 14, 30, 2), {});
    expect(found.fresh).toEqual(["n1|[2:30pm]|One"]);
  });

  it("keeps the reminders of one note apart from another's, and by their words", () => {
    const rang = judge(tasks, "n1", at(17, 14, 30, 5), {});
    expect(judge(tasks, "n2", at(17, 14, 31), rang.rung).ring).toBe(true);
    const other = [open("[14:30] Call Pat")];
    expect(judge(other, "n1", at(17, 14, 31), rang.rung).ring).toBe(true);
  });

  it("forgets what its note no longer holds, and another note's after a long time", () => {
    const rang = judge(tasks, "n1", at(17, 14, 30, 5), {});
    expect(judge([], "n1", at(17, 15, 0), rang.rung).rung).toEqual({});
    expect(judge([], "n2", at(17, 15, 0), rang.rung).rung).toEqual(rang.rung);
    const late = new Date(2028, 5, 1).getTime();
    expect(judge([], "n2", late, rang.rung).rung).toEqual({});
  });

  it("does not change what it was given", () => {
    const before: Rung = {};
    judge(tasks, "n1", at(17, 14, 30, 1), before);
    expect(before).toEqual({});
  });
});
