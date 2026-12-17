// The tasks of a Focus in its showing view (functional spec 14.3): the one whose clock runs or
// is paused at the top with a large dial, the others as the rows of a list.

import { type Clock, goneOf, leftOf, timeText } from "./clock";
import { reminderOf, type Standing, timeText as atText } from "./reminder";
import type { Task } from "./tasks";

export type CardActions = {
  /** Null when nothing can be started or ticked: the note has not arrived. */
  start: ((task: Task) => void) | null;
  pause: () => void;
  /** The circle of an open task was clicked. */
  tick: ((task: Task) => void) | null;
  /** The checkmark of a done task was clicked. */
  ask: ((task: Task) => void) | null;
  /** The answers to "Run this again?". */
  again: (task: Task) => void;
  cancel: () => void;
};

const NAMESPACE = "http://www.w3.org/2000/svg";

/** The dial: its size, the middle and radius of its ring, and the ring's length. */
const DIAL = 72;
const MIDDLE = DIAL / 2;
const RADIUS = 32;
const AROUND = 2 * Math.PI * RADIUS;

function shape(name: string, attributes: Record<string, string | number>): SVGElement {
  const made = document.createElementNS(NAMESPACE, name);
  for (const [key, value] of Object.entries(attributes)) made.setAttribute(key, String(value));
  return made;
}

function icon(className: string, path: string): SVGElement {
  const svg = shape("svg", { viewBox: "0 0 16 16", class: className, "aria-hidden": "true" });
  svg.append(shape("path", { d: path }));
  return svg;
}

const CHECK = "M3 8.5l3.5 3.5L13 4.5";
const PLAY = "M5 3.2l8 4.8-8 4.8z";
const BELL =
  "M8 1.5a.9.9 0 0 1 .9.9v.4A4 4 0 0 1 12 6.7v2.4l1.2 1.7a.5.5 0 0 1-.4.8H3.2a.5.5 0 0 1-.4-.8L4 9.1V6.7a4 4 0 0 1 3.1-3.9v-.4A.9.9 0 0 1 8 1.5ZM6.5 13h3a1.5 1.5 0 0 1-3 0Z";
const PAUSE = "M4.5 3h2.4v10H4.5zM9.1 3h2.4v10H9.1z";

function button(kind: string, label: string, pressed: () => void): HTMLButtonElement {
  const made = document.createElement("button");
  made.type = "button";
  made.className = kind;
  made.title = label;
  made.setAttribute("aria-label", label);
  made.addEventListener("click", pressed);
  return made;
}

function span(className: string, text: string): HTMLSpanElement {
  const made = document.createElement("span");
  made.className = className;
  made.textContent = text;
  return made;
}

/** Draws the time left of the task at the top; called again as it passes. */
export function showTime(hero: Element, clock: Clock, now: number): void {
  const left = leftOf(clock, now);
  const time = hero.querySelector(".left");
  const paused = clock.phase === "paused" ? "Paused, " : "";
  if (time) time.textContent = `${paused}${timeText(left)} left`;
  // The ring fills clockwise with the time gone, like the hand of a clock.
  const gone = goneOf(clock, now) * AROUND;
  hero.querySelector(".gone")?.setAttribute("stroke-dasharray", `${gone} ${AROUND}`);
  hero.classList.toggle("ending", left <= clock.total / 10);
}

/** What a task says: for a reminder, what comes after its time (the time is a chip of its own). */
export function nameOf(task: Task): string {
  return reminderOf(task.text)?.label ?? task.text;
}

/** The time of a reminder, small, where its row has its clock's time. */
function chipOf(task: Task): HTMLSpanElement | null {
  const reminder = reminderOf(task.text);
  if (!reminder) return null;
  // The bell says it is a reminder and not a timed task.
  const chip = span("at", atText(reminder));
  chip.prepend(icon("bell", BELL));
  chip.title = `Rings at ${atText(reminder)}, and again each day until it is ticked`;
  return chip;
}

/** The task whose clock runs or is paused: the dial is the button that pauses it or goes on. */
export function heroOf(task: Task, clock: Clock, actions: CardActions, now: number): HTMLElement {
  const hero = document.createElement("div");
  hero.className = `hero ${clock.phase}`;
  hero.dataset.line = String(task.line);

  const running = clock.phase === "running";
  const press = running ? actions.pause : actions.start && (() => actions.start?.(task));
  const dial = button("dial", running ? "Pause" : "Go on", () => press?.());
  dial.disabled = !press;
  const ring = shape("svg", {
    viewBox: `0 0 ${DIAL} ${DIAL}`,
    class: "ring",
    "aria-hidden": "true",
  });
  const circle = { cx: MIDDLE, cy: MIDDLE, r: RADIUS };
  ring.append(
    shape("circle", { ...circle, class: "track" }),
    // From the top, clockwise.
    shape("circle", { ...circle, class: "gone", transform: `rotate(-90 ${MIDDLE} ${MIDDLE})` }),
  );
  dial.append(ring, icon("sign", running ? PAUSE : PLAY));

  const words = document.createElement("div");
  words.className = "words";
  words.append(span("what", nameOf(task)), span("left", ""));
  hero.append(dial, words);
  showTime(hero, clock, now);
  return hero;
}

/** The question under a done task, part of its row as in All notes: no pop-up of the web view. */
function questionOf(task: Task, actions: CardActions): HTMLElement {
  const reminder = reminderOf(task.text) !== null;
  const box = document.createElement("div");
  box.className = "again";
  const yes = button("yes", "OK", () => actions.again(task));
  yes.textContent = "OK";
  const no = button("no", "Cancel", actions.cancel);
  no.textContent = "Cancel";
  box.append(span("", reminder ? "Remind again?" : "Run this again?"), yes, no);
  return box;
}

export function rowOf(
  task: Task,
  /** The clock of a task stopped part way. */
  clock: Clock | undefined,
  actions: CardActions,
  now: number,
  /** This done task's row is asking whether to run it again. */
  asking = false,
  /** An open reminder: not rung yet, rung and still open, or rung just now. */
  standing: Standing | "glow" | null = null,
): HTMLElement {
  const row = document.createElement("li");
  row.className = "task";
  row.dataset.line = String(task.line);
  const what = span("what", nameOf(task));
  const at = chipOf(task);
  if (standing === "rang" || standing === "glow") row.classList.add("rang");
  if (standing === "glow") row.classList.add("glow");

  if (task.done) {
    row.classList.add("done");
    const check = button("mark", at ? "Remind again?" : "Run this again?", () => actions.ask?.(task));
    check.disabled = !actions.ask;
    check.append(icon("", CHECK));
    row.append(check, what);
    if (at) row.append(at);
    if (asking) {
      row.classList.add("asking");
      row.append(questionOf(task, actions));
    }
    return row;
  }

  const mark = button("mark", "Mark done", () => actions.tick?.(task));
  mark.disabled = !actions.tick;
  row.append(mark, what);
  if (at) row.append(at);
  // Stopped part way: what is left of its time.
  if (clock) row.append(span("left", timeText(leftOf(clock, now))));
  // A reminder has no clock: its time is its chip, and there is nothing to start.
  if (at) return row;
  const play = button("play", "Start", () => actions.start?.(task));
  play.disabled = !actions.start;
  play.append(icon("", PLAY));
  row.append(play);
  return row;
}
