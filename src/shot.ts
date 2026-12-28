// The editor page of a captured picture: the picture, the tools and the marks (technical design
// 17.5). The marks live here, in picture pixels, until the picture is copied or saved (C4).

import { getCurrentWindow } from "@tauri-apps/api/window";

import { shotCopy, shotImage, shotSave } from "./api";
import { element } from "./dom";
import {
  COLORS,
  type Color,
  DASHES,
  DASH_PATTERNS,
  type Dash,
  LINE_POINTS,
  LINE_SPACING,
  LINE_WIDTHS,
  type Line,
  type LineWidth,
  type Grab,
  type Handle,
  type Mark,
  Marks,
  type Point,
  TEXT_SIZES,
  type TextSize,
  arrowOf,
  badgeOf,
  boxOf,
  grabAt,
  handleAt,
  inside,
  markAt,
  moved,
  numberRadius,
  resized,
  textHeight,
  textOf,
  COLOR_VALUES,
} from "./marks";
import { FONT_FAMILY, drawHover, drawMarks, drawSelection, metricsOf } from "./marks-draw";
import { needsAsking, packFrame, saveName } from "./shot-file";
import { HINTS, hintText, toolOfKey } from "./shot-hints";
import { type Dropdown, dropdown } from "./shot-menu";
import { loadLine, saveLine } from "./shot-prefs";

type Tool = "select" | "arrow" | "rect" | "text" | "number";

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
/** The width and dashes of the next arrow or rectangle; kept for the next picture. */
let line: Line = loadLine(localStorage);
let selected: number | null = null;
/** The mark the pointer rests on, which a press would take hold of. */
let hover: number | null = null;
/** Where the pointer was last on the picture, for finding what is under it when Alt changes. */
let lastAt: Point | null = null;
let drag: Drag | null = null;
/** The mark being dragged out, not in the list yet. */
let draft: Mark | null = null;
let typing: Typing | null = null;
/** The marks as they were when the picture was last copied or saved (`marks.version`). */
let cleanVersion = 0;
/** Closing is being asked about. */
let asking = false;
/** A copy or a save is going on. */
let working = false;
/** What the title says when it has nothing else to say. */
let sizeText = "Picture";
let flashTimer: number | undefined;

// --- Drawing ---

function render(): void {
  if (!picture) return;
  ctx!.clearRect(0, 0, canvas.width, canvas.height);
  ctx!.drawImage(picture, 0, 0);
  drawMarks(ctx!, draft ? [...marks.all, draft] : marks.all, unit, typing?.id ?? null);
  const mark = typing ? null : marks.find(selected);
  if (mark) drawSelection(ctx!, mark, metrics);
  const over = typing || drag || hover === selected ? null : marks.find(hover);
  if (over) drawHover(ctx!, over, metrics);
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

const menus: Dropdown[] = [];
const closeMenus = (): void => menus.forEach((menu) => menu.close());

const widthMenu = dropdown({
  button: element<HTMLButtonElement>("#width-button"),
  list: element("#width-list"),
  choices: LINE_WIDTHS.map((value) => ({ value, label: value, points: LINE_POINTS[value], pattern: [] })),
  onPick: (value) => chooseWidth(value as LineWidth),
  onOpen: closeMenus,
});
const dashMenu = dropdown({
  button: element<HTMLButtonElement>("#dash-button"),
  list: element("#dash-list"),
  choices: DASHES.map((value) => ({
    value,
    label: value === "dashdot" ? "dash dot" : value,
    points: LINE_POINTS.medium,
    pattern: DASH_PATTERNS[value],
  })),
  onPick: (value) => chooseDash(value as Dash),
  onOpen: closeMenus,
});
menus.push(widthMenu, dashMenu);
// A click anywhere else closes a list. (Captured, as the picture stops the pointer's events.)
document.addEventListener(
  "pointerdown",
  (event) => {
    if (!menus.some((menu) => menu.has(event.target as Node | null))) closeMenus();
  },
  true,
);

function showChoices(): void {
  const mark = marks.find(selected);
  const shown = typing?.color ?? mark?.color ?? color;
  const shownSize = typing?.size ?? (mark && "size" in mark ? mark.size : size);
  const shownLine = mark && "width" in mark ? mark : line;
  widthMenu.show(shownLine.width);
  dashMenu.show(shownLine.dash);
  for (const button of toolButtons) button.setAttribute("aria-pressed", String(button.dataset.tool === tool));
  for (const button of colorButtons) button.setAttribute("aria-pressed", String(button.dataset.color === shown));
  for (const button of sizeButtons) button.setAttribute("aria-pressed", String(button.dataset.size === shownSize));
  canvas.style.cursor = hover !== null ? "move" : tool === "select" ? "default" : "crosshair";
}

function chooseTool(next: Tool): void {
  finishTyping();
  tool = next;
  // Drawing is not editing: nothing stays selected.
  if (next !== "select") selected = null;
  showChoices();
  look(lastAt, false);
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
  } else if (mark && "size" in mark && mark.size !== next) {
    marks.update({ ...mark, size: next });
  }
  showChoices();
  render();
}

/** Changes the selected arrow or rectangle, and what the next one will be. */
function chooseLine(next: Line): void {
  line = next;
  saveLine(localStorage, line);
  const mark = marks.find(selected);
  if (!typing && mark && "width" in mark && (mark.width !== next.width || mark.dash !== next.dash)) {
    marks.update({ ...mark, ...next });
  }
  showChoices();
  render();
}

const chooseWidth = (width: LineWidth): void => chooseLine({ ...line, width });
const chooseDash = (dash: Dash): void => chooseLine({ ...line, dash });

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

// --- Copy, Save and Close ---

/** Says something in the title for a moment, then goes back to the picture's size. */
function say(text: string): void {
  title.textContent = text;
  window.clearTimeout(flashTimer);
  flashTimer = window.setTimeout(() => {
    title.textContent = sizeText;
  }, 2500);
}

/** The picture with its marks, at the picture's real size and without the selection's grips. */
function finished(): HTMLCanvasElement | null {
  if (!picture) return null;
  const out = document.createElement("canvas");
  out.width = picture.width;
  out.height = picture.height;
  const outCtx = out.getContext("2d");
  if (!outCtx) return null;
  outCtx.drawImage(picture, 0, 0);
  drawMarks(outCtx, marks.all, unit);
  return out;
}

async function copy(): Promise<void> {
  finishTyping();
  const done = finished();
  if (!done || working) return;
  working = true;
  const version = marks.version;
  try {
    const pixels = done.getContext("2d")!.getImageData(0, 0, done.width, done.height).data;
    await shotCopy(packFrame(done.width, done.height, pixels));
    cleanVersion = version;
    say("Copied");
  } catch {
    say("Couldn't copy");
  } finally {
    working = false;
  }
}

async function save(): Promise<void> {
  finishTyping();
  const done = finished();
  if (!done || working) return;
  working = true;
  const version = marks.version;
  try {
    const blob = await new Promise<Blob | null>((resolve) => done.toBlob(resolve, "image/png"));
    if (!blob) throw new Error("no PNG");
    const result = await shotSave(await blob.arrayBuffer(), saveName(new Date()));
    if (result.status === "saved") {
      // Saved: the picture is done with. My desk says where it went, and nothing is asked here.
      cleanVersion = version;
      void getCurrentWindow().close();
    }
  } catch {
    say("Couldn't save");
  } finally {
    working = false;
  }
}

function askAboutClosing(): void {
  asking = true;
  document.body.classList.add("asking");
  element("#ask").hidden = false;
  // The safe answer has the focus, so that a stray Enter loses nothing.
  element("#no").focus();
}

function answerNo(): void {
  asking = false;
  document.body.classList.remove("asking");
  element("#ask").hidden = true;
}

let discarding = false;
element("#no").addEventListener("click", answerNo);
element("#yes").addEventListener("click", () => {
  discarding = true;
  void getCurrentWindow().close();
});
element("#copy").addEventListener("click", () => void copy());
element("#save").addEventListener("click", () => void save());

// Every way of closing ends here: the button, Cmd/Ctrl+W, Alt+F4. Marks that were not copied or
// saved are asked about first.
void getCurrentWindow().onCloseRequested((event) => {
  finishTyping();
  if (!discarding && needsAsking(marks.all.length, marks.version, cleanVersion)) {
    event.preventDefault();
    askAboutClosing();
  }
});

// --- Hints ---

const mac = /Mac/i.test(navigator.userAgent);
const tip = element("#tip");
let tipTimer: number | undefined;

function hideTip(): void {
  window.clearTimeout(tipTimer);
  tip.hidden = true;
}

/** Shows the words of a button under it, kept inside the window. */
function showTip(button: HTMLElement, words: string): void {
  tip.textContent = words;
  tip.hidden = false;
  const box = button.getBoundingClientRect();
  const width = tip.getBoundingClientRect().width;
  const left = Math.max(4, Math.min(box.left + box.width / 2 - width / 2, window.innerWidth - width - 4));
  tip.style.left = `${left}px`;
  tip.style.top = `${box.bottom + 6}px`;
}

for (const button of document.querySelectorAll<HTMLElement>("[data-hint]")) {
  const hint = HINTS.find((one) => one.id === button.dataset.hint);
  if (!hint) continue;
  const words = hintText(hint, mac);
  // The words are also what a screen reader says for a button that has only a picture.
  if (!button.textContent?.trim()) button.setAttribute("aria-label", words);
  button.addEventListener("pointerenter", () => {
    window.clearTimeout(tipTimer);
    tipTimer = window.setTimeout(() => showTip(button, words), 150);
  });
  button.addEventListener("pointerleave", hideTip);
  button.addEventListener("pointerdown", hideTip);
}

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

/** What a press at `at` takes hold of. With a drawing tool that is what `grabAt` finds, unless
 * Alt is held, which draws instead. With the Select tool it is any part of a mark. */
function pick(at: Point, alt: boolean): Grab | null {
  if (tool !== "select" && alt) return null;
  const current = marks.find(selected);
  const grip = current ? handleAt(current, at, unit) : null;
  if (current && grip) return { mark: current, handle: grip };
  if (tool !== "select") return grabAt(marks.all, at, metrics);
  const under = markAt(marks.all, at, metrics);
  return under ? { mark: under, handle: null } : null;
}

/** Lights the mark under the pointer and shows with the cursor what a press would do. */
function look(at: Point | null, alt: boolean): void {
  lastAt = at;
  const grab = at && !drag && !typing ? pick(at, alt) : null;
  canvas.style.cursor = grab ? "move" : tool === "select" ? "default" : "crosshair";
  const id = grab?.mark.id ?? null;
  if (id !== hover) {
    hover = id;
    render();
  }
}

canvas.addEventListener("pointerdown", (event) => {
  if (event.button !== 0 || !picture) return;
  // Keeps the box from losing its focus to the click and then finishing before the click is read.
  event.preventDefault();
  finishTyping();
  const at = pointOf(event);
  canvas.setPointerCapture(event.pointerId);
  const grab = pick(at, event.altKey);
  if (grab) {
    selected = grab.mark.id;
    // The strip shows the mark's own colour and size.
    drag = grab.handle
      ? { kind: "resize", base: grab.mark, handle: grab.handle }
      : { kind: "move", base: grab.mark, from: at, moved: false };
    marks.begin();
  } else {
    selected = null;
    if (tool === "text") {
      startTyping(at, null);
      return;
    }
    if (tool !== "select") drag = { kind: "create", from: at };
    // A number shows under the pointer as soon as it is pressed, and drops where it is let go.
    if (tool === "number") draft = sketch(at, at);
  }
  showChoices();
  render();
});

/** `p`, or the nearest point where a numbered circle of this size is whole on the picture. */
const onPicture = (p: Point, of: TextSize): Point => inside(p, canvas.width, canvas.height, numberRadius(of, unit));

/** What a drag from `from` to `to` looks like while it goes on, even if it is still too short. */
function sketch(from: Point, to: Point): Mark {
  if (tool === "arrow") return { id: 0, kind: "arrow", color, ...line, from, to };
  if (tool === "number") return badgeOf(0, color, onPicture(to, size), size);
  return {
    id: 0,
    kind: "rect",
    color,
    ...line,
    x: Math.min(from.x, to.x),
    y: Math.min(from.y, to.y),
    w: Math.abs(from.x - to.x),
    h: Math.abs(from.y - to.y),
  };
}

canvas.addEventListener("pointermove", (event) => {
  const at = pointOf(event);
  if (!drag) {
    look(at, event.altKey);
    return;
  }
  if (drag.kind === "create") {
    draft = sketch(drag.from, at);
  } else if (drag.kind === "move") {
    const dx = at.x - drag.from.x;
    const dy = at.y - drag.from.y;
    if (Math.hypot(dx, dy) > 3 * unit) drag.moved = true;
    if (drag.moved) {
      const next = moved(drag.base, dx, dy);
      marks.live(next.kind === "number" ? { ...next, ...onPicture(next, next.size) } : next);
    }
  } else {
    marks.live(resized(drag.base, drag.handle, at));
  }
  render();
});

canvas.addEventListener("pointerleave", () => {
  if (!drag) look(null, false);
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
        ? arrowOf(marks.newId(), color, done.from, at, unit, line)
        : tool === "number"
          ? badgeOf(marks.newId(), color, onPicture(at, size), size)
          : boxOf(marks.newId(), color, done.from, at, unit, line);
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
  look(at, event.altKey);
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
  if (asking) {
    const plain = !event.ctrlKey && !event.metaKey && !event.altKey;
    if (event.key === "Escape" || (plain && event.key.toLowerCase() === "n")) answerNo();
    else if (plain && event.key.toLowerCase() === "y") element<HTMLButtonElement>("#yes").click();
    return;
  }
  if (event.key === "Escape" && menus.some((menu) => menu.isOpen)) {
    event.preventDefault();
    closeMenus();
    return;
  }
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
  if (event.key === "Alt") look(lastAt, true);
  if (command && key === "c" && selected === null) {
    event.preventDefault();
    void copy();
  } else if (command && key === "s") {
    event.preventDefault();
    void save();
  } else if (command && key === "w") {
    event.preventDefault();
    void getCurrentWindow().close();
  } else if (command && key === "z") {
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
  } else if (event.key === "Escape") {
    if (selected !== null) {
      // The first Esc lets go of the mark; the next one closes, as the button does.
      selected = null;
      showChoices();
      render();
    } else {
      void getCurrentWindow().close();
    }
  } else if (!command && !event.altKey && toolOfKey(key)) {
    chooseTool(toolOfKey(key) as Tool);
  }
});

// Holding Alt draws even over a mark, so what the pointer would take changes with the key.
document.addEventListener("keyup", (event) => {
  if (event.key === "Alt") look(lastAt, false);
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
  sizeText = `${picture.width} × ${picture.height} px`;
  title.textContent = sizeText;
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
