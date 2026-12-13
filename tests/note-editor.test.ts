import { EditorState, type Transaction } from "@codemirror/state";
import { describe, expect, it } from "vitest";

import { changeBetween, lineBreak } from "../src/note-editor";

/** The text after Enter at the end of `doc`, and whether the key was used. */
function enter(doc: string, readOnly: boolean) {
  let state = EditorState.create({
    doc,
    selection: { anchor: doc.length },
    extensions: [EditorState.readOnly.of(readOnly)],
  });
  const used = lineBreak({
    state,
    dispatch: (transaction: Transaction) => {
      state = transaction.state;
    },
  });
  return { used, text: state.doc.toString() };
}

describe("the note editor", () => {
  it("breaks the line on Enter, without indenting", () => {
    expect(enter("  one", false)).toEqual({ used: true, text: "  one\n" });
  });

  it("leaves a note that cannot be edited alone, and still takes the key", () => {
    expect(enter("", true)).toEqual({ used: true, text: "" });
    expect(enter("one", true)).toEqual({ used: true, text: "one" });
  });

  it("replaces only what differs in text that arrives", () => {
    const apply = (old: string, now: string) => {
      const { from, to, insert } = changeBetween(old, now);
      expect(old.slice(0, from) + insert + old.slice(to)).toBe(now);
      return { from, to, insert };
    };
    expect(apply("title\nbody", "new\ntitle\nbody")).toEqual({ from: 0, to: 0, insert: "new\n" });
    expect(apply("a [ ] b", "a [x] b")).toEqual({ from: 3, to: 4, insert: "x" });
    expect(apply("aaa", "aa")).toEqual({ from: 2, to: 3, insert: "" });
    apply("", "Tiếng Việt 😎");
    apply("Tiếng Việt 😎", "");
    apply("😎😍", "😎😎😍");
  });
});
