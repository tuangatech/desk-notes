// Clipboard history window: what a key does (functional spec 16.2). Pure, so that it is tested.

export type Action =
  | { kind: "move"; to: number }
  | { kind: "pick"; index: number }
  | { kind: "close" }
  | null;

/** The row chosen when the window opens: the second text, which is the one usually wanted (the first is on the clipboard already). */
export function firstChoice(count: number): number {
  return count > 1 ? 1 : 0;
}

/** What a key does with `count` rows and the row `selected` chosen. Up and Down wrap around. */
export function keyAction(key: string, selected: number, count: number): Action {
  if (key === "Escape") return { kind: "close" };
  if (count === 0) return null;
  switch (key) {
    case "ArrowDown":
      return { kind: "move", to: (selected + 1) % count };
    case "ArrowUp":
      return { kind: "move", to: (selected - 1 + count) % count };
    case "Enter":
      return { kind: "pick", index: Math.min(Math.max(selected, 0), count - 1) };
  }
  if (/^[1-9]$/.test(key)) {
    const index = Number(key) - 1;
    return index < count ? { kind: "pick", index } : null;
  }
  return null;
}
