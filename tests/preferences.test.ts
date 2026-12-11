import { describe, expect, it } from "vitest";

import { COLOR_NAME, COLORS, isColor, nextSize } from "../src/preferences";

describe("text size", () => {
  it("steps from 10 to 28 and resets to 14", () => {
    expect(nextSize(14, 1)).toBe(15);
    expect(nextSize(14, -1)).toBe(13);
    expect(nextSize(28, 1)).toBe(28);
    expect(nextSize(10, -1)).toBe(10);
    expect(nextSize(22, 0)).toBe(14);
  });
});

describe("color names", () => {
  // Andy answers 422 to anything else, so a pick with another name would never be shared.
  it.each(COLORS)("%s is 1 to 20 lowercase letters, as Andy takes it", (name) => {
    expect(name).toMatch(COLOR_NAME);
  });

  it("is what Andy accepts", () => {
    for (const name of ["darkblue", "a"]) expect(name).toMatch(COLOR_NAME);
    for (const name of ["dark-blue", "Blue", "blue2", "", "x".repeat(21)]) {
      expect(name).not.toMatch(COLOR_NAME);
    }
  });

  it("knows its own colors only", () => {
    expect(isColor("pink")).toBe(true);
    expect(isColor("plaid")).toBe(false);
    expect(isColor(undefined)).toBe(false);
  });
});
