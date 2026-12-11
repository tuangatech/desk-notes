import { describe, expect, it, vi } from "vitest";

import type { Files } from "../src/buffer";
import {
  COLOR_NAME,
  COLORS,
  nextSize,
  parsePreferences,
  PreferenceStore,
} from "../src/preferences";

const saved = (over: object = {}) =>
  JSON.stringify({ schema: 1, pinned: false, font_size: 18, ...over });

const defaults = {
  schema: 1,
  pinned: true,
  font_size: 14,
  color: "blue",
  color_set: false,
  color_pending: false,
};

function setup(onDisk: string | null = null) {
  const disk = { text: onDisk };
  const files = {
    read: vi.fn<Files["read"]>(async () => disk.text),
    write: vi.fn<Files["write"]>(async (_, text) => {
      disk.text = text;
    }),
    setAside: vi.fn<Files["setAside"]>(async () => {
      disk.text = null;
    }),
  };
  return { disk, files, store: new PreferenceStore(files) };
}

describe("settings.json", () => {
  it("starts with the defaults when there is no file", async () => {
    const { store } = setup();
    await store.load();
    expect(store.current).toEqual(defaults);
  });

  it("reads what was saved, and drops what it does not know", async () => {
    const { store } = setup(saved({ shortcut: "Control+Alt+N" }));
    await store.load();
    expect(store.current).toEqual({
      ...defaults,
      pinned: false,
      font_size: 18,
    });
  });

  it("gives one bad value its default and keeps the rest", () => {
    expect(parsePreferences(saved({ pinned: "yes", font_size: 400 }))).toEqual({
      schema: 1,
      pinned: true,
      font_size: 28,
      color: "blue",
      color_set: false,
      color_pending: false,
    });
  });

  it("keeps a known color and nothing else", () => {
    expect(parsePreferences(saved({ color: "charcoal" }))?.color).toBe("charcoal");
    expect(parsePreferences(saved({ color: "plaid" }))?.color).toBe("blue");
  });

  it("counts a color from before colors were shared as one that was picked", () => {
    expect(parsePreferences(saved({ color: "pink" }))).toMatchObject({
      color: "pink",
      color_set: true,
      color_pending: false,
    });
    expect(parsePreferences(saved({ color: "pink", color_set: true, color_pending: true }))).toMatchObject({
      color_set: true,
      color_pending: true,
    });
    expect(parsePreferences(saved({ color: "plaid", color_set: true, color_pending: true }))).toMatchObject({
      color: "blue",
      color_set: false,
      color_pending: false,
    });
  });

  it.each(["not json", "null", saved({ schema: 2 })])("sets aside %j", async (disk) => {
    const { files, store } = setup(disk);
    await store.load();
    expect(files.setAside).toHaveBeenCalledWith("settings.json");
    expect(store.current).toEqual(defaults);
  });

  it("writes nothing when the file cannot be read", async () => {
    const { files, store } = setup(saved());
    files.read.mockRejectedValue(new Error("locked"));
    await store.load();
    await store.update({ font_size: 20 });
    expect(files.write).not.toHaveBeenCalled();
    expect(store.current.font_size).toBe(20);
  });

  it("writes one change at a time, the newest last", async () => {
    const { disk, files, store } = setup();
    await store.load();
    let running = 0;
    files.write.mockImplementation(async (_, text) => {
      expect(++running).toBe(1);
      await Promise.resolve();
      disk.text = text;
      running--;
    });
    void store.update({ font_size: 15 });
    await store.update({ font_size: 16, pinned: false });
    expect(JSON.parse(disk.text!)).toMatchObject({ font_size: 16, pinned: false });
  });

  it("keeps working after a write that fails", async () => {
    const { disk, files, store } = setup();
    await store.load();
    files.write.mockRejectedValueOnce(new Error("disk full"));
    await store.update({ font_size: 15 });
    await store.update({ pinned: false });
    expect(JSON.parse(disk.text!)).toMatchObject({ font_size: 15, pinned: false });
  });
});

describe("text size", () => {
  it("steps from 10 to 28 and resets to 14", () => {
    expect(nextSize(14, 1)).toBe(15);
    expect(nextSize(14, -1)).toBe(13);
    expect(nextSize(28, 1)).toBe(28);
    expect(nextSize(10, -1)).toBe(10);
    expect(nextSize(22, 0)).toBe(14);
  });
});

describe("color names", () => {
  // Andy answers 422 to anything else, so a pick with another name would never be shared.
  it.each(COLORS)("%s is 1 to 20 lowercase letters, as Andy takes it", (name) => {
    expect(name).toMatch(COLOR_NAME);
  });

  it("is what Andy accepts", () => {
    for (const name of ["darkblue", "a"]) expect(name).toMatch(COLOR_NAME);
    for (const name of ["dark-blue", "Blue", "blue2", "", "x".repeat(21)]) {
      expect(name).not.toMatch(COLOR_NAME);
    }
  });
});
