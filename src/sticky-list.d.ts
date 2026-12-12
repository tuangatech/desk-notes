// Types for public/sticky-list.js, which is copied from Andy and sets `window.StickyList`.

export {};

declare global {
  /** Replace `text[from:to]` with `insert`. */
  type ListEdit = { from: number; to: number; insert: string };

  interface Window {
    StickyList: {
      /** Null for a plain newline. */
      enterAction(text: string, pos: number): ListEdit | null;
      /** Null when the key keeps its normal job; `unchanged` when it does nothing. */
      indentAction(
        text: string,
        selStart: number,
        selEnd: number,
        outdent: boolean,
      ): null | { unchanged: true } | (ListEdit & { selStart: number; selEnd: number });
      /** Where the "[" of each checkbox is. */
      boxes(text: string): number[];
      /** The tick or untick of the box on the line at `pos`; null when it has none. */
      toggleAction(text: string, pos: number): ListEdit | null;
    };
  }
}
