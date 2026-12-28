import { describe, expect, it } from "vitest";

import { HINTS, hintText, shortcutText, toolOfKey } from "../src/shot-hints";

const hint = (id: string) => {
  const found = HINTS.find((one) => one.id === id);
  if (!found) throw new Error(id);
  return found;
};

describe("hint text", () => {
  it("writes Cmd for a Mac and Ctrl elsewhere", () => {
    expect(hintText(hint("copy"), true)).toBe("Copy the picture (⌘C)");
    expect(hintText(hint("copy"), false)).toBe("Copy the picture (Ctrl+C)");
    expect(hintText(hint("save"), true)).toBe("Save as a PNG (⌘S)");
    expect(hintText(hint("save"), false)).toBe("Save as a PNG (Ctrl+S)");
  });

  it("writes Shift for redo", () => {
    expect(shortcutText(hint("redo"), true)).toBe("⇧⌘Z");
    expect(shortcutText(hint("redo"), false)).toBe("Ctrl+Shift+Z");
  });

  it("writes a tool's key the same on both", () => {
    expect(hintText(hint("arrow"), true)).toBe("Arrow (A)");
    expect(hintText(hint("arrow"), false)).toBe("Arrow (A)");
  });

  it("has only the label when there is no key", () => {
    expect(hintText(hint("red"), true)).toBe("Red");
  });

  it("has a hint with a unique id each", () => {
    const ids = HINTS.map((one) => one.id);
    expect(new Set(ids).size).toBe(ids.length);
  });
});

describe("tool keys", () => {
  it("chooses a tool by its key, in either case", () => {
    expect(toolOfKey("v")).toBe("select");
    expect(toolOfKey("A")).toBe("arrow");
    expect(toolOfKey("r")).toBe("rect");
    expect(toolOfKey("t")).toBe("text");
    expect(toolOfKey("n")).toBe("number");
  });

  it("knows no other key, and no command key as a tool key", () => {
    expect(toolOfKey("c")).toBeNull();
    expect(toolOfKey("z")).toBeNull();
    expect(toolOfKey("Escape")).toBeNull();
  });
});
