// Shares the note's color through Andy, so that every computer shows the same one.
// No DOM or Tauri imports. Rules: technical design 15.5; Andy side: Andy spec 13.7.
//
// Built for the main note, which is the only one this version has. With several notes Rust
// takes over (design 15.5) and these rules move with it.

import { type Color, isColor, type PreferenceStore } from "./preferences";
import type { ApiResult } from "./reply";

export type ColorServer = {
  /** `GET /api/sticky/notes`; `etag` is the one the last list gave, sent back as it came. */
  list(etag: string | null): Promise<ApiResult>;
  /** `PATCH /api/sticky/notes/main`. */
  setColor(color: string): Promise<ApiResult>;
};

export type ColorScreen = {
  /** Whether there is a connection to ask. */
  connected(): boolean;
  /** The color in the preferences changed from elsewhere: show it. */
  changed(): void;
};

const POLL_MS = 30_000;
/** A focus event is not a reason to ask again right after an answer. */
const MIN_GAP_MS = 5_000;

const none: ApiResult = { status: 0, retryAfter: null, body: null };

/** Main's entry in the list; undefined when the reply is not Andy's list. */
function mainEntry(result: ApiResult): Record<string, unknown> | undefined {
  const notes = result.body?.notes;
  if (result.status !== 200 || !Array.isArray(notes)) return undefined;
  return notes.find(
    (note): note is Record<string, unknown> =>
      typeof note === "object" && note !== null && (note as { uid?: unknown }).uid === "main",
  );
}

export class ColorSync {
  private etag: string | null = null;
  /** The list had a `color` field, so this Andy stores colors. */
  private supported = false;
  /** Counts picks and sent colors: a list asked for before the last one is not trusted. */
  private epoch = 0;
  private busy = false;
  /** Set by a `401`: nothing more is sent until a new connection is made. */
  private signedOut = false;
  private waitUntil = 0;
  private lastTick = -Infinity;
  private timer: ReturnType<typeof setInterval> | undefined;

  constructor(
    private readonly preferences: PreferenceStore,
    private readonly server: ColorServer,
    private readonly screen: ColorScreen,
    private readonly now: () => number = Date.now,
  ) {}

  /** Asks every 30 s, starting now. */
  start(): void {
    this.timer ??= setInterval(() => void this.tick(), POLL_MS);
    void this.tick();
  }

  stop(): void {
    clearInterval(this.timer);
    this.timer = undefined;
  }

  /** A connection was saved: the address or token may be new, so ask again. */
  resume(): void {
    this.signedOut = false;
    this.waitUntil = 0;
    this.etag = null;
    this.supported = false;
    this.epoch += 1;
    void this.tick();
  }

  /** A swatch was picked: kept and shown at once, then sent when Andy can take it. */
  async pick(color: Color): Promise<void> {
    this.epoch += 1;
    const saving = this.preferences.update({ color, color_set: true, color_pending: true });
    // While a request is under way it sends this color when it returns.
    if (!this.busy) void this.tick(true);
    await saving;
  }

  /** One round: the list, then the color if it has to be sent. Never rejects. */
  async tick(force = false): Promise<void> {
    const at = this.now();
    if (this.busy || this.signedOut || at < this.waitUntil || !this.screen.connected()) return;
    if (!force && at - this.lastTick < MIN_GAP_MS) return;
    this.busy = true;
    this.lastTick = at;
    try {
      await this.round();
    } catch {
      // Whatever it was, the next round starts again from the list.
    } finally {
      this.busy = false;
    }
  }

  private async round(): Promise<void> {
    const asked = this.epoch;
    const result = await this.ask(() => this.server.list(this.etag));
    if (!result) return;
    if (result.status === 200) {
      const main = mainEntry(result);
      this.supported = main !== undefined && "color" in main;
      // Never from a list that was asked for before the last pick or send.
      if (asked === this.epoch) {
        this.etag = result.etag ?? null;
        if (main && this.supported) this.take(main.color);
      }
    } else if (result.status !== 304) {
      return;
    }
    if (this.supported) await this.send();
  }

  /** What the list says, when nothing here waits to be sent. */
  private take(listed: unknown): void {
    const { current } = this.preferences;
    if (current.color_pending) return;
    if (typeof listed === "string") {
      // A name this version does not know shows as blue and is never sent back.
      const color = isColor(listed) ? listed : "blue";
      if (color !== current.color || !current.color_set) {
        void this.preferences.update({ color, color_set: true });
        if (color !== current.color) this.screen.changed();
      }
    } else if (listed === null && current.color_set) {
      // Nobody has picked one yet: this computer's color is the first.
      void this.preferences.update({ color_pending: true });
    }
  }

  /** Sends the color, again if another was picked meanwhile. */
  private async send(): Promise<void> {
    while (this.preferences.current.color_pending) {
      const { color } = this.preferences.current;
      const result = await this.ask(() => this.server.setColor(color));
      this.epoch += 1;
      if (!result) return;
      if (result.status === 200) {
        // Another pick since the request left stays pending, and goes round again.
        if (this.preferences.current.color === color) {
          void this.preferences.update({ color_pending: false });
        }
      } else if (result.status === 422 || result.status === 404 || result.status === 410) {
        // Andy will never take it: a name it refuses, or no such note.
        void this.preferences.update({ color_pending: false });
        return;
      } else {
        return;
      }
    }
  }

  /** The reply, or null when nothing more should be done now. */
  private async ask(call: () => Promise<ApiResult>): Promise<ApiResult | null> {
    let result: ApiResult;
    try {
      result = await call();
    } catch {
      result = none;
    }
    if (result.status === 401) {
      // The session shows "Signed out"; asking again would count as wrong tries.
      this.signedOut = true;
      return null;
    }
    if (result.status === 429) {
      this.waitUntil = this.now() + (result.retryAfter ?? 60) * 1000;
      return null;
    }
    return result;
  }
}
