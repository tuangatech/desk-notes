// Clipboard history window: what a key does (functional spec 16.2 and 16.7). Pure, so that it is tested.

import type { ClipTab } from "./api";

export type Action =
  | { kind: "move"; to: number }
  | { kind: "pick"; index: number }
  | { kind: "star"; index: number }
  | { kind: "tab"; to: ClipTab }
  | { kind: "close" }
  | null;

/**
 * The row chosen when a list is shown. In History it is the second text, the one usually wanted
 * (the first is on the clipboard already); in Favorites it is the first.
 */
export function firstChoice(count: number, tab: ClipTab = "history"): number {
  return tab === "history" && count > 1 ? 1 : 0;
}

/**
 * What a key does with `count` rows and the row `selected` chosen on `tab`. Up and Down wrap
 * around. `command` is the key of the system held down (Cmd on a Mac, Ctrl on Windows): with it
 * only D does anything, and stars the chosen row.
 */
export function keyAction(key: string, selected: number, count: number, tab: ClipTab = "history", command = false): Action {
  if (command) {
    return key.toLowerCase() === "d" && count > 0 ? { kind: "star", index: clamp(selected, count) } : null;
  }
  switch (key) {
    case "Escape":
      return { kind: "close" };
    case "Tab":
      return { kind: "tab", to: tab === "history" ? "favorites" : "history" };
    case "ArrowLeft":
      return tab === "history" ? null : { kind: "tab", to: "history" };
    case "ArrowRight":
      return tab === "favorites" ? null : { kind: "tab", to: "favorites" };
  }
  if (count === 0) return null;
  switch (key) {
    case "ArrowDown":
      return { kind: "move", to: (selected + 1) % count };
    case "ArrowUp":
      return { kind: "move", to: (selected - 1 + count) % count };
    case "Enter":
      return { kind: "pick", index: clamp(selected, count) };
  }
  if (/^[1-9]$/.test(key)) {
    const index = Number(key) - 1;
    return index < count ? { kind: "pick", index } : null;
  }
  return null;
}

function clamp(index: number, count: number): number {
  return Math.min(Math.max(index, 0), count - 1);
}
