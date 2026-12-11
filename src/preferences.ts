// The colors, and the text size steps. What each note remembers is kept by Rust, in
// settings.json; the page only draws it. No DOM or Tauri imports.

export const DEFAULT_SIZE = 14;
const MIN_SIZE = 10;
const MAX_SIZE = 28;

/**
 * In the order of the swatches.
 *
 * The name is what Andy stores, so it must be 1 to 20 lowercase letters (Andy spec 13.7): a
 * dash, digit or capital is refused with `422` and the pick would never be shared. A new
 * color is `darkblue`, not `dark-blue`. A new color needs, besides a name here: a
 * `:root[data-color]` block and a swatch in styles.css, a swatch in index.html, and a line in
 * `PAPERS` in color.rs. Tests check the name and that those agree.
 */
export const COLORS = ["yellow", "green", "pink", "purple", "blue", "gray", "charcoal"] as const;

export type Color = (typeof COLORS)[number];

/** What Andy accepts as a color name. */
export const COLOR_NAME = /^[a-z]{1,20}$/;

export const isColor = (value: unknown): value is Color =>
  COLORS.some((color) => color === value);

const clamp = (size: number) => Math.min(MAX_SIZE, Math.max(MIN_SIZE, Math.round(size)));

/** The text size after one step bigger or smaller; 0 goes back to the default. */
export function nextSize(size: number, step: -1 | 0 | 1): number {
  return step === 0 ? DEFAULT_SIZE : clamp(size + step);
}
