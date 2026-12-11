import { describe, expect, it } from "vitest";

const sources = import.meta.glob<string>("../src/*.ts", {
  query: "?raw",
  import: "default",
  eager: true,
});

describe("events from Rust", () => {
  // A plain `listen` has the target "any", which Tauri gives every event, also those Rust sent to
  // one window with `emit_to`. Each window listens through its own webview window instead.
  it("are never listened for through the app-wide `listen`", () => {
    expect(Object.keys(sources).length).toBeGreaterThan(5);
    for (const [file, text] of Object.entries(sources)) {
      expect(text, file).not.toMatch(/from "@tauri-apps\/api\/event"/);
    }
  });
});
