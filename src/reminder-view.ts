// What only a Reminder does in its window: it rings at the time an item starts with, and its
// row glows (functional spec 17.6). The rest of the view is list-view.ts.

import { itemOf } from "./cards";
import { ring } from "./chime";
import type { ListActions, ListBehaviour, ListHost } from "./list-view";
import {
  judge,
  keyOf,
  loadRung,
  reminderOf,
  saveRung,
  standings,
  untilNextMinute,
} from "./reminder";
import { type Task, tasksOf } from "./tasks";

/** How long a reminder's row glows after it rings. */
const GLOW_MS = 10_000;

export function reminderItems(
  host: ListHost,
  /** The note, which tells its reminders from those of another. */
  uid: string,
  /** Brings the window in front of the others when a reminder is due. */
  bringForward: () => void,
): ListBehaviour {
  const { editor } = host;
  /** The wait for the next whole minute, while a reminder is open. */
  let reminding: ReturnType<typeof setTimeout> | undefined;
  /** The reminders whose rows glow now, by key, until the time given. */
  const glowing = new Map<string, number>();
  const isReminder = () => host.kind() === "reminder";

  function cards(tasks: Task[], asked: Task | null, actions: ListActions): Node[] {
    const now = Date.now();
    const standing = standings(tasks, uid, now, loadRung());
    const list = document.createElement("ul");
    list.className = "tasks";
    list.setAttribute("aria-label", "Reminders");
    list.append(
      ...tasks.map((task, at) => {
        const reminder = reminderOf(task.text);
        const until = reminder ? glowing.get(keyOf(uid, reminder)) : undefined;
        const glows = standing[at] === "rang" && until !== undefined && until > now;
        return itemOf(task, actions, task === asked, glows ? "glow" : standing[at]);
      }),
    );
    return [list];
  }

  /** Looks at the clock: a reminder whose time has come rings, and its row turns due. */
  function look(): void {
    // What is being typed is not a reminder yet; it is looked at when the editing is done.
    if (!isReminder() || !host.ready() || host.editing()) return;
    const before = loadRung();
    const found = judge(tasksOf(editor.value), uid, Date.now(), before);
    if (JSON.stringify(found.rung) !== JSON.stringify(before)) saveRung(found.rung);
    if (!found.ring) return;
    ring();
    bringForward();
    // The row glows for a few seconds, then rests as a reminder that has rung.
    for (const key of found.fresh) {
      glowing.set(key, Date.now() + GLOW_MS);
      setTimeout(() => {
        glowing.delete(key);
        if (isReminder() && !host.editing()) host.draw();
      }, GLOW_MS + 50);
    }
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
    cards,
    look,
    schedule,
  };
}
