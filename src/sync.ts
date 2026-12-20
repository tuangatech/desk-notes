// The sync engine for one connection (technical design, section 6). No DOM or Tauri imports.

import type { Note } from "./buffer";
import { type ApiResult, type ListRound, noteGone, serverNote } from "./reply";

export type SyncServer = {
  get(ifNoneMatch: number | null): Promise<ApiResult>;
  put(content: string, baseVersion: number): Promise<ApiResult>;
};

export type SyncEditor = {
  /** Shows text from the server, keeping the cursor where it was in the text. */
  show(text: string): void;
  /** True while an input method is composing a character. */
  composing(): boolean;
};

export type SyncDeps = {
  server: SyncServer;
  editor: SyncEditor;
  /** Writes the note to disk. */
  save(note: Note): void;
  /** The note or the status changed. */
  changed(): void;
  /**
   * Called when Andy says the note is gone and nothing here is unsent: the window closes and
   * the local copy is set aside. Never called for the main note.
   */
  gone?(): void;
  /**
   * The note is the Focus or the Reminders, which the app always has: instead of going it is
   * emptied, and it may be on the server although it was made here.
   */
  fixed?: boolean;
  /** Keeps the copy on disk under another name, before it is emptied. */
  setAside?(): Promise<void>;
  /** Ask every this many ms; null when the list (`listed`) says when to ask. Default 30 000. */
  pollEvery?: number | null;
  /** The note is Andy's main one, which is never closed for being missing. */
  isMain?: boolean;
};

const IDLE_MS = 1_000;
const MAX_WAIT_MS = 10_000;
const POLL_MS = 30_000;
/** How long a save is reported as "just now". */
const JUST_NOW_MS = 60_000;
const BACKOFF_MS = [5_000, 10_000, 30_000, 60_000];
/** The server counts characters by code point, and so must this. */
const MAX_CHARS = 100_000;

function tooLong(text: string): boolean {
  return text.length > MAX_CHARS && [...text].length > MAX_CHARS;
}

/**
 * True for a reply that means "not now" and not "not this text": no answer, a timeout, a server
 * error, a host with nothing deployed behind it (404), or a `200` that is not Andy's reply.
 */
function notNow(status: number): boolean {
  return status === 0 || status === 200 || status === 404 || status === 408 || status >= 500;
}

const ROUTINE = new Set(["", "Saved", "Saved · just now", "Unsaved changes", "Updated"]);

/** True for a status line that says nothing is wrong: a Focus does not show those. */
export const isRoutine = (status: string): boolean => ROUTINE.has(status);

/** The status line for a save Andy refused because it has 20 notes. */
const FULL = "Not saved: 20 notes already";

export class Sync {
  /** The newest server version seen, used by the poll. */
  private seenVersion: number;
  private inflight = false;
  private again = false;
  private saves = 0;
  private pushing: Promise<void> | null = null;
  /** The check under way; it resolves as `poll` does. */
  private asking: Promise<boolean> | null = null;
  private stopped = false;
  /** The token was rejected: trying it again would lock the API. */
  private rejected = false;
  private waitUntil = 0;
  private lockedUntil = 0;
  private retries = 0;
  private offline = false;
  private refusedText: string | null = null;
  /** Another device's text was replaced: what to say, and the backup that holds it. */
  private notice: { text: string; backup: number | null } | null = null;
  private savedAt: number | null = null;
  private updated = false;
  private idleTimer: ReturnType<typeof setTimeout> | undefined;
  private maxTimer: ReturnType<typeof setTimeout> | undefined;
  private retryTimer: ReturnType<typeof setTimeout> | undefined;
  private pollTimer: ReturnType<typeof setInterval> | undefined;
  /** A save was refused because Andy has 20 notes; it is tried again when the list shrinks. */
  private full = false;

  /** `note` is the live local copy; the engine updates it in place. */
  constructor(
    private readonly note: Note,
    private readonly deps: SyncDeps,
  ) {
    this.seenVersion = note.base_version;
  }

  start(): Promise<void> {
    const every = this.deps.pollEvery === undefined ? POLL_MS : this.deps.pollEvery;
    if (every !== null) this.pollTimer = setInterval(() => void this.poll(), every);
    if (this.note.dirty) return this.push();
    // A note made here is not on the server yet: there is nothing to read. The Focus and the
    // Reminders may be there all the same, made on another computer.
    return this.note.created_here && !this.deps.fixed ? Promise.resolve() : this.poll().then(() => {});
  }

  /**
   * Andy's list, as Rust asked for it. A note whose listed version is not the one seen is
   * read; one that is missing is asked for, since a list may be stale or older than the note
   * (never closed on that alone). With 20 notes a refused save waits for room.
   */
  listed(round: ListRound, uid: string): void {
    if (round.status !== 200 && round.status !== 304) return;
    const entry = round.notes.find((note) => note.uid === uid);
    if (this.full && round.notes.length < 20) {
      this.full = false;
      void this.push();
    }
    // A note made here is on no list until its first save. One that is listed all the same is
    // the Focus or the Reminders, made elsewhere.
    if (this.note.created_here && !(entry && this.deps.fixed)) return;
    if (!entry || entry.version !== this.seenVersion) void this.poll();
  }

  stop(): void {
    this.stopped = true;
    clearInterval(this.pollTimer);
    clearTimeout(this.idleTimer);
    clearTimeout(this.maxTimer);
    clearTimeout(this.retryTimer);
  }

  /** Call after the editor's text has been put in the note. */
  edit(): void {
    this.note.dirty = true;
    this.updated = false;
    this.deps.save(this.note);
    clearTimeout(this.idleTimer);
    this.idleTimer = setTimeout(() => void this.push(), IDLE_MS);
    this.maxTimer ??= setTimeout(() => void this.push(), MAX_WAIT_MS);
    this.deps.changed();
  }

  /** The window has focus again, or the network is back. */
  wake(): void {
    this.waitUntil = 0;
    void this.push();
    // Does nothing if that push is under way.
    void this.poll();
  }

  /**
   * Asks Andy now, before the app changes the text by itself, which must not be written over
   * newer text from another device. False when that cannot be known, as with no network. With
   * unsent text it is true: that will be saved over Andy's all the same.
   */
  async latest(): Promise<boolean> {
    if (this.note.dirty) return true;
    if (this.note.created_here && !this.deps.fixed) return true;
    const current = await this.poll();
    return current || this.note.dirty;
  }

  /** Resolves when nothing more is being sent. */
  push(): Promise<void> {
    if (this.pushing) {
      this.again = true;
      return this.pushing;
    }
    this.pushing = this.runPush();
    return this.pushing;
  }

  /** How the connection is doing, as far as the replies have told. */
  get health(): "ok" | "offline" | "signed-out" | "locked" {
    if (this.rejected) return "signed-out";
    if (Date.now() < this.lockedUntil) return "locked";
    return this.offline ? "offline" : "ok";
  }

  /** True while the status line is the conflict notice. */
  get noticeShown(): boolean {
    return this.notice !== null && this.status() === this.notice.text;
  }

  /**
   * Removes the notice and returns its backup. Does nothing while something more urgent is
   * shown in its place, as the owner has then not seen it.
   */
  dismissNotice(): number | null {
    if (!this.notice || !this.noticeShown) return null;
    const { backup } = this.notice;
    this.notice = null;
    this.deps.changed();
    return backup;
  }

  /** What the status line should say; empty for nothing. */
  status(): string {
    if (this.rejected) return "Signed out, check token";
    if (Date.now() < this.lockedUntil) return "Locked, trying again later";
    if (this.note.dirty && tooLong(this.note.text)) {
      return "Too long to save (limit 100 000 characters)";
    }
    if (this.full && this.note.dirty) return FULL;
    if (this.note.dirty && this.note.text === this.refusedText) return "Can't save: app problem";
    if (this.offline) {
      return this.note.dirty ? "Not saved, retrying…" : "Can't reach the server";
    }
    if (this.notice) return this.notice.text;
    if (this.note.dirty) return "Unsaved changes";
    if (this.updated) return "Updated";
    if (this.savedAt === null) return "";
    return Date.now() - this.savedAt < JUST_NOW_MS ? "Saved · just now" : "Saved";
  }

  private async runPush(): Promise<void> {
    do {
      this.again = false;
      // Always awaited, so `pushing` is set before it is cleared below.
      await this.pushOnce();
    } while (this.again);
    this.pushing = null;
  }

  private get blocked(): boolean {
    return this.stopped || this.rejected || Date.now() < this.lockedUntil;
  }

  private async pushOnce(): Promise<void> {
    clearTimeout(this.idleTimer);
    clearTimeout(this.maxTimer);
    this.maxTimer = undefined;
    const note = this.note;
    // A copy still waiting for the server's note has nothing to send, unless the note was
    // made here: its first save is what makes it.
    if (this.blocked || (note.base_version === 0 && !note.created_here)) return;
    if (Date.now() < this.waitUntil || this.full) return;
    if (note.text === note.synced_text) {
      if (note.dirty) {
        note.dirty = false;
        this.deps.save(note);
        this.deps.changed();
      }
      if (this.seenVersion !== note.base_version) {
        // A newer text was passed over while there was typing to send.
        this.seenVersion = note.base_version;
        void this.poll();
      }
      return;
    }
    if (note.text === this.refusedText || tooLong(note.text)) {
      this.deps.changed();
      return;
    }
    this.inflight = true;
    this.saves += 1;
    const sent = note.text;
    let result: ApiResult;
    try {
      result = await this.deps.server.put(sent, note.base_version);
    } catch {
      result = { status: 0, retryAfter: null, body: null };
    }
    this.inflight = false;
    if (this.stopped) return;

    const { version, conflict, backup_id } = result.body ?? {};
    if (result.status === 409 && result.body?.error === "20 notes already") {
      this.reached();
      this.full = true;
    } else if (noteGone(result)) {
      // Blank text for a note Andy does not have: nothing to keep, and nothing to send.
      this.reached();
      if (this.deps.isMain || note.created_here) return;
      if (this.deps.fixed) {
        note.synced_text = sent;
        note.dirty = note.text !== sent;
        void this.startAgain();
      } else {
        this.deps.gone?.();
      }
      return;
    } else if (result.status === 200 && typeof version === "number") {
      this.reached();
      // `version` 0: blank text for a note Andy has not stored. It counts as sent, and the
      // note stays one that is made here.
      if (version > 0) {
        note.base_version = this.seenVersion = version;
        delete note.created_here;
      }
      note.synced_text = sent;
      note.dirty = note.text !== sent;
      this.savedAt = Date.now();
      if (conflict === true) {
        this.notice = {
          text: `Another device changed this note. Its text was kept as backup #${String(backup_id)}`,
          backup: typeof backup_id === "number" ? backup_id : null,
        };
      }
    } else if (result.status === 401 || result.status === 429) {
      this.refused(result);
    } else if (notNow(result.status)) {
      this.unreachable();
    } else {
      this.reached();
      this.refusedText = sent;
    }
    this.deps.save(note);
    this.deps.changed();
  }

  /**
   * The Focus or the Reminders was deleted elsewhere (functional spec 18.3): it stays, empty,
   * and the next text typed brings it back. The text it had is kept under another name first.
   */
  private async startAgain(): Promise<void> {
    if (this.deps.editor.composing()) return;
    const note = this.note;
    if (note.text.trim() !== "") {
      try {
        await this.deps.setAside?.();
      } catch {
        return; // Asked again at the next check.
      }
    }
    // Typed meanwhile: that brings the note back as it is, and its copy is written again.
    if (this.stopped || note.dirty) {
      this.deps.save(note);
      return;
    }
    Object.assign(note, { text: "", synced_text: "", base_version: 0, created_here: true });
    this.seenVersion = 0;
    this.savedAt = null;
    this.updated = false;
    this.notice = null;
    this.deps.editor.show("");
    this.deps.save(note);
    this.deps.changed();
  }

  /**
   * Andy no longer has the note. With unsent text the next save brings it back (changed text
   * revives a deleted note, other text creates a deleted-for-good one again); with none, the
   * window goes. The main note is never closed, and a Focus or Reminders of the app is
   * emptied instead.
   */
  private vanished(): void {
    if (this.deps.isMain || this.note.created_here) return;
    if (this.note.dirty && this.note.text !== this.note.synced_text) {
      void this.push();
    } else if (this.deps.fixed) {
      this.note.dirty = false;
      void this.startAgain();
    } else {
      this.deps.gone?.();
    }
  }

  /** Resolves to true when the note here is now as new as Andy's. */
  private poll(): Promise<boolean> {
    if (this.asking) return this.asking;
    if (this.blocked || this.inflight) return Promise.resolve(false);
    this.asking = this.ask();
    return this.asking;
  }

  private async ask(): Promise<boolean> {
    const saves = this.saves;
    let result: ApiResult;
    try {
      result = await this.deps.server.get(this.seenVersion);
    } catch {
      result = { status: 0, retryAfter: null, body: null };
    }
    this.asking = null;
    // A save overtook this reply: it may be older than what the server has now.
    if (this.stopped || this.inflight || this.saves !== saves) return false;

    const note = this.note;
    const found = serverNote(result);
    const wasOffline = this.offline;
    if (noteGone(result)) {
      this.reached();
      this.vanished();
    } else if (found) {
      this.reached();
      if (this.deps.editor.composing()) return false;
      this.seenVersion = found.version;
      if (!note.dirty && note.text === note.synced_text) {
        if (note.text !== found.content) {
          this.updated = note.base_version !== 0;
          this.deps.editor.show(found.content);
        }
        note.text = note.synced_text = found.content;
        note.base_version = found.version;
        // Made here, and found to be on the server already.
        delete note.created_here;
        this.deps.save(note);
      }
    } else if (result.status === 304) {
      this.reached();
    } else if (result.status === 401 || result.status === 429) {
      this.refused(result);
    } else if (notNow(result.status)) {
      // Only noted: the wait and the retry belong to saves, and a poll comes round anyway.
      this.offline = true;
    }
    this.deps.changed();
    // The server is back: send now what could not be sent, whose retry was just cancelled.
    if (wasOffline && !this.offline && note.dirty) void this.push();
    return found !== null || result.status === 304;
  }

  /** The server answered: forget the backoff. */
  private reached(): void {
    this.offline = false;
    this.retries = 0;
    this.waitUntil = 0;
    clearTimeout(this.retryTimer);
  }

  private refused(result: ApiResult): void {
    if (result.status === 401) {
      this.rejected = true;
      return;
    }
    const wait = (result.retryAfter ?? 60) * 1000;
    this.lockedUntil = Date.now() + wait;
    this.retryIn(wait);
  }

  private unreachable(): void {
    this.offline = true;
    const wait = BACKOFF_MS[Math.min(this.retries, BACKOFF_MS.length - 1)] ?? 60_000;
    this.retries += 1;
    this.waitUntil = Date.now() + wait;
    this.retryIn(wait);
  }

  private retryIn(ms: number): void {
    clearTimeout(this.retryTimer);
    // A little late, so that a timer that fires early does not find the wait unfinished.
    this.retryTimer = setTimeout(() => void this.push(), ms + 50);
  }
}
