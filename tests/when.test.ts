import { describe, expect, it } from "vitest";

import { when } from "../src/when";

// Noon UTC, so that the day is the same in nearly every time zone.
const now = new Date("2026-12-11T12:30:00Z");
const time = { hour: "numeric", minute: "2-digit" } as const;

describe("when", () => {
  it("shows the time for a note saved today, read as UTC", () => {
    const at = new Date("2026-12-11T12:02:11Z");
    expect(when("2026-12-11 12:02:11", now, "en-US")).toBe(at.toLocaleTimeString("en-US", time));
  });

  it("shows the date for an earlier day", () => {
    expect(when("2026-12-09 12:00:00", now, "en-US")).toBe("Dec 9");
  });

  it("adds the year when it is not this one", () => {
    expect(when("2025-12-09 12:00:00", now, "en-US")).toBe("Dec 9, 2025");
  });

  it("is empty with no time or one it cannot read", () => {
    expect(when(null, now)).toBe("");
    expect(when("", now)).toBe("");
    expect(when("yesterday", now)).toBe("");
  });
});
