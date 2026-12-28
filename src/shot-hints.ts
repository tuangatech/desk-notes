// What the editor's buttons say when the pointer rests on them, and the one-key shortcuts of its
// tools. One table: a new tool, colour or size adds a line here and an element with
// `data-hint="<id>"` in shot.html (technical design 17.5). No DOM and no Tauri.

export type Hint = {
  id: string;
  label: string;
  /** The key of the shortcut, as it is written on a keyboard ("C", "Esc"). */
  key?: string;
  /** The shortcut needs Cmd (Mac) or Ctrl (Windows) with its key. */
  command?: boolean;
  shift?: boolean;
  /** The key alone chooses the tool of this id. */
  tool?: boolean;
};

export const HINTS: readonly Hint[] = [
  { id: "select", label: "Select and move", key: "V", tool: true },
  { id: "arrow", label: "Arrow", key: "A", tool: true },
  { id: "rect", label: "Rectangle", key: "R", tool: true },
  { id: "text", label: "Text", key: "T", tool: true },
  { id: "number", label: "Number", key: "N", tool: true },
  { id: "red", label: "Red" },
  { id: "yellow", label: "Yellow" },
  { id: "green", label: "Green" },
  { id: "blue", label: "Blue" },
  { id: "black", label: "Black" },
  { id: "white", label: "White" },
  { id: "small", label: "Small" },
  { id: "medium", label: "Medium" },
  { id: "large", label: "Large" },
  { id: "width", label: "Line width" },
  { id: "dash", label: "Dashes" },
  { id: "copy", label: "Copy the picture", key: "C", command: true },
  { id: "save", label: "Save as a PNG", key: "S", command: true },
  { id: "undo", label: "Undo", key: "Z", command: true },
  { id: "redo", label: "Redo", key: "Z", command: true, shift: true },
  { id: "close", label: "Close", key: "Esc" },
];

/** The shortcut as the platform writes it: ⌘C on a Mac, Ctrl+C elsewhere. */
export function shortcutText(hint: Hint, mac: boolean): string {
  const key = hint.key ?? "";
  if (!hint.command) return key;
  if (mac) return `${hint.shift ? "⇧" : ""}⌘${key}`;
  return `Ctrl+${hint.shift ? "Shift+" : ""}${key}`;
}

/** The words of a tooltip: "Arrow (A)", "Copy the picture (⌘C)". */
export function hintText(hint: Hint, mac: boolean): string {
  return hint.key ? `${hint.label} (${shortcutText(hint, mac)})` : hint.label;
}

/** The tool a key alone chooses, or null. */
export function toolOfKey(key: string): string | null {
  const wanted = key.toUpperCase();
  return HINTS.find((hint) => hint.tool && hint.key === wanted)?.id ?? null;
}
