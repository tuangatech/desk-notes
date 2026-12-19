// What a note is (functional spec 14 and 17): chosen when it is made, and never changed.

export type Kind = "note" | "focus" | "reminder";

/** A list of one item on each line, shown as cards and typed as plain text. */
export type ListKind = Exclude<Kind, "note">;

export const isList = (kind: Kind): kind is ListKind => kind !== "note";

/** A name this version does not have is a note. */
export const kindNamed = (name: unknown): Kind =>
  name === "focus" || name === "reminder" ? name : "note";

/** What a new, empty one is called. */
export const NEW_NAMES: Record<Kind, string> = {
  note: "New note",
  focus: "New focus",
  reminder: "New reminder",
};
