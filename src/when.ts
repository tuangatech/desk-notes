// When a note was last saved, as its card in All notes shows it.

/**
 * The time for a note saved today, else the date, with the year when it is not this one.
 * Andy's times are UTC, as "2026-12-11 14:02:11". Empty for none, or for anything else.
 */
export function when(saved: string | null, now: Date, locale?: string): string {
  if (saved === null) return "";
  const at = new Date(`${saved.replace(" ", "T")}Z`);
  if (Number.isNaN(at.getTime())) return "";
  if (at.toDateString() === now.toDateString()) {
    return at.toLocaleTimeString(locale, { hour: "numeric", minute: "2-digit" });
  }
  const year = at.getFullYear() === now.getFullYear() ? undefined : "numeric";
  return at.toLocaleDateString(locale, { month: "short", day: "numeric", year });
}
