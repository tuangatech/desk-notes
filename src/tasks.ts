// The tasks of a Focus, or the items of a Reminder, one for each card. What counts as a task, and how long it is, is
// decided by public/sticky-focus.js; ticked boxes by public/sticky-list.js. No DOM.

export type Task = {
  /** The line of the text it is on, from 0. */
  line: number;
  /** Without its indentation, bullet or number, and checkbox. */
  text: string;
  done: boolean;
};

export function tasksOf(text: string): Task[] {
  return text.split("\n").flatMap((line, index) => {
    const [length] = window.StickyFocus.taskLengths(line);
    if (length === undefined) return [];
    const box = window.StickyList.boxes(line)[0];
    return [
      {
        line: index,
        // What the rules counted is the end of the line, in characters.
        text: Array.from(line.normalize("NFC")).slice(-length).join(""),
        done: box !== undefined && line[box + 1] !== " ",
      },
    ];
  });
}

/** The length of the task on the line at `pos`; 0 when that line is no task. */
export function lengthAt(text: string, pos: number): number {
  const start = pos > 0 ? text.lastIndexOf("\n", pos - 1) + 1 : 0;
  const end = text.indexOf("\n", start);
  return window.StickyFocus.taskLengths(text.slice(start, end === -1 ? text.length : end))[0] ?? 0;
}

/** The edit that puts a line at the end of the text. */
export function appendEdit(text: string, line: string): ListEdit {
  const gap = text === "" || text.endsWith("\n") ? "" : "\n";
  return { from: text.length, to: text.length, insert: gap + line };
}

/** The text without the lines of these tasks. */
export function without(text: string, tasks: Pick<Task, "line">[]): string {
  const gone = new Set(tasks.map((task) => task.line));
  return text
    .split("\n")
    .filter((_, line) => !gone.has(line))
    .join("\n");
}

/** The edit that makes a done task open again: its ticked box goes, with the space after it. */
export function reopenEdit(text: string, task: Task): ListEdit {
  const lines = text.split("\n");
  const start = lines.slice(0, task.line).reduce((at, line) => at + line.length + 1, 0);
  const line = lines[task.line] ?? "";
  const [box] = window.StickyList.boxes(line);
  if (box === undefined) return { from: start, to: start, insert: "" };
  // The box is the three characters "[x]".
  const to = box + (line[box + 3] === " " ? 4 : 3);
  return { from: start + box, to: start + to, insert: "" };
}

/** The edit that ticks the task on a line: its box filled, or one put before its text. */
export function doneEdit(text: string, task: Task): ListEdit {
  const lines = text.split("\n");
  const start = lines.slice(0, task.line).reduce((at, line) => at + line.length + 1, 0);
  const line = lines[task.line] ?? "";
  const ticked = window.StickyList.toggleAction(line, 0);
  if (ticked) return { from: start + ticked.from, to: start + ticked.to, insert: "x" };
  // What comes before the task's own text is its indentation and bullet or number.
  const characters = Array.from(line.normalize("NFC"));
  const marker = characters.slice(0, characters.length - Array.from(task.text).length).join("");
  return { from: start + marker.length, to: start + marker.length, insert: "[x] " };
}
