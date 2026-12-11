import { describe, expect, it, vi } from "vitest";

import type { Files } from "../src/buffer";
import { ColorSync, type ColorServer } from "../src/colorsync";
import { PreferenceStore } from "../src/preferences";
import type { ApiResult } from "../src/reply";

const reply = (status: number, body: ApiResult["body"] = null, over: Partial<ApiResult> = {}) =>
  ({ status, retryAfter: null, body, ...over }) as ApiResult;

/** Andy's list with the main note's color: a name, null, or no field at all (an older Andy). */
const list = (color: string | null | undefined, etag = '"e1"') =>
  reply(
    200,
    { notes: [{ uid: "main", title: "", version: 1, ...(color === undefined ? {} : { color }) }] },
    { etag },
  );

async function setup(saved: object | null = null) {
  const disk = { text: saved === null ? null : JSON.stringify({ schema: 1, ...saved }) };
  const files: Files = {
    read: async () => disk.text,
    write: async (_, text) => {
      disk.text = text;
    },
    setAside: async () => {},
  };
  const preferences = new PreferenceStore(files);
  await preferences.load();
  const server = {
    list: vi.fn<ColorServer["list"]>(async () => list(null)),
    setColor: vi.fn<ColorServer["setColor"]>(async (color) => reply(200, { color })),
  };
  let connected = true;
  let time = 1_000_000;
  const changed = vi.fn();
  const sync = new ColorSync(
    preferences,
    server,
    { connected: () => connected, changed },
    () => time,
  );
  return {
    preferences,
    server,
    sync,
    changed,
    disk,
    disconnect: () => (connected = false),
    later: (ms: number) => (time += ms),
  };
}

const onDisk = (disk: { text: string | null }) => JSON.parse(disk.text ?? "{}");

describe("taking the listed color", () => {
  it("shows the color Andy has, and sends nothing", async () => {
    const t = await setup({ color: "yellow" });
    t.server.list.mockResolvedValue(list("pink"));
    await t.sync.tick();
    expect(t.preferences.current).toMatchObject({ color: "pink", color_set: true });
    expect(t.changed).toHaveBeenCalledOnce();
    expect(t.server.setColor).not.toHaveBeenCalled();
    expect(onDisk(t.disk).color).toBe("pink");
  });

  it("does not repaint when the color is already the one shown", async () => {
    const t = await setup({ color: "pink" });
    t.server.list.mockResolvedValue(list("pink"));
    await t.sync.tick();
    expect(t.changed).not.toHaveBeenCalled();
  });

  it("shows a color it does not know as blue, and never sends it back", async () => {
    const t = await setup({ color: "yellow" });
    t.server.list.mockResolvedValue(list("darkblue"));
    await t.sync.tick();
    expect(t.preferences.current.color).toBe("blue");
    expect(t.server.setColor).not.toHaveBeenCalled();
    expect(t.preferences.current.color_pending).toBe(false);
  });

  it("is blue and keeps quiet on a new computer when nobody has picked one", async () => {
    const t = await setup();
    await t.sync.tick();
    expect(t.preferences.current.color).toBe("blue");
    expect(t.server.setColor).not.toHaveBeenCalled();
  });
});

describe("a color that only this computer has", () => {
  it("is sent when Andy has none", async () => {
    const t = await setup({ color: "yellow" });
    await t.sync.tick();
    expect(t.server.setColor).toHaveBeenCalledExactlyOnceWith("yellow");
    expect(t.preferences.current).toMatchObject({ color: "yellow", color_pending: false });
  });

  it("stays pending when Andy cannot be reached, and goes on the next round", async () => {
    const t = await setup({ color: "yellow" });
    t.server.setColor.mockResolvedValueOnce(reply(0));
    await t.sync.tick();
    expect(t.preferences.current.color_pending).toBe(true);
    expect(onDisk(t.disk).color_pending).toBe(true);
    // The list has not changed, so Andy answers 304; the color is still sent.
    t.server.list.mockResolvedValue(reply(304));
    t.later(30_000);
    await t.sync.tick();
    expect(t.server.setColor).toHaveBeenCalledTimes(2);
    expect(t.preferences.current.color_pending).toBe(false);
  });

  it("does not wait for the list's color while it is pending", async () => {
    const t = await setup({ color: "yellow", color_set: true, color_pending: true });
    t.server.list.mockResolvedValue(list("pink"));
    await t.sync.tick();
    expect(t.server.setColor).toHaveBeenCalledWith("yellow");
    expect(t.preferences.current.color).toBe("yellow");
  });
});

describe("picking a color", () => {
  it("is shown at once, kept as pending, then sent", async () => {
    const t = await setup({ color: "yellow" });
    t.server.list.mockResolvedValue(list("yellow"));
    t.server.setColor.mockImplementationOnce(async (color) => {
      expect(onDisk(t.disk)).toMatchObject({ color: "green", color_pending: true });
      return reply(200, { color });
    });
    await t.sync.pick("green");
    await vi.waitFor(() => expect(t.preferences.current.color_pending).toBe(false));
    expect(t.server.setColor).toHaveBeenCalledExactlyOnceWith("green");
    expect(onDisk(t.disk)).toMatchObject({ color: "green", color_set: true, color_pending: false });
  });

  it("sends the newest when another is picked while one is on its way", async () => {
    const t = await setup({ color: "yellow" });
    t.server.list.mockResolvedValue(list("yellow"));
    let release: (value: ApiResult) => void = () => {};
    t.server.setColor.mockImplementationOnce(() => new Promise<ApiResult>((r) => (release = r)));
    await t.sync.pick("green");
    await vi.waitFor(() => expect(t.server.setColor).toHaveBeenCalledWith("green"));
    await t.sync.pick("purple");
    release(reply(200, { color: "green" }));
    await vi.waitFor(() => expect(t.server.setColor).toHaveBeenCalledWith("purple"));
    await vi.waitFor(() => expect(t.preferences.current.color_pending).toBe(false));
    expect(t.preferences.current.color).toBe("purple");
  });

  it("is not undone by a list that was asked for before it", async () => {
    const t = await setup({ color: "yellow", color_set: true });
    let release: (value: ApiResult) => void = () => {};
    t.server.list.mockImplementationOnce(() => new Promise<ApiResult>((r) => (release = r)));
    const round = t.sync.tick();
    await t.sync.pick("green");
    release(list("yellow"));
    await round;
    await vi.waitFor(() => expect(t.preferences.current.color_pending).toBe(false));
    expect(t.preferences.current.color).toBe("green");
    expect(t.server.setColor).toHaveBeenCalledExactlyOnceWith("green");
  });

  it.each([422, 404, 410])("is dropped when Andy answers %i", async (status) => {
    const t = await setup({ color: "yellow" });
    t.server.setColor.mockResolvedValue(reply(status, { error: "no" }));
    await t.sync.tick();
    expect(t.preferences.current).toMatchObject({ color: "yellow", color_pending: false });
    t.later(30_000);
    t.server.list.mockResolvedValue(list("yellow"));
    await t.sync.tick();
    expect(t.server.setColor).toHaveBeenCalledOnce();
  });

  it("is kept for later when the server fails", async () => {
    const t = await setup({ color: "yellow" });
    t.server.setColor.mockResolvedValue(reply(503));
    await t.sync.tick();
    expect(t.preferences.current.color_pending).toBe(true);
  });
});

describe("what it asks, and when", () => {
  it("sends the list's ETag back as it came, and keeps the color on a 304", async () => {
    const t = await setup({ color: "pink" });
    t.server.list.mockResolvedValueOnce(list("pink", 'W/"abc"'));
    await t.sync.tick();
    t.server.list.mockResolvedValueOnce(reply(304));
    t.later(30_000);
    await t.sync.tick();
    expect(t.server.list.mock.calls).toEqual([[null], ['W/"abc"']]);
    expect(t.preferences.current.color).toBe("pink");
  });

  it("sends nothing to an Andy whose list has no color", async () => {
    const t = await setup({ color: "yellow" });
    t.server.list.mockResolvedValue(list(undefined));
    await t.sync.tick();
    await t.sync.pick("green");
    expect(t.server.setColor).not.toHaveBeenCalled();
    expect(t.preferences.current).toMatchObject({ color: "green", color_pending: true });
  });

  it("ignores a 200 that is not Andy's list", async () => {
    const t = await setup({ color: "yellow" });
    t.server.list.mockResolvedValue(reply(200, null));
    await t.sync.tick();
    expect(t.server.setColor).not.toHaveBeenCalled();
    expect(t.changed).not.toHaveBeenCalled();
  });

  it("asks nothing without a connection", async () => {
    const t = await setup({ color: "yellow" });
    t.disconnect();
    await t.sync.tick();
    expect(t.server.list).not.toHaveBeenCalled();
  });

  it("does not ask again within 5 s unless a color was picked", async () => {
    const t = await setup({ color: "pink" });
    t.server.list.mockResolvedValue(list("pink"));
    await t.sync.tick();
    await t.sync.tick();
    expect(t.server.list).toHaveBeenCalledOnce();
    t.later(5_000);
    await t.sync.tick();
    expect(t.server.list).toHaveBeenCalledTimes(2);
  });

  it("stops after a 401 until a new connection is saved", async () => {
    const t = await setup({ color: "yellow" });
    t.server.list.mockResolvedValue(reply(401, { error: "unauthorized" }));
    await t.sync.tick();
    t.later(60_000);
    await t.sync.tick();
    expect(t.server.list).toHaveBeenCalledOnce();
    t.server.list.mockResolvedValue(list(null));
    t.sync.resume();
    await vi.waitFor(() => expect(t.server.setColor).toHaveBeenCalledWith("yellow"));
  });

  it("waits out a 429", async () => {
    const t = await setup({ color: "yellow" });
    t.server.list.mockResolvedValueOnce(reply(429, null, { retryAfter: 90 }));
    await t.sync.tick();
    t.later(60_000);
    await t.sync.tick();
    expect(t.server.list).toHaveBeenCalledOnce();
    t.later(31_000);
    await t.sync.tick();
    expect(t.server.list).toHaveBeenCalledTimes(2);
  });

  it("survives a call that rejects", async () => {
    const t = await setup({ color: "yellow" });
    t.server.list.mockRejectedValueOnce(new Error("no connection"));
    await expect(t.sync.tick()).resolves.toBeUndefined();
    t.later(30_000);
    await t.sync.tick();
    expect(t.server.setColor).toHaveBeenCalledWith("yellow");
  });
});
