// The list rules copied from Andy (the cases of `test_sticky_bullets` in Andy's
// tests/test_features.py), and the key handler that applies them.
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";

// Read as text and run the way the page runs it: a script that is given `window`.
import source from "../public/sticky-list.js?raw";
import { listKeys } from "../src/editor";

const page = {} as Window;

beforeAll(() => {
  new Function("window", source)(page);
});

afterEach(() => vi.unstubAllGlobals());

/** [text, caret, what Enter does: [from, to, insert], or null for a plain newline] */
const ENTER: [string, number, [number, number, string] | null][] = [
  ["- milk", 6, [6, 6, "\n- "]],
  [" - milk", 7, [7, 7, "\n - "]],
  ["    - deep", 10, [10, 10, "\n    - "]],
  ["\t- tab", 6, [6, 6, "\n\t- "]],
  ["* star", 6, [6, 6, "\n* "]],
  ["• dot", 5, [5, 5, "\n• "]],
  // Enter on an empty item ends the list.
  ["- ", 2, [0, 2, ""]],
  ["a\n- ", 4, [2, 4, ""]],
  ["  - ", 4, [0, 4, ""]],
  ["- a\n- b", 3, [3, 3, "\n- "]],
  // In the middle, the rest moves to the new item.
  ["- milk", 3, [3, 3, "\n- "]],
  // Inside or before the marker, and on lines that are not lists.
  ["- milk", 1, null],
  ["- milk", 0, null],
  ["-5 degrees", 10, null],
  ["--- ", 4, null],
  ["hello", 5, null],
  ["- a\n", 4, null],
  ["", 0, null],
  // The caret counts UTF-16 units, as the browser does.
  ["- Hà Nội 🍜", 11, [11, 11, "\n- "]],
  // Numbered lists. Later items are not renumbered.
  ["1. milk", 7, [7, 7, "\n2. "]],
  ["9. x", 4, [4, 4, "\n10. "]],
  ["  3) c", 6, [6, 6, "\n  4) "]],
  ["2. ", 3, [0, 3, ""]],
  ["1. a\n2. b", 4, [4, 4, "\n2. "]],
  ["1. milk", 4, [4, 4, "\n2. "]],
  ["3. x", 1, null],
  ["1.5 liters", 10, null],
  ["2024. Plan", 10, null],
  ["1.", 2, null],
];

/** [from, to, insert, new selection start, new selection end] */
type Moved = [number, number, string, number, number];

/** [text, selection start, end, Shift held, what Tab does; null leaves the key alone] */
const TAB: [string, number, number, boolean, Moved | "unchanged" | null][] = [
  ["- a", 3, 3, false, [0, 3, "  - a", 5, 5]],
  ["  - a", 5, 5, true, [0, 5, "- a", 3, 3]],
  ["- a", 1, 1, true, "unchanged"],
  ["\t- a", 4, 4, true, [0, 4, "- a", 3, 3]],
  [" - a", 4, 4, true, [0, 4, "- a", 3, 3]],
  ["    - a", 7, 7, true, [0, 7, "  - a", 5, 5]],
  ["1. a", 4, 4, false, [0, 4, "  1. a", 6, 6]],
  ["* a", 2, 2, false, [0, 3, "  * a", 4, 4]],
  ["hello", 5, 5, false, null],
  ["hello", 5, 5, true, null],
  ["x\n- a", 0, 0, false, null],
  ["x\n- a\n- b", 5, 5, false, [2, 5, "  - a", 7, 7]],
  ["- a\n- b\n- c", 0, 7, false, [0, 7, "  - a\n  - b", 2, 11]],
  ["  - a\n  - b", 0, 11, true, [0, 11, "- a\n- b", 0, 7]],
  ["- a\n- b\n", 0, 4, false, [0, 3, "  - a", 2, 6]],
  ["- a\n\n- b", 0, 8, false, [0, 8, "  - a\n\n  - b", 2, 12]],
  ["", 0, 0, false, null],
];

describe("Enter", () => {
  it.each(ENTER)("on %j at %i", (text, caret, wanted) => {
    const edit = page.StickyList.enterAction(text, caret);
    expect(edit && [edit.from, edit.to, edit.insert]).toEqual(wanted);
  });
});

describe("Tab", () => {
  it.each(TAB)("on %j from %i to %i, Shift %s", (text, start, end, outdent, wanted) => {
    const edit = page.StickyList.indentAction(text, start, end, outdent);
    const got =
      edit === null
        ? null
        : "unchanged" in edit
          ? "unchanged"
          : [edit.from, edit.to, edit.insert, edit.selStart, edit.selEnd];
    expect(got).toEqual(wanted);
  });
});

describe("the key handler", () => {
  /** A note holding `value`, the caret at its end, and no undo support from the browser. */
  function setup(value: string, readOnly = false) {
    vi.stubGlobal("window", page);
    vi.stubGlobal("document", { execCommand: () => false });
    let onKey: (event: object) => void = () => {};
    const editor = {
      value,
      readOnly,
      selectionStart: value.length,
      selectionEnd: value.length,
      addEventListener: (_: string, listener: (event: object) => void) => {
        onKey = listener;
      },
      setSelectionRange(start: number, end: number) {
        this.selectionStart = start;
        this.selectionEnd = end;
      },
      setRangeText(text: string) {
        this.value =
          this.value.slice(0, this.selectionStart) + text + this.value.slice(this.selectionEnd);
        this.selectionStart = this.selectionEnd = this.selectionStart + text.length;
      },
      dispatchEvent: vi.fn(),
    };
    listKeys(editor as unknown as HTMLTextAreaElement);
    const press = (key: string, held: object = {}) => {
      const event = { key, keyCode: 0, preventDefault: vi.fn(), ...held };
      onKey(event);
      return event;
    };
    return { editor, press };
  }

  it("continues a list and reports the change, so that it is saved", () => {
    const { editor, press } = setup("- milk");
    expect(press("Enter").preventDefault).toHaveBeenCalled();
    expect(editor.value).toBe("- milk\n- ");
    expect(editor.dispatchEvent).toHaveBeenCalledTimes(1);
  });

  it.each([
    ["Shift", { shiftKey: true }],
    ["Ctrl", { ctrlKey: true }],
    ["Cmd", { metaKey: true }],
    ["Alt", { altKey: true }],
    ["a character being composed", { isComposing: true }],
    ["an input method key", { keyCode: 229 }],
  ])("leaves Enter alone with %s", (_, held) => {
    const { editor, press } = setup("- milk");
    expect(press("Enter", held).preventDefault).not.toHaveBeenCalled();
    expect(editor.value).toBe("- milk");
  });

  it("leaves Enter over a selection alone", () => {
    const { editor, press } = setup("- milk");
    editor.selectionStart = 2;
    expect(press("Enter").preventDefault).not.toHaveBeenCalled();
  });

  it.each(["Enter", "Tab"])("does nothing on %s when the note is read only", (key) => {
    const { editor, press } = setup("- milk", true);
    expect(press(key).preventDefault).not.toHaveBeenCalled();
    expect(editor.value).toBe("- milk");
  });
});
