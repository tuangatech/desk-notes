// The limit of a Focus while it is typed in: typing past the characters of a task is undone and
// a paste is cut, by public/sticky-focus.js, as on Andy's page. There is no limit on how many
// tasks. Text from elsewhere is never cut.

/** The textarea of a Focus, or the box of "+ Focus". */
type Box = HTMLElement & {
  value: string;
  selectionEnd: number | null;
  setSelectionRange(start: number, end: number): void;
};

/**
 * Listen before whatever saves the text: an edit of which nothing is left stops there.
 */
export function limitTyping(
  editor: Box,
  active: () => boolean,
  limits: { chars: number },
) {
  /** The text before the edit under way. */
  let kept = editor.value;
  // Vietnamese Telex and similar: the text is left alone until the composition ends.
  let composing = false;

  /** Cuts the edit back to what is allowed; true when nothing of it is left. */
  function check(): boolean {
    const fit = window.StickyFocus.limit(kept, editor.value, editor.selectionEnd ?? editor.value.length, {
      tasks: Infinity,
      chars: limits.chars,
    });
    const cut = fit.text !== editor.value;
    if (cut) {
      editor.value = fit.text;
      editor.setSelectionRange(fit.caret, fit.caret);
    }
    const nothing = cut && fit.text === kept;
    kept = fit.text;
    return nothing;
  }

  editor.addEventListener("compositionstart", () => {
    composing = true;
  });
  editor.addEventListener("compositionend", () => {
    composing = false;
    if (!active()) return;
    const typed = editor.value;
    check();
    // The input events of the composition have passed: what was cut is saved by another.
    if (editor.value !== typed) editor.dispatchEvent(new Event("input", { bubbles: true }));
  });
  editor.addEventListener("input", (event) => {
    const { isComposing, inputType } = event as InputEvent;
    if (composing || isComposing) return;
    // Undo only brings back what was there.
    if (!active() || inputType === "historyUndo" || inputType === "historyRedo") {
      kept = editor.value;
      return;
    }
    if (check()) event.stopImmediatePropagation();
  });

  return {
    /** The text was put there by the app, not typed. */
    reset(): void {
      kept = editor.value;
    },
  };
}
