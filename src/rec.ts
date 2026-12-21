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
  recSet,
  recStart,
  recStatus,
  recStop,
} from "./api";
import { element } from "./dom";
import { Coalescer } from "./rec-drag";
import {
  FPS_CHOICES,
  QUALITIES,
  type ButtonName,
  type Edge,
  type RecQuality,
  type RecView,
  allowed,
  barOf,
  headerOf,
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
};
const selector = parts[here.label];
if (selector) element(selector).hidden = false;

/** The last thing Rust said; what a drag or a click may do depends on it. */
let view: RecView | null = null;

const choices = element("#choices");
const readout = element("#readout");
const note = element("#note");
const progress = element("#progress");
const fill = element("#progress-fill");
const recordButton = element<HTMLButtonElement>("#record");
const buttons: Record<ButtonName, HTMLButtonElement> = {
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

const pickFps = (fps: number) => void recSet(fps, view?.quality ?? "medium").catch(() => {});
const pickQuality = (quality: RecQuality) => void recSet(view?.fps ?? 8, quality).catch(() => {});

for (const fps of FPS_CHOICES) choice(fpsGroup, String(fps), String(fps), () => pickFps(fps));
for (const { name, label } of QUALITIES) choice(qualityGroup, name, label, () => pickQuality(name));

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
  view = next;
  document.documentElement.classList.toggle("red", isRed(next));
  document.documentElement.classList.toggle("paused", isPaused(next));
  const header = headerOf(next);
  element("#title").textContent = header.title;
  element("#live").hidden = !header.live;
  element("#held").hidden = !header.paused;
  const size = element("#size");
  size.hidden = header.size === null;
  size.textContent = header.size;

  const bar = barOf(next);
  choices.hidden = !bar.choices;
  mark(fpsGroup, String(next.fps), allowed(next).choose);
  mark(qualityGroup, next.quality, allowed(next).choose);
  readout.hidden = bar.readout === null;
  if (bar.readout) {
    element("#time").textContent = bar.readout.time;
    element("#of").textContent = bar.readout.of;
    element("#frames").textContent = bar.readout.frames;
    element("#live-fill").style.width = `${(bar.readout.fraction * 100).toFixed(1)}%`;
  }
  note.hidden = bar.note === null;
  note.textContent = bar.note;
  note.classList.toggle("error", bar.isError);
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
for (const grip of document.querySelectorAll<HTMLElement>("[data-edge]")) {
  const edge = grip.dataset.edge as Edge;
  drag(grip, (view) => allowed(view).resize, (dx, dy) => recResize(edge, dx, dy));
}

closeButton.addEventListener("click", () => void recClose().catch(() => {}));
recordButton.addEventListener("click", () => void recStart(recordingStem(new Date())).catch(() => {}));
buttons.pause.addEventListener("click", () => void recPause().catch(() => {}));
buttons.resume.addEventListener("click", () => void recResume().catch(() => {}));
buttons.stop.addEventListener("click", () => void recStop().catch(() => {}));

void here.listen<RecView>(REC_EVENT, (event) => render(event.payload));
void recStatus().then(render, () => {});
