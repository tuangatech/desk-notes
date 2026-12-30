import { describe, expect, it } from "vitest";

import { overhang } from "../src/rec-fit";

describe("overhang", () => {
  it("is what a page of a window 799 px wide at 150 % reaches past it", () => {
    expect(overhang(800 / 1.5, 799 / 1.5)).toBeCloseTo(2 / 3);
  });

  it("is nothing where the page fits", () => {
    expect(overhang(534, 801 / 1.5)).toBe(0);
  });

  it("is nothing while the page or the window has the older size", () => {
    expect(overhang(600, 533)).toBe(0);
    expect(overhang(533, 600)).toBe(0);
  });
});
