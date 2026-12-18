// Settings: choosing the hotkey of clipboard history by pressing it (functional spec 16.3). Pure,
// so that it is tested.

/** What a key press has to say about the keys. */
export type Press = {
  code: string;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
};

/** Keys that are only modifiers: a press of one alone is not a choice yet. */
const MODIFIER_CODES = /^(Control|Alt|Shift|Meta|OS)(Left|Right)?$/;

/** The keys that can be the last one: letters, digits and F1 to F12. */
const KEY_CODES = /^(Key[A-Z]|Digit[0-9]|F([1-9]|1[0-2]))$/;

export type Chosen =
  /** Only modifiers so far: keep waiting. */
  | { kind: "waiting" }
  /** A key that cannot be used, or no Ctrl, Alt or Cmd with it. */
  | { kind: "refused" }
  /** The hotkey, as the global-shortcut plugin reads it (`Control+Super+KeyV`). */
  | { kind: "chosen"; hotkey: string };

/** What a press makes of the hotkey being chosen. A Cmd or Win key is `Super`. */
export function chooseHotkey(press: Press): Chosen {
  if (MODIFIER_CODES.test(press.code)) return { kind: "waiting" };
  if (!KEY_CODES.test(press.code)) return { kind: "refused" };
  if (!(press.ctrlKey || press.altKey || press.metaKey)) return { kind: "refused" };
  const parts = [
    press.ctrlKey ? "Control" : "",
    press.altKey ? "Alt" : "",
    press.shiftKey ? "Shift" : "",
    press.metaKey ? "Super" : "",
    press.code,
  ].filter(Boolean);
  return { kind: "chosen", hotkey: parts.join("+") };
}
