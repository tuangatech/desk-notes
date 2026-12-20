// The form of a reminder, over the list of a Reminder (functional spec 17.5), opened by
// "+ Reminder" and by a click on a chip. What it writes is decided in reminder-choice.ts.

import { element } from "./dom";
import { type Choice, choiceOf, lineOf, newChoice, type Repeat, scheduleOf } from "./reminder-choice";
import { read, write as bracket } from "./schedule";
import { appendEdit, reopenEdit, type Task, tasksOf } from "./tasks";

export function reminderForm(
  editor: HTMLTextAreaElement,
  /** Changes the text the same way as typing. */
  write: (edit: ListEdit) => void,
  /** A line was added or changed: it may be due already. */
  written: (added: boolean) => void,
) {
  const add = element("#write-reminder");
  const form = element<HTMLFormElement>("#reminder-form");
  const what = element<HTMLInputElement>("#reminder-what");
  const repeatBox = element<HTMLSelectElement>("#reminder-repeat");
  const dayButtons = [...form.querySelectorAll<HTMLButtonElement>("[data-day]")];
  const ofMonth = element<HTMLInputElement>("#reminder-of-month");
  const date = element<HTMLInputElement>("#reminder-date");
  const time = element<HTMLInputElement>("#reminder-time");
  const writes = element("#reminder-writes");
  const problem = element("#reminder-problem");
  const save = element<HTMLButtonElement>("#reminder-add");
  /** The line being changed: what it said, and where. Null while a new one is made. */
  let changing: { line: string; at: number } | null = null;

  const often = (): Choice["often"] =>
    form.querySelector<HTMLInputElement>('[name="often"]:checked')?.value === "repeat"
      ? "repeat"
      : "once";

  const chosen = (): Choice => ({
    what: what.value,
    often: often(),
    repeat: repeatBox.value as Repeat,
    days: dayButtons
      .filter((day) => day.getAttribute("aria-pressed") === "true")
      .map((day) => Number(day.dataset.day)),
    ofMonth: ofMonth.value,
    date: date.value,
    time: time.value,
  });

  /** Shows the fields that count for the choice, and the line it writes. */
  function draw(): void {
    const choice = chosen();
    const repeating = choice.often === "repeat";
    const shown = {
      repeat: repeating,
      days: repeating && choice.repeat === "days",
      month: repeating && choice.repeat === "monthly",
      date: !repeating || choice.repeat === "yearly",
    };
    for (const field of form.querySelectorAll<HTMLElement>("[data-show]")) {
      field.hidden = !shown[field.dataset.show as keyof typeof shown];
    }
    writes.textContent = lineOf(choice) ?? "";
    problem.textContent = "";
  }

  function fill(choice: Choice): void {
    what.value = choice.what;
    for (const radio of form.querySelectorAll<HTMLInputElement>('[name="often"]')) {
      radio.checked = radio.value === choice.often;
    }
    repeatBox.value = choice.repeat;
    for (const day of dayButtons) {
      day.setAttribute("aria-pressed", String(choice.days.includes(Number(day.dataset.day))));
    }
    ofMonth.value = choice.ofMonth;
    date.value = choice.date;
    time.value = choice.time;
    draw();
  }

  function show(choice: Choice): void {
    fill(choice);
    form.hidden = false;
    save.textContent = changing ? "Save" : "Add";
    what.focus();
  }

  function close(): void {
    form.hidden = true;
    changing = null;
  }

  /** Where the line being changed is now: another device may have moved it. */
  function placeOf(lines: string[], { line, at }: { line: string; at: number }): number {
    return lines[at] === line ? at : lines.indexOf(line);
  }

  function submit(): void {
    const choice = chosen();
    const schedule = scheduleOf(choice);
    const line = lineOf(choice);
    if (line === null) {
      problem.textContent = "missing" in schedule ? schedule.missing : "";
      return;
    }
    if (editor.readOnly) return;
    const text = editor.value;
    const added = !changing;
    if (!changing) {
      write(appendEdit(text, line));
    } else {
      const lines = text.split("\n");
      const at = placeOf(lines, changing);
      if (at < 0) {
        problem.textContent = "That line has changed meanwhile. Close this and try again.";
        return;
      }
      const start = lines.slice(0, at).reduce((sum, one) => sum + one.length + 1, 0);
      const from = start + scheduleAt(lines[at]);
      const moved = scheduleIn(lines[at].slice(scheduleAt(lines[at]))) !== scheduleIn(line);
      // Its indentation and bullet stay, and its box unless the time is another.
      write({ from, to: start + lines[at].length, insert: line });
      if (moved) reopen(at);
    }
    close();
    written(added);
  }

  /** The schedule a text starts with, in one spelling; empty for none. */
  function scheduleIn(text: string): string {
    const found = read(text);
    return found && found !== "unreadable" ? bracket(found.schedule) : "";
  }

  /** A new time is one to ring at: the line's tick goes. */
  function reopen(at: number): void {
    const task = tasksOf(editor.value).find((one) => one.line === at);
    if (task?.done) write(reopenEdit(editor.value, task));
  }

  /** Where the schedule's bracket starts on a line: the first one, or the first after the box. */
  function scheduleAt(line: string): number {
    const [box] = window.StickyList.boxes(line);
    return line.indexOf("[", box === undefined ? 0 : box + 3);
  }

  /** What the button and Ctrl+N do: an empty form, unless one is open. */
  function start(): void {
    if (add.hidden || !form.hidden) return;
    changing = null;
    show(newChoice(Date.now()));
  }

  add.addEventListener("click", start);
  form.addEventListener("input", draw);
  form.addEventListener("change", draw);
  for (const day of dayButtons) {
    day.addEventListener("click", () => {
      day.setAttribute("aria-pressed", String(day.getAttribute("aria-pressed") !== "true"));
      draw();
    });
  }
  form.addEventListener("submit", (event) => {
    event.preventDefault();
    submit();
  });
  element("#reminder-cancel").addEventListener("click", close);
  form.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && !event.isComposing) close();
  });

  return {
    busy: (): boolean => !form.hidden,
    /** The button is there while the list is shown and can be changed. */
    offer(shown: boolean): void {
      add.hidden = !shown || editor.readOnly;
      if (!shown) close();
    },
    start,
    /** A chip was clicked: the form with that line in it. */
    open(task: Task): void {
      const found = read(task.text);
      if (!found || found === "unreadable" || editor.readOnly) return;
      changing = { line: editor.value.split("\n")[task.line], at: task.line };
      show(choiceOf(found.schedule, found.words, Date.now()));
    },
  };
}
