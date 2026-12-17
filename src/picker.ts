// The maths of the capture picker: a drag on the still picture, as an area. No DOM, no Tauri.

export type Point = { x: number; y: number };
export type Size = { width: number; height: number };
/** In pixels of the page, from its top left corner. */
export type Rect = { left: number; top: number; width: number; height: number };
/** As fractions of the picture's width and height, which is what Rust takes. */
export type Area = { x: number; y: number; w: number; h: number };

/** The smallest area worth keeping, in pixels of the picture on each side (as in Rust). */
export const SMALLEST = 8;

const clamp = (value: number, low: number, high: number): number =>
  Math.min(Math.max(value, low), high);

/** The rectangle between two points, in whichever direction it was dragged, kept on the page. */
export function between(a: Point, b: Point, page: Size): Rect {
  const left = clamp(Math.min(a.x, b.x), 0, page.width);
  const right = clamp(Math.max(a.x, b.x), 0, page.width);
  const top = clamp(Math.min(a.y, b.y), 0, page.height);
  const bottom = clamp(Math.max(a.y, b.y), 0, page.height);
  return { left, top, width: right - left, height: bottom - top };
}

/** The rectangle as fractions of the page, which shows the whole picture. */
export function fractionsOf(rect: Rect, page: Size): Area {
  return {
    x: rect.left / page.width,
    y: rect.top / page.height,
    w: rect.width / page.width,
    h: rect.height / page.height,
  };
}

/** The rectangle in pixels of the picture itself (on a Retina screen, twice the points). */
export function pixelsOf(rect: Rect, page: Size, picture: Size): Size {
  return {
    width: Math.round((rect.width / page.width) * picture.width),
    height: Math.round((rect.height / page.height) * picture.height),
  };
}

/** A drag this small is a click: it cancels. */
export function tooSmall(pixels: Size): boolean {
  return pixels.width < SMALLEST || pixels.height < SMALLEST;
}
