// Draws the marks of the picture editor on a 2D canvas context, in pixels of the picture. The
// same code draws the editor and, later, the copy and the saved file (technical design 17.5).

import {
  COLOR_VALUES,
  HANDLE_POINTS,
  LINE_SPACING,
  type Mark,
  type Metrics,
  STROKE_POINTS,
  handlesOf,
  textBounds,
  textHeight,
} from "./marks";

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

function drawArrow(ctx: CanvasRenderingContext2D, mark: Extract<Mark, { kind: "arrow" }>, unit: number): void {
  const stroke = STROKE_POINTS * unit;
  const length = Math.hypot(mark.to.x - mark.from.x, mark.to.y - mark.from.y);
  if (length === 0) return;
  const angle = Math.atan2(mark.to.y - mark.from.y, mark.to.x - mark.from.x);
  // The head is five line widths long, but never longer than the arrow.
  const head = Math.min(5 * stroke, length);
  const base = { x: mark.to.x - Math.cos(angle) * head * 0.8, y: mark.to.y - Math.sin(angle) * head * 0.8 };
  const color = COLOR_VALUES[mark.color];
  ctx.strokeStyle = color;
  ctx.fillStyle = color;
  ctx.lineWidth = stroke;
  ctx.lineCap = "round";
  ctx.beginPath();
  ctx.moveTo(mark.from.x, mark.from.y);
  ctx.lineTo(base.x, base.y);
  ctx.stroke();
  const wing = head * 0.45;
  const side = { x: -Math.sin(angle) * wing, y: Math.cos(angle) * wing };
  const back = { x: mark.to.x - Math.cos(angle) * head, y: mark.to.y - Math.sin(angle) * head };
  ctx.beginPath();
  ctx.moveTo(mark.to.x, mark.to.y);
  ctx.lineTo(back.x + side.x, back.y + side.y);
  ctx.lineTo(back.x - side.x, back.y - side.y);
  ctx.closePath();
  ctx.fill();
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
      ctx.strokeStyle = color;
      ctx.lineWidth = STROKE_POINTS * unit;
      ctx.lineJoin = "round";
      ctx.strokeRect(mark.x, mark.y, mark.w, mark.h);
    } else {
      const height = textHeight(mark.size, unit);
      ctx.font = fontOf(height);
      ctx.fillStyle = color;
      ctx.textBaseline = "top";
      mark.text.split("\n").forEach((line, row) => {
        ctx.fillText(line, mark.x, mark.y + row * height * LINE_SPACING + leading(height));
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
  ctx.strokeStyle = "rgb(31 111 189 / 55%)";
  if (mark.kind === "arrow") {
    ctx.lineWidth = (STROKE_POINTS + 6) * unit;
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
