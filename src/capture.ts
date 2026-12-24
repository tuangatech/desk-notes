// The picker page: a still picture of one screen, dimmed; there is one such window on each screen.
// A drag chooses an area; Esc or a click cancels, and Rust cancels when no picker has the focus
// any more. Rust does the rest (technical design 17.4).

import { getCurrentWindow } from "@tauri-apps/api/window";

import { captureCancel, captureChoose, captureFrame } from "./api";
import { element } from "./dom";
import { type Point, between, fractionsOf, pixelsOf, tooSmall } from "./picker";

const canvas = element<HTMLCanvasElement>("#shot");
const dim = element("#dim");
const area = element("#area");
const size = element("#size");
const hint = element("#hint");
const guideX = element("#guide-x");
const guideY = element("#guide-y");
const window_ = getCurrentWindow();

/** The picture's own size in pixels, known once it has arrived. */
let picture = { width: 0, height: 0 };
/** Where the drag started, while one is going on. */
let start: Point | null = null;
/** The answer has been given: nothing more is to be sent. */
let done = false;
/** Only the picker on the screen the capture started from takes the focus when it shows. */
const takesFocus = new URLSearchParams(window.location.search).has("focus");

const page = () => ({ width: window.innerWidth, height: window.innerHeight });

/** Reads what `frame_bytes` in Rust wrote: width, height (32 bits each, little endian), pixels. */
function draw(buffer: ArrayBuffer): void {
  const header = new DataView(buffer, 0, 8);
  const width = header.getUint32(0, true);
  const height = header.getUint32(4, true);
  const pixels = new Uint8ClampedArray(buffer, 8, width * height * 4);
  canvas.width = width;
  canvas.height = height;
  canvas.getContext("2d")?.putImageData(new ImageData(pixels, width, height), 0, 0);
  picture = { width, height };
}

function cancel(): void {
  if (done) return;
  done = true;
  void captureCancel().catch(() => {});
}

function choose(from: Point, to: Point): void {
  const rect = between(from, to, page());
  if (tooSmall(pixelsOf(rect, page(), picture))) return cancel();
  done = true;
  const fractions = fractionsOf(rect, page());
  void captureChoose(fractions).catch(() => {});
}

/** The cross of lines through the pointer, or none. */
function guide(at: Point | null): void {
  guideX.hidden = guideY.hidden = at === null;
  if (!at) return;
  guideX.style.left = `${at.x}px`;
  guideY.style.top = `${at.y}px`;
}

function show(from: Point, to: Point): void {
  const rect = between(from, to, page());
  guide(null);
  dim.hidden = true;
  hint.hidden = true;
  area.hidden = false;
  Object.assign(area.style, {
    left: `${rect.left}px`,
    top: `${rect.top}px`,
    width: `${rect.width}px`,
    height: `${rect.height}px`,
  });
  const pixels = pixelsOf(rect, page(), picture);
  size.hidden = false;
  size.textContent = `${pixels.width} × ${pixels.height} px`;
  // Under the area's bottom right corner, or inside it when it reaches the bottom of the screen.
  const below = rect.top + rect.height + 8;
  size.style.left = `${Math.max(4, Math.min(rect.left + rect.width - 90, page().width - 100))}px`;
  size.style.top = `${below + 24 > page().height ? rect.top + rect.height - 28 : below}px`;
}

document.addEventListener("pointerdown", (event) => {
  if (done || event.button !== 0) return;
  start = { x: event.clientX, y: event.clientY };
  guide(null);
  document.body.setPointerCapture(event.pointerId);
  show(start, start);
});

document.addEventListener("pointermove", (event) => {
  if (done) return;
  const at = { x: event.clientX, y: event.clientY };
  if (start) show(start, at);
  else guide(at);
});

document.addEventListener("pointerup", (event) => {
  if (!start || done) return;
  const from = start;
  start = null;
  choose(from, { x: event.clientX, y: event.clientY });
});

document.addEventListener("keydown", (event) => {
  if (event.key === "Escape") cancel();
});
// A right click is a cancel too, not a menu.
document.addEventListener("contextmenu", (event) => {
  event.preventDefault();
  cancel();
});
// Losing the focus is Rust's to judge: it passes from one picker to another with a click on
// another screen, and that is no cancel.

async function open(): Promise<void> {
  draw(await captureFrame());
  // Hidden until now, so that no empty window shows.
  await window_.show();
  if (takesFocus) await window_.setFocus();
  hint.hidden = false;
}

open().catch(() => cancel());
