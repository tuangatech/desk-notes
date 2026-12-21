// What the editor hands over when a picture is copied or saved. No DOM, no Tauri.

const two = (n: number): string => String(n).padStart(2, "0");

/** The name a Save dialog starts with, without its ending: `Desktop Toolkit 2026-12-17 14.30`, in the
 * computer's time (a `:` is not allowed in a file name on Windows, so the time has a dot). */
export function fileStem(now: Date): string {
  const day = `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}`;
  return `Desktop Toolkit ${day} ${two(now.getHours())}.${two(now.getMinutes())}`;
}

/** The name of a recording, without its ending: `Screen-Record-2026-12-21-12-07`. No spaces and no
 * dots, so that no program has to quote or encode it. */
export function recordingStem(now: Date): string {
  const day = `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}`;
  return `Screen-Record-${day}-${two(now.getHours())}-${two(now.getMinutes())}`;
}

/** A saved picture: `Desktop Toolkit 2026-12-17 14.30.png`. */
export const saveName = (now: Date): string => `${fileStem(now)}.png`;

/** Pixels as Rust takes them (`parse_frame`): width and height as 32-bit little-endian numbers,
 * then four bytes for each pixel (red, green, blue, alpha), row by row. */
export function packFrame(width: number, height: number, pixels: Uint8ClampedArray): ArrayBuffer {
  const bytes = new ArrayBuffer(8 + pixels.length);
  const header = new DataView(bytes);
  header.setUint32(0, width, true);
  header.setUint32(4, height, true);
  new Uint8ClampedArray(bytes, 8).set(pixels);
  return bytes;
}

/** Closing asks first when there are marks that have not been copied or saved since they last
 * changed (spec 15.2). A picture with no marks, or marks already copied, closes at once. */
export function needsAsking(markCount: number, version: number, cleanVersion: number): boolean {
  return markCount > 0 && version !== cleanVersion;
}
