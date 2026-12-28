// The marks of the picture editor: arrows, rectangles, text and numbered circles, and what can be
// done to them.
// No DOM and no Tauri (technical design 17.5). Everything is in pixels of the picture; how big a
// mark looks is `unit` (picture pixels for each point of the screen, 2 on a Retina screen), so a
// mark has the same look on every screen and in the saved picture.

export type Point = { x: number; y: number };

export type Color = "red" | "yellow" | "green" | "blue" | "black" | "white";
export const COLORS: readonly Color[] = ["red", "yellow", "green", "blue", "black", "white"];
/** What each colour looks like. */
export const COLOR_VALUES: Record<Color, string> = {
  red: "#e5322d",
  yellow: "#f5c400",
  green: "#1fa24a",
  blue: "#1f6fe5",
  black: "#111111",
  white: "#ffffff",
};

/** Colours that are pale on most pictures: their text gets a dark outline, the others a white one. */
export const LIGHT_COLORS: readonly Color[] = ["yellow", "white"];
/** The colour of the thin outline around each letter of a text, so that it reads on any picture. */
export const haloOf = (color: Color): string => (LIGHT_COLORS.includes(color) ? "#1b1b1b" : "#ffffff");
/** The ring of a numbered circle: white, except around a white circle, where it is a light gray
 * (a dark outline was too harsh on a disc). The number inside stays `haloOf`. */
export const ringOf = (color: Color): string => (color === "white" ? "#e2e2e2" : "#ffffff");

export type TextSize = "small" | "medium" | "large";
export const TEXT_SIZES: readonly TextSize[] = ["small", "medium", "large"];
/** The height of a line of text, in points. */
export const TEXT_POINTS: Record<TextSize, number> = { small: 16, medium: 24, large: 36 };
/** The distance between the lines of a text, as a part of its height. */
export const LINE_SPACING = 1.25;
/** How wide a numbered circle is, in points. */
export const NUMBER_POINTS: Record<TextSize, number> = { small: 22, medium: 28, large: 40 };

/** How thick an arrow's line and a rectangle's edge are: a name, so that it is the same on every
 * screen and can be kept. */
export type LineWidth = "thin" | "medium" | "thick";
export const LINE_WIDTHS: readonly LineWidth[] = ["thin", "medium", "thick"];
/** The thickness of each, in points. */
export const LINE_POINTS: Record<LineWidth, number> = { thin: 2, medium: 3, thick: 5 };

export type Dash = "solid" | "dash" | "dashdot";
export const DASHES: readonly Dash[] = ["solid", "dash", "dashdot"];
/** Each dash style as lengths of dash and gap, in line widths; none is a solid line. */
export const DASH_PATTERNS: Record<Dash, readonly number[]> = {
  solid: [],
  dash: [4, 3],
  dashdot: [4, 2.5, 1, 2.5],
};

/** What an arrow's line or a rectangle's edge looks like. */
export type Line = { width: LineWidth; dash: Dash };
/** What a mark has until another is chosen. */
export const PLAIN_LINE: Line = { width: "medium", dash: "solid" };

export const isLineWidth = (value: unknown): value is LineWidth => LINE_WIDTHS.some((one) => one === value);
export const isDash = (value: unknown): value is Dash => DASHES.some((one) => one === value);

/** The thickness of a mark's line, in points. */
export const strokeOf = (mark: { width: LineWidth }): number => LINE_POINTS[mark.width];
/** A drag shorter than this, in points, makes no arrow and no rectangle. */
export const SMALLEST_POINTS = 8;
/** How far from an arrow's line a click still counts as on it, in points. */
const REACH_POINTS = 6;
/** The size of a handle's grip, as a radius in points. */
export const HANDLE_POINTS = 6;

export type Arrow = Line & { id: number; kind: "arrow"; color: Color; from: Point; to: Point };
/** `x` and `y` are the top left corner; `w` and `h` are never negative. */
export type Box = Line & { id: number; kind: "rect"; color: Color; x: number; y: number; w: number; h: number };
export type Text = { id: number; kind: "text"; color: Color; x: number; y: number; text: string; size: TextSize };
/** A numbered circle; `x` and `y` are its middle. Its number is not kept: see `numberOf`. */
export type Badge = { id: number; kind: "number"; color: Color; x: number; y: number; size: TextSize };
export type Mark = Arrow | Box | Text | Badge;

/** What a mark's size depends on: how big a point is, and how wide a line of text is. */
export type Metrics = {
  unit: number;
  /** The width in pixels of one line of text at a height in pixels (the canvas knows). */
  measure: (line: string, height: number) => number;
};

/** The parts of a mark that can be dragged to resize it. */
export type Handle = "from" | "to" | "nw" | "ne" | "sw" | "se";

export function distance(a: Point, b: Point): number {
  return Math.hypot(a.x - b.x, a.y - b.y);
}

/** How far `p` is from the segment between `a` and `b`. */
export function distanceToSegment(p: Point, a: Point, b: Point): number {
  const dx = b.x - a.x;
  const dy = b.y - a.y;
  const squared = dx * dx + dy * dy;
  if (squared === 0) return distance(p, a);
  const along = Math.max(0, Math.min(1, ((p.x - a.x) * dx + (p.y - a.y) * dy) / squared));
  return distance(p, { x: a.x + along * dx, y: a.y + along * dy });
}

// --- Making marks ---

/** An arrow from a drag, or null for a drag too short to mean it. */
export function arrowOf(
  id: number,
  color: Color,
  from: Point,
  to: Point,
  unit: number,
  line: Line = PLAIN_LINE,
): Arrow | null {
  return distance(from, to) < SMALLEST_POINTS * unit ? null : { id, kind: "arrow", color, ...line, from, to };
}

/** A rectangle between two opposite corners, in whichever direction they were dragged, or null
 * when both of its sides are too short to mean it. */
export function boxOf(
  id: number,
  color: Color,
  a: Point,
  b: Point,
  unit: number,
  line: Line = PLAIN_LINE,
): Box | null {
  const w = Math.abs(a.x - b.x);
  const h = Math.abs(a.y - b.y);
  if (Math.max(w, h) < SMALLEST_POINTS * unit) return null;
  return { id, kind: "rect", color, ...line, x: Math.min(a.x, b.x), y: Math.min(a.y, b.y), w, h };
}

/** A text, or null when it has nothing but white space in it. */
export function textOf(id: number, color: Color, at: Point, text: string, size: TextSize): Text | null {
  return text.trim() === "" ? null : { id, kind: "text", color, x: at.x, y: at.y, text, size };
}

export function badgeOf(id: number, color: Color, at: Point, size: TextSize): Badge {
  return { id, kind: "number", color, x: at.x, y: at.y, size };
}

/** The point nearest to `p` that is `margin` within the picture: a numbered circle left outside
 * would be a number that the saved picture does not have. In a picture narrower than two margins
 * it is the middle. */
export function inside(p: Point, width: number, height: number, margin: number): Point {
  const clamp = (value: number, size: number): number =>
    size < 2 * margin ? size / 2 : Math.max(margin, Math.min(size - margin, value));
  return { x: clamp(p.x, width), y: clamp(p.y, height) };
}

// --- Where a mark is ---

/** How far a numbered circle reaches from its middle, in pixels of the picture. */
export const numberRadius = (size: TextSize, unit: number): number => (NUMBER_POINTS[size] * unit) / 2;

/** The number a circle shows: its place among the circles, in the order they were dropped. So the
 * numbers always run from 1, and a deleted circle renumbers those after it. */
export function numberOf(marks: readonly Mark[], id: number): number {
  let number = 0;
  for (const mark of marks) {
    if (mark.kind !== "number") continue;
    number++;
    if (mark.id === id) return number;
  }
  return 0;
}

/** The height of a line of this text, in pixels of the picture. */
export const textHeight = (size: TextSize, unit: number): number => TEXT_POINTS[size] * unit;

/** The box that holds a text. */
export function textBounds(mark: Text, metrics: Metrics): { x: number; y: number; w: number; h: number } {
  const height = textHeight(mark.size, metrics.unit);
  const lines = mark.text.split("\n");
  const w = Math.max(...lines.map((line) => metrics.measure(line, height)), height / 2);
  return { x: mark.x, y: mark.y, w, h: lines.length * height * LINE_SPACING };
}

/** Whether a click at `p` is on the mark. A rectangle counts all over, not only on its edge. */
export function hits(mark: Mark, p: Point, metrics: Metrics): boolean {
  const { unit } = metrics;
  switch (mark.kind) {
    case "arrow":
      return distanceToSegment(p, mark.from, mark.to) <= (REACH_POINTS + strokeOf(mark) / 2) * unit;
    case "rect": {
      const slack = (strokeOf(mark) / 2) * unit;
      return (
        p.x >= mark.x - slack && p.x <= mark.x + mark.w + slack && p.y >= mark.y - slack && p.y <= mark.y + mark.h + slack
      );
    }
    case "text": {
      const box = textBounds(mark, metrics);
      return p.x >= box.x && p.x <= box.x + box.w && p.y >= box.y && p.y <= box.y + box.h;
    }
    case "number":
      return distance(p, mark) <= numberRadius(mark.size, unit);
  }
}

/** The mark under `p`; the one drawn last is on top. */
export function markAt(marks: readonly Mark[], p: Point, metrics: Metrics): Mark | null {
  for (let i = marks.length - 1; i >= 0; i--) {
    const mark = marks[i];
    if (mark && hits(mark, p, metrics)) return mark;
  }
  return null;
}

/** What a pointer can take hold of: a mark, and the grip of it when the pointer is on one. */
export type Grab = { mark: Mark; handle: Handle | null };

/** Whether `p` is on a rectangle's edge, not in its middle. A rectangle too small to have a
 * middle is all edge. */
export function onEdge(box: Box, p: Point, unit: number): boolean {
  const reach = (REACH_POINTS + strokeOf(box) / 2) * unit;
  const within = (r: number): boolean =>
    p.x >= box.x - r && p.x <= box.x + box.w + r && p.y >= box.y - r && p.y <= box.y + box.h + r;
  return within(reach) && !within(-reach);
}

/** What is to be grabbed at `p` while a drawing tool is chosen: an arrow's line and ends, a
 * rectangle's edge and corners, a text's box and a number's circle. The middle of a rectangle is
 * not a grip, so a rectangle can be drawn around or inside another. The mark drawn last is on top. */
export function grabAt(marks: readonly Mark[], p: Point, metrics: Metrics): Grab | null {
  for (let i = marks.length - 1; i >= 0; i--) {
    const mark = marks[i];
    if (!mark) continue;
    const handle = handleAt(mark, p, metrics.unit);
    if (handle) return { mark, handle };
    const on = mark.kind === "rect" ? onEdge(mark, p, metrics.unit) : hits(mark, p, metrics);
    if (on) return { mark, handle: null };
  }
  return null;
}

/** The grips of a mark: an arrow's two ends, a rectangle's four corners. A text and a number have none. */
export function handlesOf(mark: Mark): { handle: Handle; at: Point }[] {
  switch (mark.kind) {
    case "arrow":
      return [
        { handle: "from", at: mark.from },
        { handle: "to", at: mark.to },
      ];
    case "rect":
      return [
        { handle: "nw", at: { x: mark.x, y: mark.y } },
        { handle: "ne", at: { x: mark.x + mark.w, y: mark.y } },
        { handle: "sw", at: { x: mark.x, y: mark.y + mark.h } },
        { handle: "se", at: { x: mark.x + mark.w, y: mark.y + mark.h } },
      ];
    case "text":
    case "number":
      return [];
  }
}

/** The grip at `p`, if any. */
export function handleAt(mark: Mark, p: Point, unit: number): Handle | null {
  for (const { handle, at } of handlesOf(mark)) {
    if (distance(p, at) <= HANDLE_POINTS * unit * 1.5) return handle;
  }
  return null;
}

// --- Changing a mark (each returns a new one) ---

export function moved(mark: Mark, dx: number, dy: number): Mark {
  switch (mark.kind) {
    case "arrow":
      return {
        ...mark,
        from: { x: mark.from.x + dx, y: mark.from.y + dy },
        to: { x: mark.to.x + dx, y: mark.to.y + dy },
      };
    case "rect":
    case "text":
    case "number":
      return { ...mark, x: mark.x + dx, y: mark.y + dy };
  }
}

/** The mark as it was when the grip was taken (`base`), with that grip now at `p`. For a
 * rectangle the opposite corner stays where it was, and dragging past it flips the rectangle. */
export function resized(base: Mark, handle: Handle, p: Point): Mark {
  if (base.kind === "arrow") {
    return handle === "from" ? { ...base, from: p } : handle === "to" ? { ...base, to: p } : base;
  }
  if (base.kind === "rect") {
    const right = base.x + base.w;
    const bottom = base.y + base.h;
    const anchor: Point = {
      x: handle === "nw" || handle === "sw" ? right : base.x,
      y: handle === "nw" || handle === "ne" ? bottom : base.y,
    };
    return {
      ...base,
      x: Math.min(anchor.x, p.x),
      y: Math.min(anchor.y, p.y),
      w: Math.abs(anchor.x - p.x),
      h: Math.abs(anchor.y - p.y),
    };
  }
  return base;
}

// --- The list, with undo and redo ---

/** The marks of one picture. Every change is one step of undo; the lists are never changed in
 * place, so a step is just the list as it was. */
export class Marks {
  private list: readonly Mark[] = [];
  private undos: (readonly Mark[])[] = [];
  private redos: (readonly Mark[])[] = [];
  private nextId = 1;
  /** The list a drag started from, while one is going on. */
  private gesture: readonly Mark[] | null = null;
  /** How many changes have been made; for knowing whether anything is new. */
  private changes = 0;

  get all(): readonly Mark[] {
    return this.list;
  }

  get version(): number {
    return this.changes;
  }

  get canUndo(): boolean {
    return this.undos.length > 0;
  }

  get canRedo(): boolean {
    return this.redos.length > 0;
  }

  /** A number no mark has had yet. */
  newId(): number {
    return this.nextId++;
  }

  find(id: number | null): Mark | null {
    return id === null ? null : (this.list.find((mark) => mark.id === id) ?? null);
  }

  /** Puts a change on the undo stack and applies it. */
  private apply(next: readonly Mark[]): void {
    this.undos.push(this.list);
    this.redos = [];
    this.list = next;
    this.changes++;
  }

  add(mark: Mark): void {
    this.apply([...this.list, mark]);
  }

  /** Replaces the mark with the same id as `next`. */
  update(next: Mark): void {
    if (!this.find(next.id)) return;
    this.apply(this.list.map((mark) => (mark.id === next.id ? next : mark)));
  }

  remove(id: number): void {
    if (this.find(id)) this.apply(this.list.filter((mark) => mark.id !== id));
  }

  // A drag changes a mark many times but is one step: `begin`, many `live`, then `end`.

  begin(): void {
    this.gesture = this.list;
  }

  /** Shows `next` in place of its mark without a step of undo. */
  live(next: Mark): void {
    if (!this.gesture) return;
    this.list = this.list.map((mark) => (mark.id === next.id ? next : mark));
  }

  /** The drag is over. One step of undo if anything moved. */
  end(): void {
    const before = this.gesture;
    this.gesture = null;
    if (!before || before === this.list) return;
    const now = this.list;
    this.list = before;
    this.apply(now);
  }

  /** The drag is given up: the marks are as they were. */
  cancel(): void {
    if (this.gesture) this.list = this.gesture;
    this.gesture = null;
  }

  undo(): boolean {
    const before = this.undos.pop();
    if (!before) return false;
    this.redos.push(this.list);
    this.list = before;
    this.changes++;
    return true;
  }

  redo(): boolean {
    const after = this.redos.pop();
    if (!after) return false;
    this.undos.push(this.list);
    this.list = after;
    this.changes++;
    return true;
  }
}
