// What the Rust commands answer with, and how to read it. No DOM or Tauri imports.

export type ApiResult = {
  /** 0 for a network error or a timeout. */
  status: number;
  retryAfter: number | null;
  /** The `ETag` header as it came, to send back unchanged. */
  etag?: string | null;
  /** Null when the reply is not JSON. */
  body: Record<string, unknown> | null;
};

export type ServerNote = { content: string; version: number };

/** A note in Andy's list. */
export type ListedNote = { uid: string; title: string; version: number };

/** What Rust tells a window after each question about the list. */
export type ListRound = {
  /** 200 or 304 when Andy answered; 0 for no answer; otherwise the error's status. */
  status: number;
  notes: ListedNote[];
};

/**
 * True when the reply says the note is gone: deleted (`410`), or never saved or deleted for
 * good (`404` with Andy's own words). A bare `404` from a host with nothing deployed is not.
 */
export function noteGone(result: ApiResult): boolean {
  return (
    result.status === 410 ||
    (result.status === 404 && result.body?.error === "no such note")
  );
}

/** The note in a reply, or null when the reply is anything else. */
export function serverNote(result: ApiResult): ServerNote | null {
  const { content, version } = result.body ?? {};
  if (result.status !== 200 || typeof content !== "string" || typeof version !== "number") {
    return null;
  }
  return { content: content.replace(/\r\n?/g, "\n"), version };
}

/** What to tell the owner when connecting does not give the note. */
export function problem(result: ApiResult): string {
  if (result.status === 0 || result.status === 408) return "Can't reach the server";
  if (result.status === 401) return "Token rejected";
  if (result.status === 429) {
    const minutes = Math.ceil((result.retryAfter ?? 60) / 60);
    return `Locked after wrong tries. Try again in ${minutes} min`;
  }
  if (result.status >= 500) return "The server is not available, try again";
  return "No note at that address";
}

/**
 * What All notes says after asking to delete a note; null when there is nothing to say.
 * 202 is Rust's: the note's own window deletes it, and says itself if it cannot.
 */
export function deleteProblem(status: number): string | null {
  if (status === 200 || status === 202) return null;
  if (status === 401) return "Signed out, check token";
  return status === 0 || status >= 500 ? "Can't delete while offline" : "Can't delete this note";
}

/**
 * Where the cursor belongs after the text changed under it: it stays with the text around it,
 * moving along when something was added or removed before it.
 */
export function movedCursor(before: string, after: string, position: number): number {
  const limit = Math.min(before.length, after.length);
  let start = 0;
  while (start < limit && before[start] === after[start]) start += 1;
  if (position <= start) return position;
  let end = 0;
  while (end < limit - start && before[before.length - 1 - end] === after[after.length - 1 - end]) {
    end += 1;
  }
  if (position >= before.length - end) return position + after.length - before.length;
  // Inside the changed part: the end of the new part is as near as there is.
  return after.length - end;
}
