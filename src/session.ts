// The connection and the local copy of one note: whether it can be edited, and the sync
// engine that goes with it. A window has one. No DOM or Tauri imports.

import { type Files, loadNote, type Note, NoteWriter } from "./buffer";
import { isFixed } from "./kind";
import type { ApiResult, ListRound, ServerNote } from "./reply";
import { Sync, type SyncServer } from "./sync";

export type Server = SyncServer & {
  /** The saved address, or null. Rejects when the keychain cannot be read. */
  connection(): Promise<string | null>;
  /** Deletes this window's note on the server (a soft delete). */
  delete(): Promise<ApiResult>;
};

export type NoteOptions = {
  /** Andy's id for the note; the window's own, never typed by the user. */
  uid: string;
  /** Made here a moment ago, so Andy does not have it yet. */
  isNew: boolean;
};

export type Screen = {
  text(): string;
  /** Puts text in the editor, keeping the cursor where it was in the text. */
  show(text: string): void;
  composing(): boolean;
  setEditable(editable: boolean): void;
  status(message: string): void;
  /** Andy no longer has the note and nothing here is unsent: the window goes. */
  gone(): void;
};

/** How long Quit waits for the last push. */
const QUIT_PUSH_MS = 2_000;

export class Session {
  private note: Note | null = null;
  /** The saved connection's address. */
  private url: string | null = null;
  private sync: Sync | null = null;
  /** Said when there is no engine to ask: not connected, or the copy could not be used. */
  private message = "";
  private writeFailed = false;
  private readonly writer: NoteWriter;

  constructor(
    private readonly files: Files,
    private readonly server: Server,
    private readonly screen: Screen,
    private readonly options: NoteOptions = { uid: "main", isNew: false },
  ) {
    this.writer = new NoteWriter(files, (saved) => {
      this.writeFailed = !saved;
      this.render();
    });
  }

  get connected(): boolean {
    return this.url !== null;
  }

  /** The editor holds this server's note, or a note made here. Until then nothing typed may
   * replace it. */
  private get editable(): boolean {
    const note = this.note;
    return (
      this.url !== null &&
      note?.server_url === this.url &&
      (note.base_version > 0 || note.created_here === true)
    );
  }

  /** True when this is a note made here that has no text: closing it throws it away. */
  get isBlankNew(): boolean {
    return this.note?.created_here === true && this.note.text.trim() === "";
  }

  /** True when the note is known to hold no text, so that deleting it loses nothing. Until
   * its text has arrived, an empty box says nothing. */
  get isEmpty(): boolean {
    const blank = (text: string) => text.trim() === "";
    return this.editable && blank(this.note?.text ?? "") && blank(this.screen.text());
  }

  /** True when the text has reached Andy, or there is nothing to send. */
  get settled(): boolean {
    return !(this.note?.dirty ?? false);
  }

  async start(): Promise<void> {
    let damaged: boolean;
    try {
      const loaded = await loadNote(this.files);
      this.note = loaded.note;
      damaged = loaded.damaged;
    } catch {
      this.message = "Can't read the local copy";
      this.render();
      return;
    }
    this.screen.show(this.note.text);
    try {
      this.url = await this.server.connection();
    } catch {
      this.url = null;
    }
    if (this.url === null) {
      this.message = damaged ? "Local copy was damaged and set aside" : "Not connected";
      this.render();
      return;
    }
    try {
      // The app can stop between saving a connection and writing its copy.
      if (this.note.server_url !== this.url) await this.replaceNote(this.url, null);
      if (this.options.isNew && this.note.base_version === 0 && !this.note.dirty) {
        this.note.created_here = true;
        await this.writer.save(this.note);
      }
      // Shown until something is typed.
      if (damaged) this.message = "Local copy was damaged and set aside";
      this.render();
      // Not awaited: the app is ready while the first request is on its way.
      void this.startSync();
    } catch (error) {
      this.message = error instanceof Error ? error.message : String(error);
      this.render();
    }
  }

  /** Andy's list was asked for. */
  listed(round: ListRound): void {
    this.sync?.listed(round, this.options.uid);
  }

  /**
   * The connection was saved again: the token may be new, so the engine starts over. The
   * notes stay as they are.
   */
  async reconnected(): Promise<void> {
    this.stopSync();
    try {
      this.url = await this.server.connection();
    } catch {
      this.url = null;
    }
    this.message = this.url === null ? "Not connected" : "";
    // A window that started with no connection holds no server's note: it takes this one's, as
    // at a start. (A note of another server is not touched here: the windows are made again.)
    if (this.url !== null && this.note !== null && this.note.server_url === null) {
      try {
        await this.replaceNote(this.url, null);
      } catch (error) {
        this.message = error instanceof Error ? error.message : String(error);
        this.render();
        return;
      }
    }
    this.render();
    if (this.url !== null && this.note?.server_url === this.url) void this.startSync();
  }

  /**
   * Resolves to null when the note is gone from Andy (or never was there), and to what to
   * tell the owner otherwise. Unsent text is sent first.
   */
  async remove(): Promise<string | null> {
    const note = this.note;
    if (!note) return "Can't read the local copy";
    if (note.created_here || note.base_version === 0) return null;
    await this.sync?.push();
    if (note.dirty) return "Can't delete: the text is not saved yet";
    let result: ApiResult;
    try {
      result = await this.server.delete();
    } catch {
      return "Can't delete while offline";
    }
    if (result.status === 200) return null;
    if (result.status === 401) return "Signed out, check token";
    return result.status === 0 || result.status >= 500
      ? "Can't delete while offline"
      : "Can't delete this note";
  }

  /** Called on every change in the editor. */
  edit(): void {
    if (!this.note || !this.sync || !this.editable) return;
    this.message = "";
    this.note.text = this.screen.text();
    this.sync.edit();
  }

  /** Asks Andy for the latest text, before the app changes it by itself (`Sync.latest`). */
  latest(): Promise<boolean> {
    if (!this.sync || !this.editable) return Promise.resolve(false);
    return this.sync.latest();
  }

  /** Send now: the window is being left or hidden. */
  push(): void {
    void this.sync?.push();
  }

  /** The window has focus again, or the network is back. */
  wake(): void {
    this.sync?.wake();
    // "Saved · just now" becomes "Saved" when the line is next drawn.
    this.render();
  }

  /** True while the status line offers a backup. */
  get noticeShown(): boolean {
    return this.sync?.noticeShown ?? false;
  }

  /** The backup the dismissed notice was about, if there was one to dismiss. */
  dismissNotice(): number | null {
    return this.sync?.dismissNotice() ?? null;
  }

  /** Writes the note, tries to send it, and writes how that went. */
  async quit(): Promise<void> {
    await this.writer.flush();
    if (this.sync) {
      this.sync.wake();
      const giveUp = new Promise<void>((resolve) => setTimeout(resolve, QUIT_PUSH_MS));
      await Promise.race([this.sync.push(), giveUp]);
    }
    await this.writer.flush();
  }

  /**
   * Makes a clean copy for this server: its note, or an empty one still waiting for it.
   * Another server's text, or text typed before there was one, is kept under another name.
   */
  private async replaceNote(url: string, found: ServerNote | null): Promise<void> {
    if (this.note?.server_url !== url) {
      if (!(await this.writer.flush())) throw new Error("Not saved on this computer");
      await this.files.setAside("buffer.json");
    }
    const text = found?.content ?? "";
    this.note = {
      schema: 1,
      server_url: url,
      text,
      base_version: found?.version ?? 0,
      synced_text: text,
      dirty: false,
    };
    if (this.screen.text() !== text) this.screen.show(text);
    await this.writer.save(this.note);
  }

  private startSync(): Promise<void> {
    if (!this.note) return Promise.resolve();
    this.sync = new Sync(this.note, {
      server: this.server,
      editor: this.screen,
      save: (note) => void this.writer.save(note),
      changed: () => this.render(),
      // Rust asks for the list and says when this note's version has moved.
      pollEvery: null,
      isMain: this.options.uid === "main",
      gone: () => this.screen.gone(),
      fixed: isFixed(this.options.uid),
      setAside: async () => {
        if (!(await this.writer.flush())) throw new Error("Not saved on this computer");
        await this.files.setAside("buffer.json");
      },
    });
    return this.sync.start();
  }

  private stopSync(): void {
    this.sync?.stop();
    this.sync = null;
  }

  private render(): void {
    this.screen.setEditable(this.editable);
    let status = this.message || this.sync?.status() || "";
    if (this.writeFailed) status = "Not saved on this computer, retrying…";
    this.screen.status(status);
  }
}
