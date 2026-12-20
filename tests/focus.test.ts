// The tasks of a Focus and its limits while it is typed in. The rules themselves are Andy's
// (public/sticky-focus.js) and are tested there; these check how the app uses them.
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

// Read as text and run the way the page runs them: scripts that are given `window`.
import focusRules from "../public/sticky-focus.js?raw";
import listRules from "../public/sticky-list.js?raw";
import settingsPage from "../notes.html?raw";
import keptByRust from "../src-tauri/src/settings.rs?raw";
import { limitTyping } from "../src/limits";
import { appendEdit, lengthAt, tasksOf, without } from "../src/tasks";

const page = {} as Window;

beforeAll(() => {
  new Function("window", listRules)(page);
  new Function("window", focusRules)(page);
});

beforeEach(() => vi.stubGlobal("window", page));
afterEach(() => vi.unstubAllGlobals());

const cards = (text: string) => tasksOf(text).map(({ text, done }) => [text, done]);

describe("the cards of a Focus", () => {
  it("is one for each line with something left after its marker", () => {
    expect(cards("Reply to Sam\n\n- Stretch\n2) Email\n  [ ] Water")).toEqual([
      ["Reply to Sam", false],
      ["Stretch", false],
      ["Email", false],
      ["Water", false],
    ]);
    expect(tasksOf("a\n\nb").map((task) => task.line)).toEqual([0, 2]);
  });

  it("is none for a line that holds only a marker", () => {
    expect(cards("[ ] \n- \n1. \n[x]\n   ")).toEqual([]);
  });

  it("knows a done task by the tick at the start of its line", () => {
    expect(cards("[x] Stretch\n- [X] Email\n[ ] Water\nBuy [x] pens\n[x]done")).toEqual([
      ["Stretch", true],
      ["Email", true],
      ["Water", false],
      ["Buy [x] pens", false],
      ["[x]done", false],
    ]);
  });

  it("keeps accents and emoji whole", () => {
    // "Việt" typed as letters followed by their marks.
    const decomposed = "Việt".normalize("NFD");
    expect(cards(`- ${decomposed} 👍`)).toEqual([["Việt 👍", false]]);
  });

  it("counts the task on the cursor's line, and nothing on a line that is none", () => {
    const text = "[ ] Stretch\n\n[ ] ";
    expect(lengthAt(text, 0)).toBe(7);
    expect(lengthAt(text, 11)).toBe(7);
    expect(lengthAt(text, 12)).toBe(0);
    expect(lengthAt(text, text.length)).toBe(0);
  });
});

class Editor extends EventTarget {
  value = "";
  selectionEnd = 0;
  setSelectionRange(_from: number, to: number): void {
    this.selectionEnd = to;
  }
}

describe("typing in a Focus", () => {
  /** An editor holding `text`, its limits, and what was left for the listener that saves. */
  function make(text: string, active = true, limits = { chars: 10 }) {
    const editor = new Editor();
    editor.value = text;
    const typing = limitTyping(editor as unknown as HTMLTextAreaElement, () => active, limits);
    const saved: string[] = [];
    editor.addEventListener("input", () => saved.push(editor.value));
    const type = (value: string, more: { inputType?: string; isComposing?: boolean } = {}) => {
      editor.value = value;
      editor.selectionEnd = value.length;
      editor.dispatchEvent(Object.assign(new Event("input"), more));
    };
    return { editor, typing, saved, type };
  }

  it("undoes a character past the limit, and saves nothing", () => {
    const { editor, saved, type } = make("1234567890");
    type("12345678901");
    expect(editor.value).toBe("1234567890");
    expect(saved).toEqual([]);
  });

  it("cuts a paste where the limit is reached, and saves what is left", () => {
    const { editor, saved, type } = make("");
    type("abcdefghij-and more");
    expect(editor.value).toBe("abcdefghij");
    expect(saved).toEqual(["abcdefghij"]);
  });

  it("takes any number of tasks", () => {
    const { editor, type } = make("a\nb\nc\n");
    type("a\nb\nc\nd");
    expect(editor.value).toBe("a\nb\nc\nd");
    const many = Array.from({ length: 200 }, (_, at) => `task ${at}`).join("\n");
    type(many);
    expect(editor.value).toBe(many);
  });

  it("takes a change of the length at once, and cuts nothing for a shorter one", () => {
    const limits = { chars: 30 };
    const { editor, type } = make("b\nc\na task of some length", true, limits);
    limits.chars = 10;
    type("b\nc\na task of some length!");
    expect(editor.value).toBe("b\nc\na task of some length");
    type("b\nc\na task of some");
    expect(editor.value).toBe("b\nc\na task of some");
  });

  it("leaves a note alone", () => {
    const { editor, type } = make("", false);
    type("a long line, past any limit\nb\nc\nd\ne");
    expect(editor.value).toBe("a long line, past any limit\nb\nc\nd\ne");
  });

  it("waits for the end of a composition, then saves what it cut", () => {
    const { editor, saved, type } = make("123456789");
    editor.dispatchEvent(new Event("compositionstart"));
    type("123456789ab", { isComposing: true });
    expect(editor.value).toBe("123456789ab");
    editor.dispatchEvent(new Event("compositionend"));
    expect(editor.value).toBe("123456789a");
    expect(saved.at(-1)).toBe("123456789a");
  });

  it("does not block undo", () => {
    const { editor, type } = make("");
    type("longer than the limit", { inputType: "historyUndo" });
    expect(editor.value).toBe("longer than the limit");
  });

  it("starts from text the app put there, which is never cut", () => {
    const { editor, typing, type } = make("");
    editor.value = "text from a computer with higher limits";
    typing.reset();
    type("text from a computer with higher limit");
    expect(editor.value).toBe("text from a computer with higher limit");
    type("text from a computer with higher limits!");
    expect(editor.value).toBe("text from a computer with higher limit");
  });
});

describe("the settings of Focus", () => {
  // Rust refuses a value it does not offer, so the page must offer the same.
  it.each([
    ["minutes", "MINUTES"],
    ["chars", "CHARS"],
  ])("offers for %s what Rust accepts, with its default chosen", (name, constant) => {
    const offered = new RegExp(`const ${constant}: \\[u8; \\d\\] = \\[([\\d, ]+)\\]`).exec(keptByRust)?.[1];
    const chosen = new RegExp(`FocusSettings \\{[^}]*?\\b${name}: (\\d+),`).exec(keptByRust)?.[1];
    const box = new RegExp(`<select id="focus-${name}">([\\s\\S]*?)</select>`).exec(settingsPage)?.[1] ?? "";
    const values = [...box.matchAll(/value="(\d+)"/g)].map((option) => option[1]);
    expect(values).toEqual(offered?.split(", "));
    expect(/value="(\d+)" selected/.exec(box)?.[1]).toBe(chosen);
  });
});

describe("a line added at the end", () => {
  const added = (text: string) => {
    const edit = appendEdit(text, "Stretch");
    return text.slice(0, edit.from) + edit.insert + text.slice(edit.to);
  };

  it("is on a line of its own", () => {
    expect(added("")).toBe("Stretch");
    expect(added("Email")).toBe("Email\nStretch");
    expect(added("Email\n")).toBe("Email\nStretch");
    expect(added("[x] Email\n\n")).toBe("[x] Email\n\nStretch");
  });
});

describe("the lines Clear done removes", () => {
  it("takes whole lines and leaves the others as they were", () => {
    expect(without("[x] a\nb\n\n[x] c\nd", [{ line: 0 }, { line: 3 }])).toBe("b\n\nd");
    expect(without("a\n[x] b\n", [{ line: 1 }])).toBe("a\n");
    expect(without("[x] a", [{ line: 0 }])).toBe("");
  });
});
