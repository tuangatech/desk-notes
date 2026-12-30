// The page of the four windows of the recording frame (technical design 21.2): the label of the
// window says which part this is. The header moves the frame, the edges resize it, the bar
// starts and stops; all of it is Rust's (`rec.rs`), which also places the four windows.

import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";

import {
  REC_EVENT,
  recClose,
  recMove,
  recPause,
  recResize,
  recResume,
  recScreen,
  recDismiss,
  recSet,
  recStart,
  recStatus,
  recStop,
} from "./api";
import { recordShortcut } from "./capture-key";
import { element } from "./dom";
import { Coalescer } from "./rec-drag";
import { keepToWindow } from "./rec-fit";
import {
  FORMATS,
  FPS_CHOICES,
  fpsChoices,
  startingNote,
  QUALITIES,
  SHAPES,
  SOUNDS,
  type ButtonName,
  type Edge,
  type RecFormat,
  type RecQuality,
  type RecShape,
  type RecView,
  allowed,
  barOf,
  headerOf,
  isControl,
  isFull,
  offersFull,
  offersSound,
  screenChoice,
  sizeTip,
  shapeIcon,
  isPaused,
  isRed,
} from "./rec-bar";
import { recordingStem } from "./shot-file";

const here = getCurrentWebviewWindow();
const parts: Record<string, string> = {
  "rec-top": "#top",
  "rec-bottom": "#bottom",
  "rec-left": "#left",
  "rec-right": "#right",
  "rec-north": "#north",
  "rec-south": "#south",
};
const selector = parts[here.label];
if (selector) {
  const part = element(selector);
  part.hidden = false;
  keepToWindow(part, here);
}

/** The last thing Rust said; what a drag or a click may do depends on it. */
let view: RecView | null = null;
/** When the second before recording began, and the timer that thins the dots of "Starting…". */
let startedAt = 0;
let dotsTimer: number | null = null;

/** While the frame starts, "Starting…" loses a dot every quarter of a second, to show the wait. */
function showStarting(): void {
  note.textContent = startingNote(performance.now() - startedAt);
}

function followStarting(next: RecView, before: RecView | null): void {
  if (next.phase !== "starting") {
    if (dotsTimer !== null) window.clearInterval(dotsTimer);
    dotsTimer = null;
    return;
  }
  if (before?.phase !== "starting") startedAt = performance.now();
  showStarting();
  dotsTimer ??= window.setInterval(showStarting, 80);
}

const choices = element("#choices");
const readout = element("#readout");
const note = element("#note");
const progress = element("#progress");
const fill = element("#progress-fill");
const recordButton = element<HTMLButtonElement>("#record");
const buttons: Record<ButtonName, HTMLButtonElement> = {
  ok: element<HTMLButtonElement>("#ok"),
  record: recordButton,
  pause: element<HTMLButtonElement>("#pause"),
  resume: element<HTMLButtonElement>("#resume"),
  stop: element<HTMLButtonElement>("#stop"),
};
const closeButton = element<HTMLButtonElement>("#close");
const fpsGroup = element("#fps");
const qualityGroup = element("#quality");

/** One button of a segmented choice. */
function choice(group: HTMLElement, value: string, label: string, pick: () => void): void {
  const button = document.createElement("button");
  button.type = "button";
  button.dataset.value = value;
  button.textContent = label;
  button.setAttribute("role", "radio");
  button.addEventListener("click", pick);
  group.append(button);
}

const formatGroup = element("#format");
const shapeGroup = element("#shape");
const soundPart = element("#sound-part");
const soundGroup = element("#sound");

/** Tells Rust the choices of the bar, with the one that changed. */
function choose(over: { fps?: number; quality?: RecQuality; format?: RecFormat; shape?: RecShape; sound?: boolean }): void {
  const now = {
    fps: view?.fps ?? 8,
    quality: view?.quality ?? "medium",
    format: view?.format ?? "gif",
    shape: view?.shape ?? "free",
    sound: view?.sound ?? false,
  };
  const next = { ...now, ...over };
  void recSet(next.fps, next.quality, next.format, next.shape, next.sound).catch(() => {});
}
const pickFps = (fps: number) => choose({ fps });
const pickQuality = (quality: RecQuality) => choose({ quality });
const pickFormat = (format: RecFormat) => choose({ format });
const pickShape = (shape: RecShape) => choose({ shape });

for (const fps of FPS_CHOICES) choice(fpsGroup, String(fps), String(fps), () => pickFps(fps));
for (const { name, label } of QUALITIES) choice(qualityGroup, name, label, () => pickQuality(name));
for (const { name, label } of FORMATS) choice(formatGroup, name, label, () => pickFormat(name));
for (const { name, label } of SOUNDS) choice(soundGroup, name, label, () => choose({ sound: name === "on" }));
/** Free: a rectangle with a small square on each corner, as a box that can be pulled any way. */
function freeIcon(): SVGSVGElement {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 18 12");
  svg.setAttribute("aria-hidden", "true");
  svg.classList.add("shape-free");
  const box = document.createElementNS(ns, "rect");
  for (const [key, value] of Object.entries({ x: "1.6", y: "1.6", width: "14.8", height: "8.8", class: "frame" })) box.setAttribute(key, value);
  svg.append(box);
  for (const [x, y] of [[0, 0], [14.8, 0], [0, 8.8], [14.8, 8.8]]) {
    const handle = document.createElementNS(ns, "rect");
    for (const [key, value] of Object.entries({ x: String(x), y: String(y), width: "3.2", height: "3.2", rx: "0.5" })) handle.setAttribute(key, value);
    svg.append(handle);
  }
  return svg;
}

/** A whole screen: its four corners. */
function fullIcon(): SVGSVGElement {
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 14 12");
  svg.setAttribute("aria-hidden", "true");
  svg.classList.add("shape-full");
  const path = document.createElementNS(ns, "path");
  path.setAttribute("d", "M1 4V1h3M10 1h3v3M13 8v3h-3M4 11H1V8");
  svg.append(path);
  return svg;
}

for (const { name, label, ratio } of SHAPES) {
  choice(shapeGroup, name, label, () => pickShape(name));
  // The rectangle before the label shows the shape.
  const button = shapeGroup.lastElementChild as HTMLButtonElement;
  if (name === "full") {
    // A narrow bar shows the icon alone.
    const word = document.createElement("span");
    word.className = "word";
    word.textContent = label;
    button.replaceChildren(fullIcon(), word);
    button.title = "Full screen: all of one screen";
    button.setAttribute("aria-label", label);
    continue;
  }
  if (ratio === null) {
    button.prepend(freeIcon());
    continue;
  }
  const icon = document.createElement("i");
  const { width, height } = shapeIcon(ratio);
  icon.className = "shape-icon";
  icon.style.width = `${width}px`;
  icon.style.height = `${height}px`;
  button.prepend(icon);
}

const screenRow = element("#screen-row");
const screenGroup = element("#screens");

/** The row of screens, with a button for each, numbered from the left. */
function showScreens(next: RecView): void {
  const shown = screenChoice(next);
  screenRow.hidden = shown === null || next.error !== null;
  if (!shown) return;
  if (screenGroup.childElementCount !== shown.count) {
    screenGroup.replaceChildren();
    for (let index = 0; index < shown.count; index++) {
      choice(screenGroup, String(index), String(index + 1), () => void recScreen(index).catch(() => {}));
    }
  }
  mark(screenGroup, String(shown.chosen), true);
  element("#screen-size").textContent = shown.size;
}

const grip = element("#grip");
const stopKeys = recordShortcut(/Mac/i.test(navigator.userAgent));

/** Marks the chosen button of a group. */
function mark(group: HTMLElement, value: string, enabled: boolean): void {
  for (const button of group.querySelectorAll("button")) {
    const on = button.dataset.value === value;
    button.classList.toggle("on", on);
    button.setAttribute("aria-checked", String(on));
    button.disabled = !enabled;
  }
}

function render(next: RecView): void {
  const before = view;
  view = next;
  document.documentElement.classList.toggle("red", isRed(next));
  document.documentElement.classList.toggle("paused", isPaused(next));
  document.documentElement.classList.toggle("full", isFull(next));
  document.documentElement.classList.toggle("control", isControl(next));
  grip.hidden = !isControl(next);
  buttons.stop.title = isFull(next) ? `Stop (${stopKeys})` : "";
  const header = headerOf(next);
  element("#title").textContent = header.title;
  element("#live").hidden = !header.live;
  element("#held").hidden = !header.paused;
  const size = element("#size");
  size.hidden = header.size === null;
  size.textContent = header.size;
  size.title = sizeTip(next);

  const bar = barOf(next);
  choices.hidden = !bar.choices;
  // Each format offers some of the rates: the others are not shown.
  const offered = fpsChoices(next.format);
  for (const button of fpsGroup.querySelectorAll("button")) button.hidden = !offered.includes(Number(button.dataset.value));
  mark(fpsGroup, String(next.fps), allowed(next).choose);
  mark(qualityGroup, next.quality, allowed(next).choose);
  mark(formatGroup, next.format, allowed(next).choose);
  mark(shapeGroup, next.shape, allowed(next).choose);
  mark(soundGroup, next.sound ? "on" : "off", allowed(next).choose);
  soundPart.hidden = !offersSound(next);
  // The bar makes room for it.
  element("#bottom").classList.toggle("sound", offersSound(next));
  const full = shapeGroup.querySelector<HTMLButtonElement>('[data-value="full"]');
  if (full) full.hidden = !offersFull(next);
  showScreens(next);
  // Where there is no MP4 yet the format is a label, as before.
  formatGroup.hidden = !next.mp4;
  element("#gif-only").hidden = next.mp4;
  readout.hidden = bar.readout === null;
  if (bar.readout) {
    element("#time").textContent = bar.readout.time;
    element("#of").textContent = bar.readout.of;
    element("#bytes").textContent = bar.readout.size;
    element("#live-fill").style.width = `${(bar.readout.fraction * 100).toFixed(1)}%`;
  }
  note.hidden = bar.note === null;
  note.textContent = bar.note;
  note.classList.toggle("error", bar.isError);
  followStarting(next, before);
  progress.hidden = bar.progress === null;
  fill.style.width = `${Math.round((bar.progress ?? 0) * 100)}%`;
  for (const [name, button] of Object.entries(buttons)) {
    button.hidden = !bar.buttons.includes(name as ButtonName);
  }
  closeButton.disabled = !allowed(next).close;
  document.body.classList.toggle("nomove", !allowed(next).move);
  document.body.classList.toggle("noresize", !allowed(next).resize);
}

/** A drag of the pointer: `screenX` and `screenY` do not change when the window under the pointer
 * moves, so the movement is right however late the windows follow. */
function drag(
  handle: HTMLElement,
  allows: (view: RecView) => boolean,
  send: (dx: number, dy: number, last: boolean) => Promise<unknown>,
): void {
  const coalescer = new Coalescer(send);
  let last: { x: number; y: number } | null = null;
  handle.addEventListener("pointerdown", (event) => {
    if (event.button !== 0 || !view || !allows(view)) return;
    if (event.target instanceof Element && event.target.closest("button")) return;
    last = { x: event.screenX, y: event.screenY };
    handle.setPointerCapture(event.pointerId);
    event.preventDefault();
  });
  handle.addEventListener("pointermove", (event) => {
    if (!last) return;
    coalescer.add(event.screenX - last.x, event.screenY - last.y);
    last = { x: event.screenX, y: event.screenY };
  });
  const end = () => {
    if (last) coalescer.finish();
    last = null;
  };
  handle.addEventListener("pointerup", end);
  handle.addEventListener("pointercancel", end);
}

drag(element("#handle"), (view) => allowed(view).move, recMove);
drag(grip, (view) => allowed(view).move, recMove);
for (const grip of document.querySelectorAll<HTMLElement>("[data-edge]")) {
  const edge = grip.dataset.edge as Edge;
  drag(grip, (view) => allowed(view).resize, (dx, dy) => recResize(edge, dx, dy));
}

closeButton.addEventListener("click", () => void recClose().catch(() => {}));
// A recorder opened by mistake goes with Esc; never one that is recording or saving.
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape" && view && allowed(view).close) void recClose().catch(() => {});
});
recordButton.addEventListener("click", () => void recStart(recordingStem(new Date())).catch(() => {}));
buttons.ok.addEventListener("click", () => void recDismiss().catch(() => {}));
buttons.pause.addEventListener("click", () => void recPause().catch(() => {}));
buttons.resume.addEventListener("click", () => void recResume().catch(() => {}));
buttons.stop.addEventListener("click", () => void recStop().catch(() => {}));

void here.listen<RecView>(REC_EVENT, (event) => render(event.payload));
void recStatus().then(render, () => {});
