// The tasks of a Focus, one for each card. What counts as a task, and how long it is, is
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
