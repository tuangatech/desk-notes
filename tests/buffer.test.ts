import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { type Files, loadNote, type Note, NoteWriter } from "../src/buffer";

const note = (text: string): Note => ({
  schema: 1,
  server_url: null,
  text,
  base_version: 0,
  synced_text: "",
  dirty: true,
});

/** Files in memory. Writes finish only when the test says so. */
function fakeFiles(contents: string | null = null) {
  const written: string[] = [];
  const setAside: string[] = [];
  const waiting: { text: string; finish: (ok: boolean) => void }[] = [];
  const files: Files = {
    read: async () => contents,
    write: (_name, text) =>
      new Promise<void>((resolve, reject) => {
        waiting.push({
          text,
          finish: (ok) => {
            if (ok) {
              written.push((JSON.parse(text) as Note).text);
              resolve();
            } else {
              reject(new Error("disk full"));
            }
          },
        });
      }),
    setAside: async (name) => {
      setAside.push(name);
    },
  };
  /** Finishes the oldest write and lets the writer react to it. */
  const finish = async (ok = true) => {
    const next = waiting.shift();
    if (!next) throw new Error("no write is running");
    next.finish(ok);
    await vi.advanceTimersByTimeAsync(0);
  };
  return { files, written, setAside, waiting, finish };
}

describe("NoteWriter", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  it("runs one write at a time and ends with the newest text", async () => {
    const fake = fakeFiles();
    const writer = new NoteWriter(fake.files, () => {});
    void writer.save(note("a"));
    void writer.save(note("ab"));
    const done = writer.save(note("abc"));
    expect(fake.waiting).toHaveLength(1);

    await fake.finish();
    await fake.finish();

    expect(fake.written).toEqual(["a", "abc"]);
    expect(fake.waiting).toHaveLength(0);
    await expect(done).resolves.toBe(true);
  });

  it("keeps the note as it was when save was called", async () => {
    const fake = fakeFiles();
    const writer = new NoteWriter(fake.files, () => {});
    const changing = note("before");
    void writer.save(changing);
    changing.text = "after";
    await fake.finish();
    expect(fake.written).toEqual(["before"]);
  });

  it("tries a failed write again and says so", async () => {
    const fake = fakeFiles();
    const reports: boolean[] = [];
    const writer = new NoteWriter(fake.files, (saved) => reports.push(saved));
    const done = writer.save(note("keep"));
    await fake.finish(false);
    await expect(done).resolves.toBe(false);

    await vi.advanceTimersByTimeAsync(1000);
    await fake.finish();

    expect(fake.written).toEqual(["keep"]);
    expect(reports).toEqual([false, true]);
  });

  it("retries with the newest text, not the one that failed", async () => {
    const fake = fakeFiles();
    const writer = new NoteWriter(fake.files, () => {});
    void writer.save(note("old"));
    void writer.save(note("new"));
    await fake.finish(false);

    await vi.advanceTimersByTimeAsync(1000);
    await fake.finish();

    expect(fake.written).toEqual(["new"]);
    expect(fake.waiting).toHaveLength(0);
  });

  it("flush waits for a running write", async () => {
    const fake = fakeFiles();
    const writer = new NoteWriter(fake.files, () => {});
    void writer.save(note("last words"));
    let flushed = false;
    void writer.flush().then(() => {
      flushed = true;
    });
    await vi.advanceTimersByTimeAsync(0);
    expect(flushed).toBe(false);

    await fake.finish();
    expect(flushed).toBe(true);
  });

  it("flush with nothing waiting resolves at once", async () => {
    const writer = new NoteWriter(fakeFiles().files, () => {});
    await expect(writer.flush()).resolves.toBe(true);
  });
});

describe("loadNote", () => {
  it("starts empty when there is no file", async () => {
    const fake = fakeFiles(null);
    const { note: loaded, damaged } = await loadNote(fake.files);
    expect(loaded).toMatchObject({ text: "", server_url: null, base_version: 0, dirty: false });
    expect(damaged).toBe(false);
    expect(fake.setAside).toEqual([]);
  });

  it("returns the saved note", async () => {
    const saved = note("Tiếng Việt\n- 📝");
    const fake = fakeFiles(JSON.stringify(saved));
    await expect(loadNote(fake.files)).resolves.toEqual({ note: saved, damaged: false });
  });

  it.each([
    ["empty", ""],
    ["cut off", '{"schema":1,"text":"ha'],
    ["not an object", "null"],
    ["from another layout", JSON.stringify({ ...note("x"), schema: 2 })],
    ["missing the text", JSON.stringify({ ...note("x"), text: undefined })],
  ])("sets aside a file that is %s", async (_case, json) => {
    const fake = fakeFiles(json);
    const { note: loaded, damaged } = await loadNote(fake.files);
    expect(loaded.text).toBe("");
    expect(damaged).toBe(true);
    expect(fake.setAside).toEqual(["buffer.json"]);
  });

  it("fails, and changes nothing, when the file cannot be read", async () => {
    const fake = fakeFiles();
    fake.files.read = () => Promise.reject(new Error("locked"));
    await expect(loadNote(fake.files)).rejects.toThrow("locked");
    expect(fake.setAside).toEqual([]);
    expect(fake.waiting).toHaveLength(0);
  });

  it("fails when a damaged file cannot be set aside", async () => {
    const fake = fakeFiles("garbage");
    fake.files.setAside = () => Promise.reject(new Error("denied"));
    await expect(loadNote(fake.files)).rejects.toThrow("denied");
  });
});
