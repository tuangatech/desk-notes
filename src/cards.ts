// The cards of a Focus in its showing view (functional spec 14.3): one for each task, with its
// play button, its clock or its checkmark.

import { type Clock, leftOf, timeText } from "./clock";
import type { Task } from "./tasks";

export type CardActions = {
  /** Null when nothing can be started: the note has not arrived. */
  start: ((task: Task) => void) | null;
  pause: () => void;
};

const NAMESPACE = "http://www.w3.org/2000/svg";

function icon(path: string): SVGSVGElement {
  const svg = document.createElementNS(NAMESPACE, "svg");
  svg.setAttribute("viewBox", "0 0 16 16");
  svg.setAttribute("aria-hidden", "true");
  const drawn = document.createElementNS(NAMESPACE, "path");
  drawn.setAttribute("d", path);
  svg.append(drawn);
  return svg;
}

const CHECK = "M3 8.5l3.5 3.5L13 4.5";
const PLAY = "M5.5 3.5l7 4.5-7 4.5z";

function button(kind: string, label: string, pressed: () => void): HTMLButtonElement {
  const made = document.createElement("button");
  made.type = "button";
  made.className = kind;
  made.title = label;
  made.setAttribute("aria-label", label);
  made.addEventListener("click", pressed);
  return made;
}

function timeOf(left: number): HTMLElement {
  const time = document.createElement("span");
  time.className = "left";
  time.textContent = timeText(left);
  return time;
}

/** Draws the time gone on a card with a clock; called again as it passes. */
export function showTime(card: Element, clock: Clock, now: number): void {
  const left = leftOf(clock, now);
  const time = card.querySelector(".left");
  if (time) time.textContent = timeText(left);
  const face = card.querySelector<HTMLElement>(".face");
  face?.style.setProperty("--gone", `${clock.total ? 1 - left / clock.total : 1}turn`);
  card.classList.toggle("ending", left <= clock.total / 10);
}

export function cardOf(
  task: Task,
  clock: Clock | undefined,
  actions: CardActions,
  now: number,
): HTMLElement {
  const card = document.createElement("li");
  card.className = "task";
  card.dataset.line = String(task.line);
  const text = document.createElement("span");
  text.className = "what";
  text.textContent = task.text;
  card.append(text);

  if (task.done) {
    card.classList.add("done");
    const check = icon(CHECK);
    check.setAttribute("aria-label", "Done");
    check.removeAttribute("aria-hidden");
    card.append(check);
    return card;
  }

  const side = document.createElement("span");
  side.className = "side";
  card.append(side);

  if (clock && clock.phase !== "stopped") {
    // The larger card: the clock is the button, the time left is under it.
    card.classList.add(clock.phase);
    const running = clock.phase === "running";
    const press = running
      ? actions.pause
      : actions.start && (() => actions.start?.(task));
    const dial = button("clock", running ? "Pause" : "Go on", () => press?.());
    dial.disabled = !press;
    const face = document.createElement("span");
    face.className = "face";
    dial.append(face);
    side.append(dial, timeOf(leftOf(clock, now)));
    showTime(card, clock, now);
    return card;
  }

  // Waiting, or stopped part way: the time left, if some of it has gone, and play.
  if (clock) side.append(timeOf(leftOf(clock, now)));
  const play = button("play", "Start", () => actions.start?.(task));
  play.disabled = !actions.start;
  play.append(icon(PLAY));
  side.append(play);
  return card;
}
