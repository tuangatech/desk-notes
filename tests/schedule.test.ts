import { describe, expect, it } from "vitest";
import {
  describe as chip,
  last,
  next,
  read,
  type Schedule,
  withYear,
  write,
  yearOf,
} from "../src/schedule";

// Local time. 19 December 2026 is a Saturday.
const at = (year: number, month: number, day: number, hour = 0, minute = 0) =>
  new Date(year, month - 1, day, hour, minute).getTime();
const now = at(2026, 12, 19, 12, 0);

function of(text: string): Schedule {
  const found = read(text);
  if (!found || found === "unreadable") throw new Error(`not read: ${text}`);
  return found.schedule;
}

describe("the table of the functional spec", () => {
  it.each([
    ["[3pm] Call Sam", "15:00"],
    ["[1/15 3pm] Renew passport", "Jan 15 15:00"],
    ["[Fri 3pm] Send timesheet", "every Fri 15:00"],
    ["[Tue Thu 3pm] Standup", "every Tue, Thu 15:00"],
    ["[weekday 3pm] Stretch", "every weekday 15:00"],
    ["[daily 9am] Pills", "every day 09:00"],
    ["[1st 9am] Pay rent", "monthly on the 1st 09:00"],
    ["[yearly 1/15] Mum's birthday", "yearly Jan 15 09:00"],
  ])("reads %s", (line, said) => {
    expect(chip(of(line), now)).toBe(said);
  });
});

describe("reading", () => {
  it("takes the words after the brackets", () => {
    expect(read("[3pm]  Call Sam ")).toMatchObject({ words: "Call Sam" });
    expect(read("[3pm]Call")).toMatchObject({ words: "Call" });
  });

  it("reads a time however it is usually written", () => {
    const time = (text: string) => of(text).time;
    for (const text of ["[3pm]", "[3 PM]", "[3 p.m.]", "[15:00]", "[15.00]", "[ 3:00pm ]"]) {
      expect(time(text), text).toEqual({ hour: 15, minute: 0 });
    }
    expect(time("[12am]")).toEqual({ hour: 0, minute: 0 });
    expect(time("[12:15 AM]")).toEqual({ hour: 0, minute: 15 });
    expect(time("[12pm]")).toEqual({ hour: 12, minute: 0 });
    expect(time("[21 : 25]")).toEqual({ hour: 21, minute: 25 });
  });

  it("takes capitals, commas, small words and either order", () => {
    const standup = of("[Tue Thu 3pm]");
    for (const text of [
      "[every Tuesday and Thursday at 3 PM]",
      "[3pm, tue, thu]",
      "[TUES,THURS 15:00]",
      "[Thu Tue 3pm]",
      "[Tuesdays Thursdays 3pm]",
    ]) {
      expect(of(text), text).toEqual(standup);
    }
    expect(of("[weekdays 3pm]")).toEqual(of("[Mon Tue Wed Thu Fri 3pm]"));
    expect(of("[every day 9am]")).toEqual(of("[daily 9am]"));
  });

  it("reads a date month first, in numbers or by name", () => {
    const renew = of("[1/15 3pm]");
    for (const text of ["[Jan 15 3pm]", "[January 15th, 3pm]", "[3pm Jan. 15]", "[01/15 3pm]"]) {
      expect(of(text), text).toEqual(renew);
    }
    expect(of("[1/15/2027]")).toEqual(of("[Jan 15, 2027]"));
    expect(of("[2/29 9am]")).toMatchObject({ month: 2, day: 29 });
  });

  it("gives a day with no time nine o'clock", () => {
    for (const text of ["[1/15]", "[Fri]", "[daily]", "[1st]", "[yearly 1/15]"]) {
      expect(of(text).time, text).toEqual({ hour: 9, minute: 0 });
    }
  });

  it("marks what looks like a schedule and is not one", () => {
    for (const text of [
      "[Thr 3pm] x",
      "[24:00] x",
      "[13pm] x",
      "[3] x",
      "[2/30 3pm] x",
      "[13/1 3pm] x",
      "[2/29/2027] x",
      "[Fri 1/15] x",
      "[3pm 4pm] x",
      "[daily next] x",
      "[Monday meeting] x",
      "[32nd] x",
      "[yearly 1/15/2027] x",
    ]) {
      expect(read(text), text).toBe("unreadable");
    }
  });

  it("leaves other brackets to the words", () => {
    for (const text of ["[draft] x", "[ ] x", "[x] x", "[] x", "[at] x", "[may] x", "Call [3pm]"]) {
      expect(read(text), text).toBeNull();
    }
  });
});

describe("writing", () => {
  it.each([
    "[3pm]",
    "[9:05am]",
    "[12am]",
    "[12:30pm]",
    "[1/15 3pm]",
    "[1/15/2027 3pm]",
    "[Fri 3pm]",
    "[Tue Thu 3pm]",
    "[Mon Sun 9am]",
    "[weekday 3pm]",
    "[daily 9am]",
    "[1st 9am]",
    "[2nd 9am]",
    "[13th 9am]",
    "[23rd 9am]",
    "[31st 9am]",
    "[yearly 1/15 9am]",
  ])("writes %s as it was read", (text) => {
    expect(write(of(text))).toBe(text);
  });
});

describe("when it falls", () => {
  const both = (text: string, when = now) => [last(when, of(text)), next(when, of(text))];

  it("a time is today or tomorrow", () => {
    expect(both("[3pm]")).toEqual([at(2026, 12, 18, 15), at(2026, 12, 19, 15)]);
    expect(both("[9am]")).toEqual([at(2026, 12, 19, 9), at(2026, 12, 20, 9)]);
    // At the very minute it has come.
    expect(last(at(2026, 12, 19, 15), of("[3pm]"))).toBe(at(2026, 12, 19, 15));
  });

  it("a date is once", () => {
    expect(both("[12/25/2026 3pm]")).toEqual([null, at(2026, 12, 25, 15)]);
    expect(both("[12/1/2026 3pm]")).toEqual([at(2026, 12, 1, 15), null]);
  });

  it("days of the week", () => {
    expect(both("[Tue Thu 3pm]")).toEqual([at(2026, 12, 17, 15), at(2026, 12, 22, 15)]);
    expect(both("[weekday 3pm]")).toEqual([at(2026, 12, 18, 15), at(2026, 12, 21, 15)]);
    expect(both("[Sat 3pm]")).toEqual([at(2026, 12, 12, 15), at(2026, 12, 19, 15)]);
    expect(both("[Sat 9am]")).toEqual([at(2026, 12, 19, 9), at(2026, 12, 26, 9)]);
  });

  it("a day of the month, on the last day of a shorter month", () => {
    expect(both("[1st 9am]")).toEqual([at(2026, 12, 1, 9), at(2027, 1, 1, 9)]);
    const february = at(2027, 2, 10);
    expect(both("[31st 9am]", february)).toEqual([at(2027, 1, 31, 9), at(2027, 2, 28, 9)]);
  });

  it("yearly, also 29 February in a year without it", () => {
    expect(both("[yearly 1/15]")).toEqual([at(2026, 1, 15, 9), at(2027, 1, 15, 9)]);
    expect(next(now, of("[yearly 2/29]"))).toBe(at(2027, 2, 28, 9));
  });
});

describe("the year of a date", () => {
  const yearFor = (text: string, when = now) => {
    const schedule = of(text);
    if (schedule.type !== "date") throw new Error("no date");
    return yearOf(when, schedule);
  };

  it("is that of the next time it falls", () => {
    expect(yearFor("[12/25]")).toBe(2026);
    expect(yearFor("[1/15]")).toBe(2027);
    // Passed ten minutes ago or less is still now.
    expect(yearFor("[12/19 11:50am]")).toBe(2026);
    expect(yearFor("[12/19 11:49am]")).toBe(2027);
    expect(yearFor("[2/29]")).toBe(2028);
  });

  it("is added to the line, and nothing else changes", () => {
    expect(withYear("[1/15 3pm] Renew", now)).toBe("[1/15/2027 3pm] Renew");
    expect(withYear("[3 PM, Jan 15th]  Renew by 1/2", now)).toBe("[3 PM, Jan 15th 2027]  Renew by 1/2");
    expect(withYear("[January 15] x", now)).toBe("[January 15 2027] x");
    expect(withYear("[jan.15 at 3pm] x", now)).toBe("[jan.15 2027 at 3pm] x");
    expect(of(withYear("[Jan 15 3pm] x", now)!)).toMatchObject({ year: 2027 });
    expect(withYear("[every 3 p.m. Jan 15] x", now)).toBe("[every 3 p.m. Jan 15 2027] x");
    expect(withYear("[and 3 pm, Sept 5] x", now)).toBe("[and 3 pm, Sept 5 2027] x");
  });

  it("is added only where it is missing", () => {
    for (const text of ["[1/15/2027] x", "[Jan 15 2027] x", "[3pm] x", "[yearly 1/15] x", "x"]) {
      expect(withYear(text, now), text).toBeNull();
    }
  });
});
