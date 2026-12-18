import { describe, expect, it } from "vitest";

import { firstChoice, keyAction } from "../src/clip-keys";

describe("clipboard history keys", () => {
  it("starts on the second text, which is the one usually wanted, or the only one", () => {
    expect(firstChoice(5)).toBe(1);
    expect(firstChoice(2)).toBe(1);
    expect(firstChoice(1)).toBe(0);
    expect(firstChoice(0)).toBe(0);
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
});
