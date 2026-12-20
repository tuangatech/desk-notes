import { describe, expect, it } from "vitest";

import { firstChoice, keyAction } from "../src/clip-keys";

describe("clipboard history keys", () => {
  it("starts on the second text, which is the one usually wanted, or the only one", () => {
    expect(firstChoice(5)).toBe(1);
    expect(firstChoice(2)).toBe(1);
    expect(firstChoice(1)).toBe(0);
    expect(firstChoice(0)).toBe(0);
  });

  it("starts on the first favorite: row 1 is not on the clipboard already there", () => {
    expect(firstChoice(5, "favorites")).toBe(0);
    expect(firstChoice(2, "favorites")).toBe(0);
    expect(firstChoice(0, "favorites")).toBe(0);
  });

  it("moves with Up and Down and wraps around", () => {
    expect(keyAction("ArrowDown", 1, 5)).toEqual({ kind: "move", to: 2 });
    expect(keyAction("ArrowDown", 4, 5)).toEqual({ kind: "move", to: 0 });
    expect(keyAction("ArrowUp", 2, 5)).toEqual({ kind: "move", to: 1 });
    expect(keyAction("ArrowUp", 0, 5)).toEqual({ kind: "move", to: 4 });
  });

  it("picks the chosen row with Enter", () => {
    expect(keyAction("Enter", 3, 5)).toEqual({ kind: "pick", index: 3 });
    expect(keyAction("Enter", 9, 5)).toEqual({ kind: "pick", index: 4 });
  });

  it("picks a row by its number, when there is one", () => {
    expect(keyAction("1", 3, 5)).toEqual({ kind: "pick", index: 0 });
    expect(keyAction("5", 0, 5)).toEqual({ kind: "pick", index: 4 });
    expect(keyAction("4", 0, 3)).toBeNull();
    expect(keyAction("0", 0, 5)).toBeNull();
  });

  it("closes with Esc, also when there is nothing in the list", () => {
    expect(keyAction("Escape", 0, 5)).toEqual({ kind: "close" });
    expect(keyAction("Escape", 0, 0)).toEqual({ kind: "close" });
  });

  it("does nothing else, and nothing at all with an empty list", () => {
    expect(keyAction("a", 0, 5)).toBeNull();
    expect(keyAction("Enter", 0, 0)).toBeNull();
    expect(keyAction("ArrowDown", 0, 0)).toBeNull();
    expect(keyAction("1", 0, 0)).toBeNull();
  });

  it("switches the tab with Tab, Left and Right, also with nothing listed", () => {
    expect(keyAction("Tab", 0, 5, "history")).toEqual({ kind: "tab", to: "favorites" });
    expect(keyAction("Tab", 0, 5, "favorites")).toEqual({ kind: "tab", to: "history" });
    expect(keyAction("Tab", 0, 0, "history")).toEqual({ kind: "tab", to: "favorites" });
    expect(keyAction("ArrowRight", 0, 5, "history")).toEqual({ kind: "tab", to: "favorites" });
    expect(keyAction("ArrowLeft", 0, 5, "favorites")).toEqual({ kind: "tab", to: "history" });
    // Already there: nothing.
    expect(keyAction("ArrowLeft", 0, 5, "history")).toBeNull();
    expect(keyAction("ArrowRight", 0, 5, "favorites")).toBeNull();
  });

  it("stars the chosen row with the command key and D, and does nothing else with that key", () => {
    expect(keyAction("d", 3, 5, "history", true)).toEqual({ kind: "star", index: 3 });
    expect(keyAction("D", 9, 5, "favorites", true)).toEqual({ kind: "star", index: 4 });
    expect(keyAction("d", 0, 0, "history", true)).toBeNull();
    expect(keyAction("1", 0, 5, "history", true)).toBeNull();
    expect(keyAction("Enter", 0, 5, "history", true)).toBeNull();
    expect(keyAction("Escape", 0, 5, "history", true)).toBeNull();
    // D alone is not a key of the window.
    expect(keyAction("d", 0, 5, "history")).toBeNull();
  });
});
