// The sync engine for one connection (technical design, section 6). No DOM or Tauri imports.

import type { Note } from "./buffer";
import { type ApiResult, serverNote } from "./reply";

export type SyncServer = {
  get(ifNoneMatch: number): Promise<ApiResult>;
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

export class Sync {
  /** The newest server version seen, used by the poll. */
  private seenVersion: number;
  private inflight = false;
  private again = false;
  private saves = 0;
  private pushing: Promise<void> | null = null;
  private polling = false;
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

  /** `note` is the live local copy; the engine updates it in place. */
  constructor(
    private readonly note: Note,
    private readonly deps: SyncDeps,
  ) {
    this.seenVersion = note.base_version;
  }

  start(): Promise<void> {
    this.pollTimer = setInterval(() => void this.poll(), POLL_MS);
    return this.note.dirty ? this.push() : this.poll();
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
    // A copy still waiting for the server's note has nothing to send.
    if (this.blocked || note.base_version === 0 || Date.now() < this.waitUntil) return;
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
    if (result.status === 200 && typeof version === "number") {
      this.reached();
      note.base_version = this.seenVersion = version;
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

  private async poll(): Promise<void> {
    if (this.blocked || this.inflight || this.polling) return;
    this.polling = true;
    const saves = this.saves;
    let result: ApiResult;
    try {
      result = await this.deps.server.get(this.seenVersion);
    } catch {
      result = { status: 0, retryAfter: null, body: null };
    }
    this.polling = false;
    // A save overtook this reply: it may be older than what the server has now.
    if (this.stopped || this.inflight || this.saves !== saves) return;

    const note = this.note;
    const found = serverNote(result);
    const wasOffline = this.offline;
    if (found) {
      this.reached();
      if (this.deps.editor.composing()) return;
      this.seenVersion = found.version;
      if (!note.dirty && note.text === note.synced_text) {
        if (note.text !== found.content) {
          this.updated = note.base_version !== 0;
          this.deps.editor.show(found.content);
        }
        note.text = note.synced_text = found.content;
        note.base_version = found.version;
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
