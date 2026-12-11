// Two "laptops" sharing one note on a local Andy (technical design, section 9). Skipped unless
// STICKY_TEST_URL and STICKY_TEST_TOKEN are set. It saves, so it refuses any other host.
import { describe, expect, it, vi } from "vitest";

import type { Files } from "../src/buffer";
import { ColorSync, type ColorServer } from "../src/colorsync";
import { PreferenceStore } from "../src/preferences";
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
    a.session.wake();
    await vi.waitFor(() => expect(a.screen.value).toBe("B, written offline"));
  }, 20_000);
});

/** The color calls of the Rust commands, with `fetch`. */
const colorServer: ColorServer = {
  list: async (etag) => {
    const headers: Record<string, string> = { Authorization: `Bearer ${token}` };
    if (etag) headers["If-None-Match"] = etag;
    const response = await fetch(`${url}/api/sticky/notes`, { headers });
    const body = response.status === 304 ? null : await response.json();
    return {
      status: response.status,
      retryAfter: null,
      etag: response.headers.get("etag"),
      body: body as Record<string, unknown> | null,
    };
  },
  setColor: async (color) => {
    const response = await fetch(`${url}/api/sticky/notes/main`, {
      method: "PATCH",
      headers: { Authorization: `Bearer ${token}`, "Content-Type": "application/json" },
      body: JSON.stringify({ color }),
    });
    return { status: response.status, retryAfter: null, body: await response.json() };
  },
};

/** One laptop's settings.json and its color sync, at its own pace. */
async function colorLaptop(saved: object | null) {
  const disk = { text: saved ? JSON.stringify({ schema: 1, ...saved }) : null };
  const files: Files = {
    read: async () => disk.text,
    write: async (_, text) => {
      disk.text = text;
    },
    setAside: async () => {},
  };
  const preferences = new PreferenceStore(files);
  await preferences.load();
  let time = 0;
  const sync = new ColorSync(preferences, colorServer, { connected: () => true, changed: () => {} }, () => (time += 60_000));
  return { preferences, sync };
}

describe.skipIf(!url || !token)("a shared color, against a local Andy", () => {
  it("shows on the other laptop and is the first one's when nobody picked", async () => {
    expect(url).toMatch(/^http:\/\/127\.0\.0\.1:\d+$/);
    const a = await colorLaptop({ color: "yellow" });
    const b = await colorLaptop({ color: "gray" });
    await a.sync.tick();
    await b.sync.tick();
    // Whichever was first has set it, or it was set by an earlier run: both now agree.
    expect(b.preferences.current.color).toBe(a.preferences.current.color);

    const picked = a.preferences.current.color === "purple" ? "green" : "purple";
    await a.sync.pick(picked);
    await vi.waitFor(() => expect(a.preferences.current.color_pending).toBe(false));
    await b.sync.tick();
    await vi.waitFor(() => expect(b.preferences.current.color).toBe(picked));
    expect(b.preferences.current.color_pending).toBe(false);
  });
});
