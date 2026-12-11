// The local copy of the note, in buffer.json. No DOM or Tauri imports.

const FILE = "buffer.json";

export type Note = {
  schema: 1;
  /** The server the text belongs to, or null before the first connection. */
  server_url: string | null;
  text: string;
  base_version: number;
  synced_text: string;
  /** True while the text has not reached the server. */
  dirty: boolean;
  /**
   * True from **+** until the server first stores the note, that is, answers a save with a
   * version above 0. Absent means false. Such a note may be edited and sent before it has a
   * `base_version`, and is never asked for.
   */
  created_here?: boolean;
};

export type Files = {
  read(name: string): Promise<string | null>;
  write(name: string, text: string): Promise<void>;
  setAside(name: string): Promise<void>;
};

export type Loaded = {
  note: Note;
  /** True when a file was there but could not be used. It has been renamed, not removed. */
  damaged: boolean;
};

function emptyNote(): Note {
  return {
    schema: 1,
    server_url: null,
    text: "",
    base_version: 0,
    synced_text: "",
    dirty: false,
  };
}

export function parseNote(json: string): Note | null {
  let value: unknown;
  try {
    value = JSON.parse(json);
  } catch {
    return null;
  }
  if (typeof value !== "object" || value === null) return null;
  const { schema, server_url, text, base_version, synced_text, dirty, created_here } =
    value as Record<string, unknown>;
  if (
    schema !== 1 ||
    !(server_url === null || typeof server_url === "string") ||
    typeof text !== "string" ||
    typeof base_version !== "number" ||
    typeof synced_text !== "string" ||
    typeof dirty !== "boolean"
  ) {
    return null;
  }
  return created_here === true
    ? { schema, server_url, text, base_version, synced_text, dirty, created_here }
    : { schema, server_url, text, base_version, synced_text, dirty };
}

/**
 * Reads the local copy. Throws when the file cannot be read or set aside: the caller must
 * then not write, or it would replace text it has never seen.
 */
export async function loadNote(files: Files): Promise<Loaded> {
  const json = await files.read(FILE);
  if (json === null) return { note: emptyNote(), damaged: false };
  const note = parseNote(json);
  if (note) return { note, damaged: false };
  await files.setAside(FILE);
  return { note: emptyNote(), damaged: true };
}

/**
 * Writes the note, one write at a time: while one runs, only the newest text waits, so an
 * older text can never land last. A failed write is tried again.
 */
export class NoteWriter {
  private pending: string | null = null;
  private running: Promise<boolean> | null = null;
  private retry: ReturnType<typeof setTimeout> | undefined;

  constructor(
    private readonly files: Files,
    /** Told after each attempt whether the newest text is safe. */
    private readonly report: (saved: boolean) => void,
    private readonly retryMs = 1000,
  ) {}

  save(note: Note): Promise<boolean> {
    this.pending = JSON.stringify(note);
    return this.flush();
  }

  /** Writes what is waiting. Resolves to false if that failed. */
  flush(): Promise<boolean> {
    clearTimeout(this.retry);
    if (this.running) return this.running;
    if (this.pending === null) return Promise.resolve(true);
    this.running = this.drain();
    return this.running;
  }

  private async drain(): Promise<boolean> {
    let saved = true;
    while (saved && this.pending !== null) {
      const json = this.pending;
      this.pending = null;
      try {
        await this.files.write(FILE, json);
      } catch {
        saved = false;
        // Keep it for the retry, unless something newer arrived meanwhile.
        this.pending ??= json;
        this.retry = setTimeout(() => void this.flush(), this.retryMs);
      }
      this.report(saved);
    }
    this.running = null;
    return saved;
  }
}
