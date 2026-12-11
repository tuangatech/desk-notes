// Two "laptops" sharing notes on a local Andy (technical design, section 9). Skipped unless
// STICKY_TEST_URL and STICKY_TEST_TOKEN are set. It saves, so it refuses any other host.
import { describe, expect, it, vi } from "vitest";

import type { Files } from "../src/buffer";
import type { ApiResult, ListRound } from "../src/reply";
import { type Server, Session } from "../src/session";

const url = import.meta.env.STICKY_TEST_URL as string | undefined;
const token = import.meta.env.STICKY_TEST_TOKEN as string | undefined;

/** Stands in for the Rust commands, with `fetch`: the same calls, for one note. */
function laptop(uid: string, isNew = false) {
  const link = { down: false };
  const call = async (path: string, init: RequestInit = {}): Promise<ApiResult> => {
    if (link.down) return { status: 0, retryAfter: null, body: null };
    const headers = { ...init.headers, Authorization: `Bearer ${token}` };
    const response = await fetch(`${url}/api/sticky/notes${path}`, { ...init, headers });
    const body = response.status === 304 ? null : await response.json();
    return { status: response.status, retryAfter: null, body: body as ApiResult["body"] };
  };
  const server: Server = {
    connection: async () => url ?? null,
    get: (version) =>
      call(`/${uid}`, version === null ? {} : { headers: { "If-None-Match": `"${version}"` } }),
    put: (content, baseVersion) =>
      call(`/${uid}`, {
        method: "PUT",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ content, base_version: baseVersion, device: "test" }),
      }),
    delete: () => call(`/${uid}`, { method: "DELETE" }),
  };
  /** What Rust tells the windows after asking for the list. */
  const round = async (): Promise<ListRound> => {
    const result = await call("");
    const notes = (result.body?.notes ?? []) as ListRound["notes"];
    return { status: result.status, notes };
  };
  const disk = new Map<string, string>();
  const files: Files = {
    read: async (name) => disk.get(name) ?? null,
    write: async (name, text) => {
      disk.set(name, text);
    },
    setAside: async (name) => {
      disk.delete(name);
    },
  };
  const screen = { value: "", editable: false, message: "", gone: 0 };
  const session = new Session(
    files,
    server,
    {
      text: () => screen.value,
      show: (text) => {
        screen.value = text;
      },
      composing: () => false,
      setEditable: (editable) => {
        screen.editable = editable;
      },
      status: (message) => {
        screen.message = message;
      },
      gone: () => {
        screen.gone += 1;
      },
    },
    { uid, isNew },
  );
  const type = (text: string) => {
    screen.value = text;
    session.edit();
  };
  /** Asks for the list, as Rust does every 30 s, and tells the note. */
  const refresh = async () => session.listed(await round());
  return { session, screen, link, type, refresh, round };
}

describe.skipIf(!url || !token)("against a local Andy", () => {
  it("carries text between two laptops and keeps what a clash replaces", async () => {
    expect(url).toMatch(/^http:\/\/127\.0\.0\.1:\d+$/);
    const a = laptop("main");
    const b = laptop("main");
    for (const one of [a, b]) {
      await one.session.start();
      expect(one.screen.editable).toBe(true);
    }

    a.type("from A\n- Tiếng Việt 📝");
    await vi.waitFor(() => expect(a.screen.message).toBe("Saved · just now"), 5_000);
    await b.refresh();
    await vi.waitFor(() => expect(b.screen.value).toBe("from A\n- Tiếng Việt 📝"));
    expect(b.screen.message).toBe("Updated");

    b.link.down = true;
    b.type("B, written offline");
    b.session.push();
    await vi.waitFor(() => expect(b.screen.message).toBe("Not saved, retrying…"));
    a.type("A, written meanwhile");
    await vi.waitFor(() => expect(a.screen.message).toBe("Saved · just now"), 5_000);

    b.link.down = false;
    b.session.wake();
    await vi.waitFor(() => expect(b.screen.message).toMatch(/kept as backup #\d+$/));
    await a.refresh();
    await vi.waitFor(() => expect(a.screen.value).toBe("B, written offline"));
  }, 20_000);

  it("makes a second note on one laptop, shows it to the other, and deletes it", async () => {
    const uid = `desknotes-${Date.now().toString(36)}`;
    const a = laptop(uid, true);
    await a.session.start();
    expect(a.screen.editable).toBe(true);
    a.type("a second note");
    await vi.waitFor(() => expect(a.screen.message).toBe("Saved · just now"), 5_000);

    // The other laptop sees it in the list, opens it, and reads it.
    const list = await a.round();
    expect(list.notes.map((note) => note.uid)).toContain(uid);
    const b = laptop(uid);
    await b.session.start();
    await vi.waitFor(() => expect(b.screen.value).toBe("a second note"));

    // Deleted on A: B finds it gone, with nothing unsent, and its window would close.
    await expect(a.session.remove()).resolves.toBeNull();
    await b.refresh();
    await vi.waitFor(() => expect(b.screen.gone).toBe(1));
  }, 20_000);
});
