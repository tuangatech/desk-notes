// Draws the marks of the picture editor on a 2D canvas context, in pixels of the picture. The
// same code draws the editor and, later, the copy and the saved file (technical design 17.5).

import {
  COLOR_VALUES,
  HANDLE_POINTS,
  LINE_SPACING,
  type Mark,
  type Metrics,
  DASH_PATTERNS,
  handlesOf,
  haloOf,
  strokeOf,
  textBounds,
  textHeight,
} from "./marks";

/** How far the outline of a text reaches beyond its letters, in points. */
const HALO_POINTS = 1;

export const FONT_FAMILY = 'system-ui, -apple-system, "Segoe UI", sans-serif';

/** The font of a text of this height in pixels: the system's, bold. */
export const fontOf = (height: number): string => `bold ${height}px ${FONT_FAMILY}`;

/** What the marks need to know about sizes: a point is `unit` pixels, text is measured on `ctx`. */
export function metricsOf(ctx: CanvasRenderingContext2D, unit: number): Metrics {
  return {
    unit,
    measure: (line, height) => {
      ctx.save();
      ctx.font = fontOf(height);
      const width = ctx.measureText(line).width;
      ctx.restore();
      return width;
    },
  };
}

/** Where a line of text starts, down from the text's top: the line's own height is 1.25 times the
 * letters', and the letters sit in the middle of it, as in a text box of the page. */
const leading = (height: number): number => (height * (LINE_SPACING - 1)) / 2;

/** A soft shadow under what is drawn next, so that a mark of the picture's own colour, or a white
 * one, still stands out. Sized in points like the marks. */
export function shadowOn(ctx: CanvasRenderingContext2D, unit: number): void {
  ctx.shadowColor = "rgb(0 0 0 / 60%)";
  ctx.shadowBlur = 4 * unit;
  ctx.shadowOffsetX = 0;
  ctx.shadowOffsetY = 2 * unit;
}

export function shadowOff(ctx: CanvasRenderingContext2D): void {
  ctx.shadowColor = "transparent";
  ctx.shadowBlur = 0;
  ctx.shadowOffsetY = 0;
}

/** The thickness and dashes of a mark's line. A dashed line has square ends, so that its dashes
 * are as long as they are said to be. */
function lineStyle(ctx: CanvasRenderingContext2D, mark: Extract<Mark, { kind: "arrow" | "rect" }>, unit: number): void {
  const stroke = strokeOf(mark) * unit;
  const pattern = DASH_PATTERNS[mark.dash];
  ctx.lineWidth = stroke;
  ctx.lineCap = pattern.length === 0 ? "round" : "butt";
  ctx.setLineDash(pattern.map((part) => part * stroke));
}

function drawArrow(ctx: CanvasRenderingContext2D, mark: Extract<Mark, { kind: "arrow" }>, unit: number): void {
  const stroke = strokeOf(mark) * unit;
  const length = Math.hypot(mark.to.x - mark.from.x, mark.to.y - mark.from.y);
  if (length === 0) return;
  const angle = Math.atan2(mark.to.y - mark.from.y, mark.to.x - mark.from.x);
  // The head is five line widths long, but not smaller than a thin line's or bigger than a thick
  // one's would look right, and never longer than the arrow.
  const head = Math.min(Math.max(5 * stroke, 12 * unit), 30 * unit, length);
  const base = { x: mark.to.x - Math.cos(angle) * head * 0.8, y: mark.to.y - Math.sin(angle) * head * 0.8 };
  const color = COLOR_VALUES[mark.color];
  ctx.strokeStyle = color;
  ctx.fillStyle = color;
  shadowOn(ctx, unit);
  lineStyle(ctx, mark, unit);
  ctx.beginPath();
  ctx.moveTo(mark.from.x, mark.from.y);
  ctx.lineTo(base.x, base.y);
  ctx.stroke();
  // The head is always solid.
  ctx.setLineDash([]);
  const wing = head * 0.45;
  const side = { x: -Math.sin(angle) * wing, y: Math.cos(angle) * wing };
  const back = { x: mark.to.x - Math.cos(angle) * head, y: mark.to.y - Math.sin(angle) * head };
  ctx.beginPath();
  ctx.moveTo(mark.to.x, mark.to.y);
  ctx.lineTo(back.x + side.x, back.y + side.y);
  ctx.lineTo(back.x - side.x, back.y - side.y);
  ctx.closePath();
  ctx.fill();
  shadowOff(ctx);
}

/** Draws the marks in order. A mark whose id is `skip` is left out (its text is being typed). */
export function drawMarks(
  ctx: CanvasRenderingContext2D,
  marks: readonly Mark[],
  unit: number,
  skip: number | null = null,
): void {
  ctx.save();
  for (const mark of marks) {
    if (mark.id === skip) continue;
    const color = COLOR_VALUES[mark.color];
    if (mark.kind === "arrow") {
      drawArrow(ctx, mark, unit);
    } else if (mark.kind === "rect") {
      // The fill is light, so what is under the rectangle still shows.
      ctx.globalAlpha = 0.2;
      ctx.fillStyle = color;
      ctx.fillRect(mark.x, mark.y, mark.w, mark.h);
      ctx.globalAlpha = 1;
      // The shadow is of the outline only; the light fill has none.
      shadowOn(ctx, unit);
      ctx.strokeStyle = color;
      lineStyle(ctx, mark, unit);
      ctx.lineJoin = "round";
      ctx.strokeRect(mark.x, mark.y, mark.w, mark.h);
      ctx.setLineDash([]);
      shadowOff(ctx);
    } else {
      // No shadow: it muddies the letters. A thin outline of a contrasting colour is drawn first
      // and the letters over it; half of the outline's width is hidden under the letters.
      const height = textHeight(mark.size, unit);
      ctx.font = fontOf(height);
      ctx.textBaseline = "top";
      ctx.lineJoin = "round";
      ctx.lineWidth = 2 * HALO_POINTS * unit;
      ctx.strokeStyle = haloOf(mark.color);
      ctx.fillStyle = color;
      mark.text.split("\n").forEach((line, row) => {
        const top = mark.y + row * height * LINE_SPACING + leading(height);
        ctx.strokeText(line, mark.x, top);
        ctx.fillText(line, mark.x, top);
      });
    }
  }
  ctx.restore();
}

/** The frame and grips of the selected mark, on top of the picture. Not part of a saved picture. */
export function drawSelection(ctx: CanvasRenderingContext2D, mark: Mark, metrics: Metrics): void {
  const { unit } = metrics;
  ctx.save();
  ctx.lineWidth = unit;
  ctx.strokeStyle = "#1f6fbd";
  ctx.setLineDash([4 * unit, 3 * unit]);
  if (mark.kind === "rect") {
    ctx.strokeRect(mark.x - 3 * unit, mark.y - 3 * unit, mark.w + 6 * unit, mark.h + 6 * unit);
  } else if (mark.kind === "text") {
    const box = textBounds(mark, metrics);
    ctx.strokeRect(box.x - 3 * unit, box.y - 3 * unit, box.w + 6 * unit, box.h + 6 * unit);
  }
  ctx.setLineDash([]);
  ctx.fillStyle = "#fff";
  for (const { at } of handlesOf(mark)) {
    ctx.beginPath();
    ctx.arc(at.x, at.y, HANDLE_POINTS * unit * 0.8, 0, Math.PI * 2);
    ctx.fill();
    ctx.stroke();
  }
  ctx.restore();
}

/** A light glow on the mark under the pointer, to show that a press there takes hold of it. */
export function drawHover(ctx: CanvasRenderingContext2D, mark: Mark, metrics: Metrics): void {
  const { unit } = metrics;
  ctx.save();
  ctx.strokeStyle = "rgb(150 150 150 / 45%)";
  if (mark.kind === "arrow") {
    ctx.lineWidth = (strokeOf(mark) + 6) * unit;
    ctx.lineCap = "round";
    ctx.beginPath();
    ctx.moveTo(mark.from.x, mark.from.y);
    ctx.lineTo(mark.to.x, mark.to.y);
    ctx.stroke();
  } else {
    const box = mark.kind === "rect" ? mark : textBounds(mark, metrics);
    ctx.lineWidth = 2 * unit;
    ctx.lineJoin = "round";
    ctx.strokeRect(box.x - 3 * unit, box.y - 3 * unit, box.w + 6 * unit, box.h + 6 * unit);
  }
  ctx.restore();
}
