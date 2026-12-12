// Types for public/sticky-focus.js, which is copied from Andy and sets `window.StickyFocus`.

export {};

declare global {
  /** How many tasks a Focus holds, and how many characters each. */
  type FocusLimits = { tasks: number; chars: number };

  interface Window {
    StickyFocus: {
      /** The length of each task: a line with something left after its marker. */
      taskLengths(text: string): number[];
      /** True when `after` breaks no limit more than `before` already did. */
      allowed(before: string, after: string, limits?: FocusLimits): boolean;
      /** What an edit may leave: typing past a limit undone, a paste cut at it. */
      limit(before: string, after: string, caret: number, limits?: FocusLimits): { text: string; caret: number };
      MAX_TASKS: number;
      MAX_CHARS: number;
    };
  }
}
