// What this laptop remembers apart from the note, in settings.json. No DOM or Tauri imports.

import type { Files } from "./buffer";

const FILE = "settings.json";

const DEFAULT_SIZE = 14;
const MIN_SIZE = 10;
const MAX_SIZE = 28;

/**
 * In the order of the swatches.
 *
 * The name is what Andy stores, so it must be 1 to 20 lowercase letters (Andy spec 13.7): a
 * dash, digit or capital is refused with `422` and the pick would never be shared. A new
 * color is `darkblue`, not `dark-blue`. A new color needs, besides a name here: a
 * `:root[data-color]` block and a swatch in styles.css, and a line in `PAPERS` in color.rs.
 * Tests check the name and that those three agree.
 */
export const COLORS = ["yellow", "green", "pink", "purple", "blue", "gray", "charcoal"] as const;

export type Color = (typeof COLORS)[number];

/** What Andy accepts as a color name. */
export const COLOR_NAME = /^[a-z]{1,20}$/;

export const isColor = (value: unknown): value is Color => COLORS.some((color) => color === value);

export type Preferences = {
  schema: 1;
  pinned: boolean;
  font_size: number;
  color: Color;
  /** This computer has a color of its own to give Andy: it was picked, or kept from before. */
  color_set: boolean;
  /** The picked color is not yet stored in Andy. */
  color_pending: boolean;
};

const defaults = (): Preferences => ({
  schema: 1,
  pinned: true,
  font_size: DEFAULT_SIZE,
  color: "blue",
  color_set: false,
  color_pending: false,
});

const clamp = (size: number) => Math.min(MAX_SIZE, Math.max(MIN_SIZE, Math.round(size)));

/** The text size after one step bigger or smaller; 0 goes back to the default. */
export function nextSize(size: number, step: -1 | 0 | 1): number {
  return step === 0 ? DEFAULT_SIZE : clamp(size + step);
}

/** Null when the file is not ours. A single bad value gets its default. */
export function parsePreferences(json: string): Preferences | null {
  let value: unknown;
  try {
    value = JSON.parse(json);
  } catch {
    return null;
  }
  if (typeof value !== "object" || value === null) return null;
  const { schema, pinned, font_size, color, color_set, color_pending } = value as Record<
    string,
    unknown
  >;
  if (schema !== 1) return null;
  const fallback = defaults();
  return {
    schema,
    pinned: typeof pinned === "boolean" ? pinned : fallback.pinned,
    font_size: typeof font_size === "number" ? clamp(font_size) : fallback.font_size,
    color: isColor(color) ? color : fallback.color,
    // A file from before colors were shared holds a color that was picked, or the default.
    color_set: typeof color_set === "boolean" ? color_set && isColor(color) : isColor(color),
    color_pending: color_pending === true && isColor(color),
  };
}

export class PreferenceStore {
  current = defaults();
  /** False when the file could not be read: writing would replace what was never seen. */
  private writable = false;
  private writing: Promise<void> = Promise.resolve();

  constructor(private readonly files: Files) {}

  /** Never rejects: without the file the defaults serve. */
  async load(): Promise<void> {
    try {
      const json = await this.files.read(FILE);
      const found = json === null ? null : parsePreferences(json);
      if (json !== null && !found) await this.files.setAside(FILE);
      if (found) this.current = found;
      this.writable = true;
    } catch {
      this.writable = false;
    }
  }

  update(change: Partial<Preferences>): Promise<void> {
    this.current = { ...this.current, ...change };
    if (!this.writable) return this.writing;
    // One write at a time, each with what is current when it starts. A lost setting is not
    // worth a retry: the next change writes everything again.
    this.writing = this.writing
      .then(() => this.files.write(FILE, JSON.stringify(this.current)))
      .catch(() => {});
    return this.writing;
  }
}
