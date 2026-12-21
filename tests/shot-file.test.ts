import { describe, expect, it } from "vitest";

import { needsAsking, recordingStem, packFrame, saveName } from "../src/shot-file";

describe("the name a Save dialog starts with", () => {
  it("is the computer's date and time, with a dot between the hour and the minute", () => {
    expect(saveName(new Date(2026, 11, 17, 14, 30, 59))).toBe("Desktop Toolkit 2026-12-17 14.30.png");
  });

  it("pads single digits", () => {
    expect(saveName(new Date(2026, 0, 5, 7, 4))).toBe("Desktop Toolkit 2026-01-05 07.04.png");
  });
});

describe("the pixels handed to Rust", () => {
  it("start with the width and the height, little endian, then the pixels as they are", () => {
    const pixels = new Uint8ClampedArray([1, 2, 3, 255, 4, 5, 6, 255]);
    const bytes = packFrame(2, 1, pixels);
    expect(bytes.byteLength).toBe(8 + 8);
    const view = new DataView(bytes);
    expect(view.getUint32(0, true)).toBe(2);
    expect(view.getUint32(4, true)).toBe(1);
    expect([...new Uint8Array(bytes, 8)]).toEqual([1, 2, 3, 255, 4, 5, 6, 255]);
  });

  it("keeps a width over 255, which does not fit one byte", () => {
    const bytes = packFrame(3024, 1964, new Uint8ClampedArray(0));
    const view = new DataView(bytes);
    expect(view.getUint32(0, true)).toBe(3024);
    expect(view.getUint32(4, true)).toBe(1964);
  });
});

describe("when closing asks", () => {
  it("does not ask about a picture with no marks", () => {
    expect(needsAsking(0, 0, 0)).toBe(false);
    // Marks made and all undone: nothing to lose, although the version moved.
    expect(needsAsking(0, 4, 0)).toBe(false);
  });

  it("asks when marks were made and not copied or saved", () => {
    expect(needsAsking(2, 2, 0)).toBe(true);
  });

  it("does not ask when the marks were copied or saved as they are", () => {
    expect(needsAsking(2, 2, 2)).toBe(false);
  });

  it("asks again when a mark changes after a copy", () => {
    expect(needsAsking(2, 3, 2)).toBe(true);
  });
});

describe("the name of a recording", () => {
  it("is Screen-Record and the computer's date and time, with no spaces or dots", () => {
    expect(recordingStem(new Date(2026, 11, 21, 12, 7))).toBe("Screen-Record-2026-12-21-12-07");
    expect(recordingStem(new Date(2026, 0, 5, 7, 4))).toBe("Screen-Record-2026-01-05-07-04");
  });

  it("is a safe file name once .gif is added", () => {
    expect(`${recordingStem(new Date(2026, 11, 21, 12, 7))}.gif`).toMatch(/^[A-Za-z0-9-]+\.gif$/);
  });
});
