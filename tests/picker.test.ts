import { describe, expect, it } from "vitest";

import { DENIED, FAILED, captureNote } from "../src/capture-reply";
import { SMALLEST, between, fractionsOf, pixelsOf, tooSmall } from "../src/picker";

const page = { width: 1512, height: 982 };

describe("the picker's drag", () => {
  it("is the same rectangle in any direction", () => {
    const a = between({ x: 100, y: 200 }, { x: 500, y: 600 }, page);
    const b = between({ x: 500, y: 600 }, { x: 100, y: 200 }, page);
    const c = between({ x: 100, y: 600 }, { x: 500, y: 200 }, page);
    expect(a).toEqual({ left: 100, top: 200, width: 400, height: 400 });
    expect(b).toEqual(a);
    expect(c).toEqual(a);
  });

  it("stays on the page when the pointer leaves it", () => {
    const rect = between({ x: 1400, y: 900 }, { x: 1700, y: 1200 }, page);
    expect(rect).toEqual({ left: 1400, top: 900, width: 112, height: 82 });
    const other = between({ x: 100, y: 100 }, { x: -50, y: -50 }, page);
    expect(other).toEqual({ left: 0, top: 0, width: 100, height: 100 });
  });

  it("is sent as fractions of the page", () => {
    const fractions = fractionsOf({ left: 378, top: 245.5, width: 756, height: 491 }, page);
    expect(fractions).toEqual({ x: 0.25, y: 0.25, w: 0.5, h: 0.5 });
  });

  it("is counted in the pixels of the picture, twice the points on a Retina screen", () => {
    const rect = { left: 100, top: 100, width: 400, height: 300 };
    expect(pixelsOf(rect, page, { width: 3024, height: 1964 })).toEqual({ width: 800, height: 600 });
    expect(pixelsOf(rect, page, { width: 1512, height: 982 })).toEqual({ width: 400, height: 300 });
  });

  it("is a click when it is under 8 pixels of the picture on a side", () => {
    expect(SMALLEST).toBe(8);
    expect(tooSmall({ width: 7, height: 300 })).toBe(true);
    expect(tooSmall({ width: 300, height: 7 })).toBe(true);
    expect(tooSmall({ width: 8, height: 8 })).toBe(false);
    // A drag of 4 points on a Retina screen is 8 pixels.
    const rect = { left: 10, top: 10, width: 4, height: 4 };
    expect(tooSmall(pixelsOf(rect, page, { width: 3024, height: 1964 }))).toBe(false);
  });
});

describe("what All notes says about a capture", () => {
  it("says what to do when the permission is missing, with the button", () => {
    expect(captureNote({ status: "denied" })).toEqual({ text: DENIED, settings: true });
    expect(DENIED).toContain("Screen Recording");
    expect(DENIED).toContain("quit and open it again");
  });

  it("says it could not capture", () => {
    expect(captureNote({ status: "failed" })).toEqual({ text: FAILED, settings: false });
  });

  it("says nothing while the picker opens or when one is already open", () => {
    expect(captureNote({ status: "ready", id: 1 })).toBeNull();
    expect(captureNote({ status: "busy" })).toBeNull();
  });
});
