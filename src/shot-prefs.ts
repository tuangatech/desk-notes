// What the editor keeps for next time: the line width and the dashes last chosen. Kept in the
// page's `localStorage`, which takes only text and may be missing, full or hand-edited, so a
// value is checked on the way in and nothing here throws. No DOM and no Tauri: the store is
// given.

import { type Line, PLAIN_LINE, isDash, isLineWidth } from "./marks";

export const KEY = "desknotes.capture.line";

/** The line last chosen, or the plain one if none was kept or what was kept is not understood. */
export function loadLine(store: Pick<Storage, "getItem">): Line {
  try {
    const kept: unknown = JSON.parse(store.getItem(KEY) ?? "null");
    if (typeof kept !== "object" || kept === null) return { ...PLAIN_LINE };
    const { width, dash } = kept as Record<string, unknown>;
    return {
      width: isLineWidth(width) ? width : PLAIN_LINE.width,
      dash: isDash(dash) ? dash : PLAIN_LINE.dash,
    };
  } catch {
    return { ...PLAIN_LINE };
  }
}

/** Keeps the line for next time. A store that refuses is not worth an error. */
export function saveLine(store: Pick<Storage, "setItem">, line: Line): void {
  try {
    store.setItem(KEY, JSON.stringify({ width: line.width, dash: line.dash }));
  } catch {
    // Not kept; the choice still holds until the window closes.
  }
}
