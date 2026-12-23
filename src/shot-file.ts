// What the editor hands over when a picture is copied or saved. No DOM, no Tauri.

const two = (n: number): string => String(n).padStart(2, "0");

/** The computer's date and time as a file name holds it: `2026-12-21-14-42`. */
const stamp = (now: Date): string =>
  `${now.getFullYear()}-${two(now.getMonth() + 1)}-${two(now.getDate())}-${two(now.getHours())}-${two(now.getMinutes())}`;

/** The name of a recording, without its ending: `Screen-Record-2026-12-21-12-07`. No spaces and no
 * dots, so that no program has to quote or encode it. */
export const recordingStem = (now: Date): string => `Screen-Record-${stamp(now)}`;

/** A saved picture, named as a recording is: `Screen-Capture-2026-12-21-14-42.png`. */
export const saveName = (now: Date): string => `Screen-Capture-${stamp(now)}.png`;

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
