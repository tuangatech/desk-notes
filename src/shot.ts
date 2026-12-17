// The editor page of a captured picture: the picture, the tools and the marks (technical design
// 17.5). The marks live here, in picture pixels, until the picture is copied or saved (C4).

import { getCurrentWindow } from "@tauri-apps/api/window";

import { shotImage } from "./api";
import { element } from "./dom";
import {
  COLORS,
  type Color,
  LINE_SPACING,
  type Handle,
  type Mark,
  Marks,
  type Point,
  TEXT_SIZES,
  type TextSize,
  arrowOf,
  boxOf,
  handleAt,
  markAt,
  moved,
  resized,
  textHeight,
  textOf,
  COLOR_VALUES,
} from "./marks";
import { FONT_FAMILY, drawMarks, drawSelection, metricsOf } from "./marks-draw";

type Tool = "select" | "arrow" | "rect" | "text";

/** What a pointer that is down is doing. */
type Drag =
  | { kind: "create"; from: Point }
  | { kind: "move"; base: Mark; from: Point; moved: boolean }
  | { kind: "resize"; base: Mark; handle: Handle };

/** A text being typed: a new one (`id` null) or one that is being edited again. */
type Typing = { id: number | null; at: Point; color: Color; size: TextSize };

const canvas = element<HTMLCanvasElement>("#picture");
const stage = element("#stage");
const field = element<HTMLTextAreaElement>("#typing");
const undoButton = element<HTMLButtonElement>("#undo");
const redoButton = element<HTMLButtonElement>("#redo");
const title = element("#title");
const ctx = canvas.getContext("2d");
if (!ctx) throw new Error("no 2D canvas");

/** Pixels of the picture for each point of the screen it came from. */
const unit = Math.max(1, window.devicePixelRatio || 1);
const metrics = metricsOf(ctx, unit);
const marks = new Marks();

/** The picture as it was taken; the marks are drawn over it each time. */
let picture: HTMLCanvasElement | null = null;
let tool: Tool = "arrow";
let color: Color = "red";
let size: TextSize = "medium";
let selected: number | null = null;
let drag: Drag | null = null;
/** The mark being dragged out, not in the list yet. */
let draft: Mark | null = null;
let typing: Typing | null = null;

// --- Drawing ---

function render(): void {
  if (!picture) return;
  ctx!.clearRect(0, 0, canvas.width, canvas.height);
  ctx!.drawImage(picture, 0, 0);
  drawMarks(ctx!, draft ? [...marks.all, draft] : marks.all, unit, typing?.id ?? null);
  const mark = typing ? null : marks.find(selected);
  if (mark) drawSelection(ctx!, mark, metrics);
  undoButton.disabled = !marks.canUndo;
  redoButton.disabled = !marks.canRedo;
}

/** How many screen pixels a picture pixel is shown with. */
const viewScale = (): number => canvas.getBoundingClientRect().width / canvas.width;

/** Shows the picture at its own size, or smaller when the window is too small for that. */
function fit(): void {
  if (!picture) return;
  const room = stage.getBoundingClientRect();
  const natural = { width: picture.width / unit, height: picture.height / unit };
  let scale = Math.min(1, room.width / natural.width, room.height / natural.height);
  // A rounding of a pixel or two is not worth a blurred picture.
  if (scale > 0.985) scale = 1;
  canvas.style.width = `${Math.floor(natural.width * scale)}px`;
  canvas.style.height = `${Math.floor(natural.height * scale)}px`;
  placeField();
}

/** The point of the picture under a pointer. */
function pointOf(event: PointerEvent): Point {
  const box = canvas.getBoundingClientRect();
  return {
    x: ((event.clientX - box.left) * canvas.width) / box.width,
    y: ((event.clientY - box.top) * canvas.height) / box.height,
  };
}

// --- The strip of tools ---

const toolButtons = [...document.querySelectorAll<HTMLButtonElement>("[data-tool]")];
const colorButtons = [...document.querySelectorAll<HTMLButtonElement>("[data-color]")];
const sizeButtons = [...document.querySelectorAll<HTMLButtonElement>("[data-size]")];

function showChoices(): void {
  const mark = marks.find(selected);
  const shown = typing?.color ?? mark?.color ?? color;
  const shownSize = typing?.size ?? (mark?.kind === "text" ? mark.size : size);
  for (const button of toolButtons) button.setAttribute("aria-pressed", String(button.dataset.tool === tool));
  for (const button of colorButtons) button.setAttribute("aria-pressed", String(button.dataset.color === shown));
  for (const button of sizeButtons) button.setAttribute("aria-pressed", String(button.dataset.size === shownSize));
  canvas.style.cursor = tool === "select" ? "default" : "crosshair";
}

function chooseTool(next: Tool): void {
  finishTyping();
  tool = next;
  // Drawing is not editing: nothing stays selected.
  if (next !== "select") selected = null;
  showChoices();
  render();
}

function chooseColor(next: Color): void {
  color = next;
  const mark = marks.find(selected);
  if (typing) {
    typing.color = next;
    styleField();
  } else if (mark && mark.color !== next) {
    marks.update({ ...mark, color: next });
  }
  showChoices();
  render();
}

function chooseSize(next: TextSize): void {
  size = next;
  const mark = marks.find(selected);
  if (typing) {
    typing.size = next;
    styleField();
    placeField();
  } else if (mark?.kind === "text" && mark.size !== next) {
    marks.update({ ...mark, size: next });
  }
  showChoices();
  render();
}

for (const button of toolButtons) button.addEventListener("click", () => chooseTool(button.dataset.tool as Tool));
for (const button of colorButtons) {
  button.addEventListener("click", () => {
    const chosen = button.dataset.color as Color;
    if (COLORS.includes(chosen)) chooseColor(chosen);
  });
}
for (const button of sizeButtons) {
  button.addEventListener("click", () => {
    const chosen = button.dataset.size as TextSize;
    if (TEXT_SIZES.includes(chosen)) chooseSize(chosen);
  });
}
// A click on a button or the strip must not take the keyboard from a text being typed. (Not on
// the header itself: stopping its pointer events would stop it from dragging the window.)
for (const part of document.querySelectorAll("header button, #tools")) {
  part.addEventListener("pointerdown", (event) => event.preventDefault());
}

function stepBack(): void {
  finishTyping();
  if (marks.undo() && !marks.find(selected)) selected = null;
  showChoices();
  render();
}

function stepForward(): void {
  finishTyping();
  if (marks.redo() && !marks.find(selected)) selected = null;
  showChoices();
  render();
}

undoButton.addEventListener("click", stepBack);
redoButton.addEventListener("click", stepForward);
element("#close").addEventListener("click", () => void getCurrentWindow().close());

// --- Typing a text ---

/** The box looks like the text it will become. */
function styleField(): void {
  if (!typing) return;
  field.style.color = COLOR_VALUES[typing.color];
  field.style.fontSize = `${textHeight(typing.size, unit) * viewScale()}px`;
  field.style.fontFamily = FONT_FAMILY;
}

/** Puts the box where the text is, and as wide and as high as what is typed. */
function placeField(): void {
  if (!typing) return;
  const box = canvas.getBoundingClientRect();
  const around = stage.getBoundingClientRect();
  const scale = viewScale();
  const height = textHeight(typing.size, unit);
  const lines = field.value.split("\n");
  const widest = Math.max(...lines.map((line) => metrics.measure(line, height)), height * 2);
  field.style.left = `${box.left - around.left + typing.at.x * scale}px`;
  field.style.top = `${box.top - around.top + typing.at.y * scale}px`;
  // A little extra width, so that the caret has room after the last letter.
  field.style.width = `${(widest + height) * scale}px`;
  field.style.height = `${lines.length * height * LINE_SPACING * scale}px`;
}

function startTyping(at: Point, existing: Mark | null): void {
  finishTyping();
  const old = existing?.kind === "text" ? existing : null;
  typing = {
    id: old?.id ?? null,
    at: old ? { x: old.x, y: old.y } : at,
    color: old?.color ?? color,
    size: old?.size ?? size,
  };
  field.value = old?.text ?? "";
  field.hidden = false;
  styleField();
  placeField();
  showChoices();
  render();
  field.focus();
}

/** Ends the text being typed: it becomes a mark, or changes its mark, or goes when it is empty. */
function finishTyping(): void {
  const done = typing;
  if (!done) return;
  typing = null;
  const text = field.value.replace(/\r\n?/g, "\n");
  field.hidden = true;
  field.value = "";
  const old = marks.find(done.id);
  if (done.id === null) {
    const made = textOf(marks.newId(), done.color, done.at, text, done.size);
    if (made) marks.add(made);
  } else if (old?.kind === "text") {
    if (text.trim() === "") {
      marks.remove(old.id);
      selected = null;
    } else if (text !== old.text || done.color !== old.color || done.size !== old.size) {
      marks.update({ ...old, text, color: done.color, size: done.size });
    }
  }
  showChoices();
  render();
}

field.addEventListener("input", placeField);
field.addEventListener("blur", finishTyping);

// --- The pointer ---

canvas.addEventListener("pointerdown", (event) => {
  if (event.button !== 0 || !picture) return;
  // Keeps the box from losing its focus to the click and then finishing before the click is read.
  event.preventDefault();
  finishTyping();
  const at = pointOf(event);
  canvas.setPointerCapture(event.pointerId);
  if (tool === "text") {
    startTyping(at, null);
    return;
  }
  if (tool !== "select") {
    drag = { kind: "create", from: at };
    return;
  }
  const current = marks.find(selected);
  const grip = current ? handleAt(current, at, unit) : null;
  if (current && grip) {
    drag = { kind: "resize", base: current, handle: grip };
    marks.begin();
    return;
  }
  const under = markAt(marks.all, at, metrics);
  selected = under?.id ?? null;
  if (under) {
    // The strip shows the mark's own colour and size.
    drag = { kind: "move", base: under, from: at, moved: false };
    marks.begin();
  }
  showChoices();
  render();
});

/** What a drag from `from` to `to` looks like while it goes on, even if it is still too short. */
function sketch(from: Point, to: Point): Mark {
  if (tool === "arrow") return { id: 0, kind: "arrow", color, from, to };
  return {
    id: 0,
    kind: "rect",
    color,
    x: Math.min(from.x, to.x),
    y: Math.min(from.y, to.y),
    w: Math.abs(from.x - to.x),
    h: Math.abs(from.y - to.y),
  };
}

canvas.addEventListener("pointermove", (event) => {
  const at = pointOf(event);
  if (!drag) {
    if (tool === "select") {
      const current = marks.find(selected);
      const over = (current && handleAt(current, at, unit)) || markAt(marks.all, at, metrics);
      canvas.style.cursor = over ? "move" : "default";
    }
    return;
  }
  if (drag.kind === "create") {
    draft = sketch(drag.from, at);
  } else if (drag.kind === "move") {
    const dx = at.x - drag.from.x;
    const dy = at.y - drag.from.y;
    if (Math.hypot(dx, dy) > 3 * unit) drag.moved = true;
    if (drag.moved) marks.live(moved(drag.base, dx, dy));
  } else {
    marks.live(resized(drag.base, drag.handle, at));
  }
  render();
});

canvas.addEventListener("pointerup", (event) => {
  const done = drag;
  drag = null;
  if (!done) return;
  const at = pointOf(event);
  if (done.kind === "create") {
    draft = null;
    const made =
      tool === "arrow"
        ? arrowOf(marks.newId(), color, done.from, at, unit)
        : boxOf(marks.newId(), color, done.from, at, unit);
    if (made) marks.add(made);
  } else {
    marks.end();
    // A click on a text that did not move it opens it for editing again.
    if (done.kind === "move" && !done.moved && done.base.kind === "text") {
      startTyping(at, marks.find(done.base.id));
      return;
    }
  }
  showChoices();
  render();
});

canvas.addEventListener("pointercancel", () => {
  if (!drag) return;
  drag = null;
  draft = null;
  marks.cancel();
  render();
});

// --- The keyboard ---

document.addEventListener("keydown", (event) => {
  if (typing) {
    // While a text is typed the keys are the box's, except Esc, which ends it.
    if (event.key === "Escape") {
      event.preventDefault();
      finishTyping();
    }
    return;
  }
  const command = event.metaKey || event.ctrlKey;
  const key = event.key.toLowerCase();
  if (command && key === "z") {
    event.preventDefault();
    if (event.shiftKey) stepForward();
    else stepBack();
  } else if (command && key === "y") {
    event.preventDefault();
    stepForward();
  } else if ((event.key === "Delete" || event.key === "Backspace") && selected !== null) {
    event.preventDefault();
    marks.remove(selected);
    selected = null;
    showChoices();
    render();
  } else if (event.key === "Escape" && selected !== null) {
    selected = null;
    showChoices();
    render();
  }
});

window.addEventListener("resize", fit);
// A mouse left outside the window during a drag is the pointer's business (it is captured).
document.addEventListener("contextmenu", (event) => event.preventDefault());

// --- Start ---

/** Reads what `frame_bytes` in Rust wrote: width, height (32 bits each, little endian), pixels. */
function drawn(buffer: ArrayBuffer): HTMLCanvasElement {
  const header = new DataView(buffer, 0, 8);
  const width = header.getUint32(0, true);
  const height = header.getUint32(4, true);
  const base = document.createElement("canvas");
  base.width = width;
  base.height = height;
  const pixels = new Uint8ClampedArray(buffer, 8, width * height * 4);
  base.getContext("2d")?.putImageData(new ImageData(pixels, width, height), 0, 0);
  return base;
}

async function open(): Promise<void> {
  picture = drawn(await shotImage());
  canvas.width = picture.width;
  canvas.height = picture.height;
  title.textContent = `Picture ${picture.width} × ${picture.height} px`;
  showChoices();
  fit();
  render();
  // Hidden until now, so that no empty window shows.
  const window_ = getCurrentWindow();
  await window_.show();
  await window_.setFocus();
}

open().catch(async (error: unknown) => {
  // Shown all the same, so that a picture that will not open is not a window that never comes.
  title.textContent = `Can't show the picture: ${String(error)}`;
  const window_ = getCurrentWindow();
  await window_.show().catch(() => {});
});
