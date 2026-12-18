import { describe, expect, it } from "vitest";

import { chooseHotkey, type Press } from "../src/clip-hotkey";

const press = (code: string, keys: Partial<Press> = {}): Press => ({
  code,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  metaKey: false,
  ...keys,
});

describe("choosing the hotkey of clipboard history", () => {
  it("waits while only modifiers are down", () => {
    for (const code of ["ControlLeft", "AltRight", "ShiftLeft", "MetaLeft", "OSRight"]) {
      expect(chooseHotkey(press(code, { ctrlKey: true })), code).toEqual({ kind: "waiting" });
    }
  });

  it("writes the keys as the plugin reads them", () => {
    expect(chooseHotkey(press("KeyV", { ctrlKey: true, metaKey: true }))).toEqual({
      kind: "chosen",
      hotkey: "Control+Super+KeyV",
    });
    expect(chooseHotkey(press("Digit7", { altKey: true, shiftKey: true }))).toEqual({
      kind: "chosen",
      hotkey: "Alt+Shift+Digit7",
    });
    expect(chooseHotkey(press("F5", { ctrlKey: true }))).toEqual({ kind: "chosen", hotkey: "Control+F5" });
  });

  it("refuses a key with no Ctrl, Alt or Cmd, which would be taken from every program", () => {
    expect(chooseHotkey(press("KeyV"))).toEqual({ kind: "refused" });
    expect(chooseHotkey(press("KeyV", { shiftKey: true }))).toEqual({ kind: "refused" });
  });

  it("refuses keys that are not a letter, a digit or F1 to F12", () => {
    for (const code of ["Space", "Enter", "Escape", "ArrowUp", "Tab", "Backspace", "F13", "Comma"]) {
      expect(chooseHotkey(press(code, { ctrlKey: true })), code).toEqual({ kind: "refused" });
    }
  });
});
