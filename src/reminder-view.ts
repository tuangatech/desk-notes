// What only a Reminder does in its window: it rings at the time an item starts with, and its
// row glows (functional spec 17.6). The rest of the view is list-view.ts.

import { itemOf } from "./cards";
import { ring } from "./chime";
import type { ListActions, ListBehaviour, ListHost } from "./list-view";
import {
  answered,
  anyOnce,
  countWords,
  finished,
  type Judgement,
  judge,
  keyOf,
  loadRung,
  openCount,
  reminderOf,
  rungOnce,
  saveRung,
  standings,
  untilNextMinute,
} from "./reminder";
import { itemLines } from "./item-lines";
import { reminderForm } from "./reminder-form";
import { withYear } from "./schedule";
import { doneEdit, type Task, tasksOf } from "./tasks";

/** How long a reminder's row glows after it rings. */
const GLOW_MS = 10_000;

export function reminderItems(
  host: ListHost,
  /** The note, which tells its reminders from those of another. */
  uid: string,
  /** Brings the window in front of the others when a reminder is due. */
  bringForward: () => void,
  /** Asks for the latest text; false when it cannot be had now. */
  latest: () => Promise<boolean>,
): ListBehaviour {
  const { editor } = host;
  /** The wait for the next whole minute, while a reminder is open. */
  let reminding: ReturnType<typeof setTimeout> | undefined;
  /** The reminders whose rows glow now, by key, until the time given. */
  const glowing = new Map<string, number>();
  /** The wait before years are written into the text: not while it is being put there. */
  let filling: ReturnType<typeof setTimeout> | undefined;
  const isReminder = () => host.kind() === "reminder";
  /** The thin line under each item in the editing view. */
  const dividers = itemLines(editor, isReminder);

  const form = reminderForm(
    editor,
    (edit) => host.write(edit),
    (added) => {
      if (added) host.showLast();
      look();
    },
  );

  /** A click on the repeat sign of one that has rung. */
  function seen(task: Task): void {
    const reminder = reminderOf(task.text);
    if (!reminder) return;
    saveRung(answered(loadRung(), keyOf(uid, reminder)));
    host.draw();
  }

  /** The open items with a date and no year, as the edits that write it, the last line first. */
  function years(): ListEdit[] {
    const now = Date.now();
    const lines = editor.value.split("\n");
    return tasksOf(editor.value)
      .filter((task) => !task.done && withYear(task.text, now) !== null)
      .flatMap((task) => {
        const line = lines[task.line];
        const [box] = window.StickyList.boxes(line);
        // The schedule's bracket is the first one, or the first after the box.
        const at = line.indexOf("[", box === undefined ? 0 : box + 3);
        const added = at < 0 ? null : withYear(line.slice(at), now);
        if (added === null) return [];
        const before = lines.slice(0, task.line);
        const start = before.reduce((sum, one) => sum + one.length + 1, 0);
        return [{ from: start + at, to: start + line.length, insert: added }];
      })
      .reverse();
  }

  function cards(tasks: Task[], asked: Task | null, actions: ListActions): Node[] {
    const now = Date.now();
    const standing = standings(tasks, uid, loadRung());
    const list = document.createElement("ul");
    list.className = "tasks";
    list.setAttribute("aria-label", "Reminders");
    list.append(
      ...tasks.map((task, at) => {
        const reminder = reminderOf(task.text);
        const until = reminder ? glowing.get(keyOf(uid, reminder)) : undefined;
        // Also one that was ticked as it rang.
        const glows = until !== undefined && until > now;
        const state = glows ? "glow" : standing[at];
        const change = editor.readOnly ? null : () => form.open(task);
        return itemOf(task, actions, task === asked, state, now, () => seen(task), change);
      }),
    );
    return [list];
  }

  /** Looks at the clock: a reminder whose time has come rings, and its row turns due. */
  function look(): void {
    // What is being typed is not a reminder yet; it is looked at when the editing is done.
    if (!isReminder() || !host.ready() || host.editing()) return;
    // First the years: the line is what says which date was meant.
    if (!editor.readOnly && years().length > 0) {
      clearTimeout(filling);
      filling = setTimeout(() => {
        if (!isReminder() || editor.readOnly || host.editing()) return;
        for (const edit of years()) host.write(edit);
        look();
      });
      return;
    }
    const found = remember();
    if (found.ring) announce(found.fresh);
    void tickRung();
  }

  /** `judge`, with what it learns kept. */
  function remember(): Judgement {
    const before = loadRung();
    const found = judge(tasksOf(editor.value), uid, Date.now(), before);
    if (JSON.stringify(found.rung) !== JSON.stringify(before)) saveRung(found.rung);
    return found;
  }

  function announce(fresh: string[]): void {
    ring(anyOnce(tasksOf(editor.value), uid, fresh));
    bringForward();
    // The row glows for a few seconds, then rests as a reminder that has rung.
    for (const key of fresh) {
      glowing.set(key, Date.now() + GLOW_MS);
      setTimeout(() => {
        glowing.delete(key);
        if (isReminder() && !host.editing()) host.draw();
      }, GLOW_MS + 50);
    }
    host.draw();
  }

  const toTick = () => rungOnce(tasksOf(editor.value), uid, loadRung());

  /** Whether a tick is waiting for the latest text. */
  let ticking = false;

  /**
   * A one-time reminder that has rung is ticked (functional spec 17.6). The app writes this by
   * itself, so it takes the latest text first; without it, it tries again at the next look.
   */
  async function tickRung(): Promise<void> {
    if (ticking || editor.readOnly || toTick().length === 0) return;
    ticking = true;
    const current = await latest().catch(() => false);
    ticking = false;
    // The form holds the line it changes: it is ticked after the form is closed.
    if (!current || !isReminder() || editor.readOnly || host.editing() || form.busy()) return;
    for (const task of toTick()) host.write(doneEdit(editor.value, task));
    // Seen ticked at once, so that "Remind again?" is not ticked straight back.
    remember();
    host.draw();
  }

  /** Wakes at each whole minute while a reminder is open, and not at all otherwise. */
  function schedule(): void {
    clearTimeout(reminding);
    reminding = undefined;
    const open =
      isReminder() && tasksOf(editor.value).some((task) => !task.done && reminderOf(task.text));
    if (!open) return;
    reminding = setTimeout(() => {
      look();
      schedule();
    }, untilNextMinute(Date.now()));
  }

  return {
    label: "Reminders",
    none: "No reminders yet",
    marks: false,
    tally: (tasks) => countWords(openCount(tasks)),
    clearable: finished,
    cards,
    drawn: (shown) => {
      form.offer(shown);
      dividers.update();
    },
    follow: dividers.update,
    textSet: dividers.update,
    add: () => form.start(),
    look,
    schedule,
  };
}
