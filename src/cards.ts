// The cards of the showing view. Of a Focus (functional spec 14.3): the task whose clock runs
// or is paused at the top with a large dial, the others as the rows of a list. Of a Reminder
// (17.4): a row for each item, with its time under its words.

import { type Clock, goneOf, leftOf, timeText } from "./clock";
import type { ListActions } from "./list-view";
import { chipText, comesRound, isUnread, reminderOf, type Standing } from "./reminder";
import type { Task } from "./tasks";

export type CardActions = ListActions & {
  /** Null when nothing can be started: the note has not arrived. */
  start: ((task: Task) => void) | null;
  pause: () => void;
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
/** Two arrows going round: a reminder that repeats. */
const REPEAT =
  "M3 7.5V7a3 3 0 0 1 3-3h7M11 2l2 2-2 2M13 8.5V9a3 3 0 0 1-3 3H3M5 14l-2-2 2-2";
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
  words.append(span("what", task.text), span("left", ""));
  hero.append(dial, words);
  showTime(hero, clock, now);
  return hero;
}

/** The question under a done one, part of its row as in All notes: no pop-up of the web view. */
function questionOf(question: string, task: Task, actions: ListActions): HTMLElement {
  const box = document.createElement("div");
  box.className = "again";
  const yes = button("yes", "OK", () => actions.again(task));
  yes.textContent = "OK";
  const no = button("no", "Cancel", actions.cancel);
  no.textContent = "Cancel";
  box.append(span("", question), yes, no);
  return box;
}

function rowFor(task: Task): HTMLLIElement {
  const row = document.createElement("li");
  row.className = "task";
  row.dataset.line = String(task.line);
  return row;
}

/** The checkmark of a done one. */
function checkOf(label: string, pressed: (() => void) | null): HTMLButtonElement {
  const check = button("mark", label, () => pressed?.());
  check.disabled = !pressed;
  check.append(icon("", CHECK));
  return check;
}

function circleOf(task: Task, actions: ListActions): HTMLButtonElement {
  const mark = button("mark", "Mark done", () => actions.tick?.(task));
  mark.disabled = !actions.tick;
  return mark;
}

/** A task of a Focus that is not at the top. */
export function rowOf(
  task: Task,
  /** The clock of a task stopped part way. */
  clock: Clock | undefined,
  actions: CardActions,
  now: number,
  /** This done task's row is asking whether to run it again. */
  asking = false,
): HTMLElement {
  const row = rowFor(task);
  const what = span("what", task.text);

  if (task.done) {
    row.classList.add("done");
    row.append(checkOf("Run this again?", actions.ask && (() => actions.ask?.(task))), what);
    if (asking) {
      row.classList.add("asking");
      row.append(questionOf("Run this again?", task, actions));
    }
    return row;
  }

  row.append(circleOf(task, actions), what);
  // Stopped part way: what is left of its time.
  if (clock) row.append(span("left", timeText(leftOf(clock, now))));
  const play = button("play", "Start", () => actions.start?.(task));
  play.disabled = !actions.start;
  play.append(icon("", PLAY));
  row.append(play);
  return row;
}

/** In place of the circle of a repeating one: once it has rung, a click says it is seen. */
function repeatOf(rang: boolean, pressed: () => void): HTMLButtonElement {
  const sign = button("mark repeats", rang ? "Seen" : "Repeats", pressed);
  sign.disabled = !rang;
  sign.append(icon("", REPEAT));
  return sign;
}

/** An item of a Reminder. */
export function itemOf(
  task: Task,
  actions: ListActions,
  /** This done item's row is asking whether to be reminded again. */
  asking: boolean,
  /** An open reminder: not rung yet, rung and still open, or rung just now. */
  standing: Standing | "glow" | null,
  now: number,
  /** The sign of a repeating one was clicked after it rang. */
  seen: () => void,
  /** The chip was clicked, to change the line; null when it cannot be changed. */
  change: (() => void) | null,
): HTMLElement {
  const row = rowFor(task);
  row.classList.add("item");
  if (standing === "rang" || standing === "glow") row.classList.add("rang");
  if (standing === "glow") row.classList.add("glow");

  const reminder = reminderOf(task.text);
  const words = document.createElement("div");
  words.className = "words";
  words.append(span("what", reminder?.label ?? task.text));
  if (reminder) {
    // The bell says when it rings: how the line was read.
    const text = chipText(reminder, now, task.done);
    const chip = change ? button("at", `Change: ${text}`, change) : span("at", "");
    chip.append(icon("bell", BELL), text);
    words.append(chip);
  } else if (isUnread(task.text)) {
    const chip = span("at unread", "not read");
    chip.title = "This looks like a time, but it can't be read, so it will not ring";
    words.append(chip);
  }

  if (!task.done) {
    const mark = comesRound(task.text)
      ? repeatOf(standing === "rang" || standing === "glow", seen)
      : circleOf(task, actions);
    row.append(mark, words);
    return row;
  }
  row.classList.add("done");
  // Ticked as it rang: that is not to say it was done, so it is not struck through.
  if (reminder && !comesRound(task.text)) row.classList.add("rung");
  // With nothing to be reminded of, the tick comes off with no question.
  const press = reminder ? actions.ask : actions.tick && actions.again;
  row.append(
    checkOf(reminder ? "Remind again?" : "Not done", press && (() => press(task))),
    words,
  );
  if (asking && reminder) {
    row.classList.add("asking");
    row.append(questionOf("Remind again?", task, actions));
  }
  return row;
}
