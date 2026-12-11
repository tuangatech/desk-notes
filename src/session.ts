// The connection and the local copy: which note is on screen, whether it can be edited, and
// the sync engine that goes with it. No DOM or Tauri imports.

import { type Files, loadNote, type Note, NoteWriter } from "./buffer";
import { type ApiResult, problem, type ServerNote, serverNote } from "./reply";
import { Sync, type SyncServer } from "./sync";

export type Server = SyncServer & {
  /** The saved address, or null. Rejects when the keychain cannot be read. */
  connection(): Promise<string | null>;
  /** Saves the connection only when the reply is the note. Rejects on a bad address or token. */
  connect(address: string, token: string): Promise<ApiResult>;
};

export type Screen = {
  text(): string;
  /** Puts text in the editor, keeping the cursor where it was in the text. */
  show(text: string): void;
  composing(): boolean;
  setEditable(editable: boolean): void;
  status(message: string): void;
};

const origin = (address: string) => address.trim().replace(/\/+$/, "").toLowerCase();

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
  ) {
    this.writer = new NoteWriter(files, (saved) => {
      this.writeFailed = !saved;
      this.render();
    });
  }

  /** The address to offer on the Settings page. */
  get address(): string | null {
    return this.url ?? this.note?.server_url ?? null;
  }

  get connected(): boolean {
    return this.url !== null;
  }

  /** "none" without a saved connection, otherwise how it is doing. */
  get health(): "none" | Sync["health"] {
    if (this.url === null) return "none";
    return this.sync?.health ?? "ok";
  }

  /** The editor holds this server's note. Until then nothing typed may replace it. */
  private get editable(): boolean {
    return (
      this.url !== null && this.note?.server_url === this.url && this.note.base_version > 0
    );
  }

  /** Resolves to true when no connection was ever set up. */
  async start(): Promise<boolean> {
    let damaged: boolean;
    try {
      const loaded = await loadNote(this.files);
      this.note = loaded.note;
      damaged = loaded.damaged;
    } catch {
      this.message = "Can't read the local copy";
      this.render();
      return false;
    }
    this.screen.show(this.note.text);
    try {
      this.url = await this.server.connection();
    } catch {
      this.url = null;
    }
    const firstRun = this.url === null && this.note.server_url === null;
    if (this.url === null) {
      this.message = damaged ? "Local copy was damaged and set aside" : "Not connected";
      this.render();
      return firstRun;
    }
    try {
      // The app can stop between saving a connection and writing its copy.
      if (this.note.server_url !== this.url) await this.replaceNote(this.url, null);
      // Shown until something is typed.
      if (damaged) this.message = "Local copy was damaged and set aside";
      this.render();
      // Not awaited: the app is ready while the first request is on its way.
      void this.startSync();
    } catch (error) {
      this.message = error instanceof Error ? error.message : String(error);
      this.render();
    }
    return false;
  }

  /** Called on every change in the editor. */
  edit(): void {
    if (!this.note || !this.sync || !this.editable) return;
    this.message = "";
    this.note.text = this.screen.text();
    this.sync.edit();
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

  /** True when connecting to this address would set aside text that was never sent. */
  wouldSetAside(address: string): boolean {
    const note = this.note;
    if (!note || !note.dirty || note.text === "") return false;
    return note.server_url === null || origin(address) !== note.server_url;
  }

  /** Resolves to null on success, or to what to tell the owner. Nothing changes on failure. */
  async connect(address: string, token: string): Promise<string | null> {
    if (!this.note) return "Can't read the local copy";
    try {
      const result = await this.server.connect(address, token);
      const found = serverNote(result);
      if (!found) return problem(result);
      const url = await this.server.connection();
      if (url === null) return "The connection was not saved";
      this.stopSync();
      this.url = url;
      this.message = "";
      // Unsent text for this server stays, and the engine sends it.
      if (!(this.note.server_url === url && this.note.dirty)) await this.replaceNote(url, found);
      this.render();
      void this.startSync();
      return null;
    } catch (error) {
      this.render();
      return error instanceof Error ? error.message : String(error);
    }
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
