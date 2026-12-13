// The typing box of a Note: CodeMirror, which can give the first line the size of a heading
// while the note stays one plain text (functional spec 13.2). It offers what the rest of the
// app uses of a textarea. A Focus keeps the textarea.

import { history, historyKeymap, insertNewline, standardKeymap } from "@codemirror/commands";
import {
  Annotation,
  Compartment,
  EditorState,
  type StateCommand,
  Transaction,
} from "@codemirror/state";
import { Decoration, EditorView, keymap, placeholder } from "@codemirror/view";

import type { TextBox } from "./editor";

/** Text the app put there: it was not typed, so there is no "input" for it. */
const fromApp = Annotation.define<boolean>();

/** The first line. It starts at 0 whatever the text, so the mark never has to move. */
const heading = EditorView.decorations.of(
  Decoration.set([Decoration.line({ class: "cm-heading" }).range(0)]),
);

/** A box is the three characters "[ ]" or "[x]". */
const BOX_LENGTH = 3;

/**
 * Enter breaks the line and no more, as in a textarea: the list rules add the rest. The
 * command of CodeMirror does not look whether the note is read only, so this does.
 */
export const lineBreak: StateCommand = (target) =>
  target.state.readOnly || insertNewline(target);

/** What to replace to make `old` into `now`: only what differs. */
export function changeBetween(old: string, now: string) {
  let from = 0;
  while (from < old.length && old[from] === now[from]) from++;
  let kept = 0;
  const most = Math.min(old.length, now.length) - from;
  while (kept < most && old[old.length - 1 - kept] === now[now.length - 1 - kept]) kept++;
  return { from, to: old.length - kept, insert: now.slice(from, now.length - kept) };
}

export function noteEditor(host: HTMLElement, styleNonce: string) {
  const inputs = new EventTarget();
  const access = new Compartment();
  const hint = new Compartment();

  const view = new EditorView({
    parent: host,
    state: EditorState.create({
      extensions: [
        // The page allows no style element but one with this number.
        EditorView.cspNonce.of(styleNonce),
        history(),
        keymap.of([
          { key: "Enter", run: lineBreak, shift: lineBreak },
          ...historyKeymap,
          ...standardKeymap,
        ]),
        EditorView.lineWrapping,
        EditorView.contentAttributes.of({ "aria-label": "Note" }),
        heading,
        access.of(EditorState.readOnly.of(true)),
        hint.of([]),
        EditorView.updateListener.of((update) => {
          const typed = update.transactions.some((tr) => tr.docChanged && !tr.annotation(fromApp));
          if (typed) inputs.dispatchEvent(new Event("input"));
        }),
      ],
    }),
  });

  const text = () => view.state.doc.toString();
  const inside = (at: number) => Math.max(0, Math.min(at, view.state.doc.length));
  let hinted = "";

  const box = {
    get value(): string {
      return text();
    },
    set value(next: string) {
      const old = text();
      const now = next.replace(/\r\n?/g, "\n");
      if (now === old) return;
      // Only what differs is replaced, so the cursor and undo are not thrown about.
      view.dispatch({
        changes: changeBetween(old, now),
        annotations: [fromApp.of(true), Transaction.addToHistory.of(false)],
      });
    },
    get readOnly(): boolean {
      return view.state.readOnly;
    },
    set readOnly(locked: boolean) {
      view.dispatch({ effects: access.reconfigure(EditorState.readOnly.of(locked)) });
    },
    get placeholder(): string {
      return hinted;
    },
    set placeholder(words: string) {
      hinted = words;
      view.dispatch({ effects: hint.reconfigure(words === "" ? [] : placeholder(words)) });
    },
    get scrollTop(): number {
      return view.scrollDOM.scrollTop;
    },
    set scrollTop(top: number) {
      view.scrollDOM.scrollTop = top;
    },
    get selectionStart(): number {
      return view.state.selection.main.from;
    },
    get selectionEnd(): number {
      return view.state.selection.main.to;
    },
    get selectionDirection(): "forward" | "backward" {
      const { anchor, head } = view.state.selection.main;
      return anchor > head ? "backward" : "forward";
    },
    setSelectionRange(from: number, to: number, direction?: string): void {
      const [anchor, head] = direction === "backward" ? [to, from] : [from, to];
      view.dispatch({ selection: { anchor: inside(anchor), head: inside(head) } });
    },
    /** As typing over the selection: it can be undone. */
    replaceSelection(words: string): void {
      view.dispatch(view.state.replaceSelection(words), { userEvent: "input", scrollIntoView: true });
    },
    focus(): void {
      view.focus();
    },
    addEventListener<K extends keyof HTMLElementEventMap>(
      type: K,
      listener: (event: HTMLElementEventMap[K]) => void,
    ): void {
      if (type === "input") inputs.addEventListener(type, listener as EventListener);
      // Captured: the app's keys come before the editor's, which leaves alone what was used.
      else view.dom.addEventListener(type, listener as EventListener, true);
    },
  } satisfies TextBox;

  return {
    box,
    /** Where the pointer is drawn over. */
    surface: view.contentDOM as HTMLElement,
    /** The position of the checkbox under the pointer, or null. */
    boxAt(event: MouseEvent): number | null {
      if (view.state.readOnly) return null;
      const under = window.StickyList.boxes(text()).find((at) => {
        const first = view.coordsAtPos(at, 1);
        const last = view.coordsAtPos(at + BOX_LENGTH, -1);
        return (
          first !== null &&
          last !== null &&
          event.clientY >= first.top &&
          event.clientY < last.bottom &&
          event.clientX >= first.left &&
          event.clientX < last.right
        );
      });
      return under ?? null;
    },
    /** The text size has changed: the lines are measured again. */
    measure(): void {
      view.requestMeasure();
    },
  };
}
