// Two "laptops" sharing one note on a local Andy (technical design, section 9). Skipped unless
// STICKY_TEST_URL and STICKY_TEST_TOKEN are set. It saves, so it refuses any other host.
import { describe, expect, it, vi } from "vitest";

import type { Files } from "../src/buffer";
import type { ApiResult } from "../src/reply";
import { type Server, Session } from "../src/session";

const url = import.meta.env.STICKY_TEST_URL as string | undefined;
const token = import.meta.env.STICKY_TEST_TOKEN as string | undefined;

/** Stands in for the Rust commands, with `fetch`. */
function laptop() {
  const link = { down: false };
  let connected: string | null = null;
  const call = async (init: RequestInit): Promise<ApiResult> => {
    if (link.down) return { status: 0, retryAfter: null, body: null };
    const headers = { ...init.headers, Authorization: `Bearer ${token}` };
    const response = await fetch(`${url}/api/sticky`, { ...init, headers });
    const body = response.status === 304 ? null : await response.json();
    return { status: response.status, retryAfter: null, body: body as ApiResult["body"] };
  };
  const server: Server = {
    connection: async () => connected,
    connect: async (address) => {
      const result = await call({});
      if (result.status === 200) connected = address;
      return result;
    },
    disconnect: async () => {
      connected = null;
    },
    get: (version) => call({ headers: { "If-None-Match": `"${version}"` } }),
    put: (content, baseVersion) =>
      call({
        method: "PUT",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ content, base_version: baseVersion, device: "test" }),
      }),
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
  const screen = { value: "", editable: false, message: "" };
  const session = new Session(files, server, {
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
  });
  const type = (text: string) => {
    screen.value = text;
    session.edit();
  };
  return { session, screen, link, type };
}

describe.skipIf(!url || !token)("against a local Andy", () => {
  it("carries text between two laptops and keeps what a clash replaces", async () => {
    expect(url).toMatch(/^http:\/\/127\.0\.0\.1:\d+$/);
    const a = laptop();
    const b = laptop();
    for (const one of [a, b]) {
      await one.session.start();
      await expect(one.session.connect(url!, token!)).resolves.toBeNull();
      expect(one.screen.editable).toBe(true);
    }

    a.type("from A\n- Tiếng Việt 📝");
    await vi.waitFor(() => expect(a.screen.message).toBe("Saved · just now"), 5_000);
    b.session.wake();
    await vi.waitFor(() => expect(b.screen.value).toBe("from A\n- Tiếng Việt 📝"));
    expect(b.screen.message).toBe("Updated from another device");

    b.link.down = true;
    b.type("B, written offline");
    b.session.push();
    await vi.waitFor(() => expect(b.screen.message).toBe("Not saved, retrying…"));
    a.type("A, written meanwhile");
    await vi.waitFor(() => expect(a.screen.message).toBe("Saved · just now"), 5_000);

    b.link.down = false;
    b.session.wake();
    await vi.waitFor(() => expect(b.screen.message).toMatch(/kept as backup #\d+$/));
    a.session.wake();
    await vi.waitFor(() => expect(a.screen.value).toBe("B, written offline"));

    await a.session.disconnect();
    await b.session.disconnect();
  }, 20_000);
});
