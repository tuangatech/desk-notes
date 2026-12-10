// Which copy of the note is on screen, and whether it can be edited. No DOM or Tauri imports.

import { type Files, loadNote, type Note, NoteWriter } from "./buffer";

export type ApiResult = {
  status: number;
  retryAfter: number | null;
  /** Null when the reply is not JSON. */
  body: Record<string, unknown> | null;
};

export type Server = {
  /** The saved address, or null. Rejects when the keychain cannot be read. */
  connection(): Promise<string | null>;
  /** Saves the connection only when the reply is the note. Rejects on a bad address or token. */
  connect(address: string, token: string): Promise<ApiResult>;
  disconnect(): Promise<void>;
  get(): Promise<ApiResult>;
};

export type Screen = {
  text(): string;
  show(text: string): void;
  setEditable(editable: boolean): void;
  status(message: string): void;
};

type ServerNote = { content: string; version: number };

/** The note in a reply, or null when the reply is anything else. */
export function serverNote(result: ApiResult): ServerNote | null {
  const { content, version } = result.body ?? {};
  if (result.status !== 200 || typeof content !== "string" || typeof version !== "number") {
    return null;
  }
  return { content: content.replace(/\r\n?/g, "\n"), version };
}

/** What to tell the owner when a reply is not the note. */
export function problem(result: ApiResult): string {
  if (result.status === 0) return "Can't reach the server";
  if (result.status === 401) return "Token rejected";
  if (result.status === 429) {
    const minutes = Math.ceil((result.retryAfter ?? 60) / 60);
    return `Locked after wrong tries. Try again in ${minutes} min`;
  }
  if (result.status >= 500) return "The server is not available, try again";
  return "No note at that address";
}

const origin = (address: string) => address.trim().replace(/\/+$/, "").toLowerCase();

export class Session {
  private note: Note | null = null;
  /** The saved connection's address. */
  private url: string | null = null;
  private message = "";
  private writeFailed = false;
  private refreshing = false;
  /** The token was rejected: trying it again would lock the API. Cleared by a new connection. */
  private rejected = false;
  /** No requests before this time, in milliseconds, after a lockout. */
  private lockedUntil = 0;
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

  /** The editor holds this server's copy. Until then nothing typed may replace it. */
  private get editable(): boolean {
    return this.url !== null && this.note?.server_url === this.url;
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
    if (this.url === null) this.message = "Not connected";
    this.render();
    await this.refresh();
    if (damaged) {
      this.message = "Local copy was damaged and set aside";
      this.render();
    }
    return this.url === null && this.note.server_url === null;
  }

  /** Called on every change in the editor. */
  edit(): void {
    if (!this.note || !this.editable) return;
    this.note.text = this.screen.text();
    this.note.dirty = this.note.text !== this.note.synced_text;
    this.message = "";
    void this.writer.save(this.note);
    this.render();
  }

  flush(): Promise<boolean> {
    return this.writer.flush();
  }

  /** Reads the note again, unless there is unsent text, which stays as it is. */
  async refresh(): Promise<void> {
    const url = this.url;
    if (!this.note || url === null || this.refreshing || this.keepsLocalText(url)) return;
    if (this.rejected || Date.now() < this.lockedUntil) return;
    this.refreshing = true;
    try {
      const result = await this.server.get();
      // Disconnected, reconnected or typed in while the reply was on its way.
      if (this.url !== url || this.keepsLocalText(url)) return;
      const found = serverNote(result);
      if (found) await this.adopt(url, found);
      else this.refused(result);
    } catch {
      this.message = "Not connected";
    } finally {
      this.refreshing = false;
      this.render();
    }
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
      this.url = url;
      this.rejected = false;
      this.lockedUntil = 0;
      if (!this.keepsLocalText(url)) await this.adopt(url, found);
      else this.message = "";
      this.render();
      return null;
    } catch (error) {
      this.render();
      return error instanceof Error ? error.message : String(error);
    }
  }

  async disconnect(): Promise<void> {
    await this.server.disconnect();
    this.url = null;
    this.message = "Not connected";
    this.render();
  }

  /** A reply to a refresh that was not the note. */
  private refused(result: ApiResult): void {
    if (result.status === 401) {
      this.rejected = true;
      this.message = "Signed out, check token";
    } else if (result.status === 429) {
      this.lockedUntil = Date.now() + (result.retryAfter ?? 60) * 1000;
      this.message = "Locked, trying again later";
    } else {
      this.message = problem(result);
    }
  }

  private keepsLocalText(url: string): boolean {
    return this.note?.server_url === url && this.note.dirty;
  }

  /** Makes the server's note the local copy. */
  private async adopt(url: string, found: ServerNote): Promise<void> {
    if (this.note?.server_url !== url) {
      // Another server's text, or text typed before there was one: kept under another name.
      if (!(await this.writer.flush())) throw new Error("Not saved on this computer");
      await this.files.setAside("buffer.json");
    }
    this.note = {
      schema: 1,
      server_url: url,
      text: found.content,
      base_version: found.version,
      synced_text: found.content,
      dirty: false,
    };
    if (this.screen.text() !== found.content) this.screen.show(found.content);
    this.message = "";
    await this.writer.save(this.note);
  }

  private render(): void {
    this.screen.setEditable(this.editable);
    let status = this.message;
    if (this.writeFailed) status = "Not saved on this computer, retrying…";
    // Until the sync engine exists, say that typing stays on this computer.
    else if (!status && this.editable && this.note?.dirty) status = "Changes are not sent yet";
    this.screen.status(status);
  }
}
