import { describe, expect, it } from "vitest";

const raw = import.meta.glob<string>(
  ["../src-tauri/build.rs", "../src-tauri/src/lib.rs", "../src-tauri/capabilities/*.json"],
  { query: "?raw", import: "default", eager: true },
);

function file(name: string): string {
  const entry = Object.entries(raw).find(([path]) => path.endsWith(name));
  if (!entry) throw new Error(`${name} not found`);
  return entry[1];
}

type Capability = { identifier: string; windows: string[]; permissions: string[] };

const capabilities = Object.entries(raw)
  .filter(([path]) => path.endsWith(".json"))
  .map(([, text]) => JSON.parse(text) as Capability);

const handled = [...file("lib.rs").matchAll(/generate_handler!\[([^\]]*)\]/g)]
  .flatMap((m) => m[1]!.split(","))
  .map((s) => s.trim().split("::").pop() ?? "")
  .filter(Boolean);

const listed = [...(/COMMANDS: &\[&str\] = &\[([^\]]*)\]/.exec(file("build.rs"))?.[1] ?? "").matchAll(/"([a-z_]+)"/g)].map(
  (m) => m[1]!,
);

const allowed = (c: Capability): string[] =>
  c.permissions.filter((p) => !p.includes(":")).map((p) => p.replace(/^allow-/, "").replaceAll("-", "_"));

const forWindow = (label: string): string[] =>
  capabilities.filter((c) => c.windows.includes(label)).flatMap(allowed);

describe("which window may call which command", () => {
  it("lists in build.rs exactly the commands lib.rs handles", () => {
    expect(handled.length).toBeGreaterThan(10);
    expect([...listed].sort()).toEqual([...handled].sort());
  });

  it("gives every command to some window, and names no command that does not exist", () => {
    const given = capabilities.flatMap(allowed);
    expect([...new Set(given)].sort()).toEqual([...handled].sort());
  });

  it("puts each window label in one capability file", () => {
    const labels = capabilities.flatMap((c) => c.windows);
    expect(new Set(labels).size).toBe(labels.length);
    expect(labels.sort()).toEqual(["capture-*", "clip", "main", "note-*", "notes", "rec-*", "shot-*", "tray-menu"]);
  });

  it("keeps the All notes commands out of the note windows", () => {
    const note = forWindow("note-*");
    expect(forWindow("main")).toEqual(note);
    for (const command of ["list_notes", "refresh_list", "delete_note", "connect", "would_set_aside", "open_note_command", "open_releases", "set_focus_settings"]) {
      expect(note, command).not.toContain(command);
    }
  });

  it("lets All notes open the backups, from its Settings page", () => {
    expect(forWindow("notes")).toContain("open_web");
  });

  it("keeps the note's own commands and the autostart calls away from the wrong window", () => {
    const all = forWindow("notes");
    for (const command of ["read_note", "write_note", "sticky_get", "sticky_put", "sticky_delete", "set_pinned", "note_deleted"]) {
      expect(all, command).not.toContain(command);
    }
    const note = capabilities.find((c) => c.windows.includes("note-*"));
    expect(note?.permissions.some((p) => p.startsWith("autostart:"))).toBe(false);
  });

  it("gives the capture picker its three commands and no others of the app", () => {
    expect(forWindow("capture-*").sort()).toEqual(["capture_cancel", "capture_choose", "capture_frame"]);
    // All notes and the note windows (for the keys) start a capture; only All notes opens the permission page.
    expect(forWindow("notes")).toContain("start_capture");
    expect(forWindow("note-*")).toContain("start_capture");
    expect(forWindow("main")).toContain("start_capture");
    expect(forWindow("capture-*")).not.toContain("start_capture");
    expect(forWindow("notes")).toContain("open_capture_settings");
    expect(forWindow("note-*")).not.toContain("open_capture_settings");
    expect(forWindow("capture-*")).not.toContain("open_capture_settings");
    for (const command of ["capture_frame", "capture_choose", "capture_cancel"]) {
      expect(forWindow("notes"), command).not.toContain(command);
      expect(forWindow("note-*"), command).not.toContain(command);
      expect(forWindow("shot-*"), command).not.toContain(command);
    }
  });

  it("gives an editor window its picture and no other command of the app", () => {
    expect(forWindow("shot-*").sort()).toEqual(["shot_copy", "shot_image", "shot_save"]);
    expect(forWindow("notes")).not.toContain("shot_image");
    // The two that open a saved file are for My desk, nothing else.
    expect(forWindow("notes")).toEqual(expect.arrayContaining(["saved_open", "saved_show"]));
    for (const label of ["shot-*", "note-*", "capture-*", "clip", "rec-*"]) {
      expect(forWindow(label)).not.toContain("saved_open");
      expect(forWindow(label)).not.toContain("saved_show");
    }
    expect(forWindow("note-*")).not.toContain("shot_image");
    expect(forWindow("capture-*")).not.toContain("shot_image");
  });

  it("gives the tray menu its two commands, and no other window has them", () => {
    expect(forWindow("tray-menu").sort()).toEqual(["tray_menu_close", "tray_menu_pick"]);
    for (const window of ["notes", "note-*", "main", "capture-*", "shot-*", "clip", "rec-*"]) {
      expect(forWindow(window), window).not.toContain("tray_menu_pick");
    }
  });

  it("gives the clipboard history window its five commands and no others of the app", () => {
    expect(forWindow("clip").sort()).toEqual(["clip_clear", "clip_close", "clip_list", "clip_pick", "clip_star"]);
    // Settings, in All notes, switches it on and off; nothing else may.
    expect(forWindow("notes")).toEqual(expect.arrayContaining(["clip_state", "clip_switch", "clip_set_hotkey", "clip_set_paste", "clip_favorites_clear"]));
    for (const window of ["clip", "note-*", "capture-*", "shot-*"]) {
      for (const command of ["clip_switch", "clip_set_hotkey", "clip_set_paste", "clip_favorites_clear"]) {
        expect(forWindow(window), `${window} ${command}`).not.toContain(command);
      }
    }
    for (const command of ["clip_list", "clip_pick", "clip_close", "clip_clear", "clip_star"]) {
      expect(forWindow("notes"), command).not.toContain(command);
      expect(forWindow("note-*"), command).not.toContain(command);
      expect(forWindow("capture-*"), command).not.toContain(command);
      expect(forWindow("shot-*"), command).not.toContain(command);
    }
  });

  it("gives the recording frame its eleven commands and My desk only the one that opens it", () => {
    expect(forWindow("rec-*").sort()).toEqual([
      "rec_close",
      "rec_dismiss",
      "rec_move",
      "rec_pause",
      "rec_resize",
      "rec_resume",
      "rec_screen",
      "rec_set",
      "rec_start",
      "rec_status",
      "rec_stop",
    ]);
    expect(forWindow("notes")).toContain("rec_open");
    for (const window of ["rec-*", "note-*", "main", "capture-*", "shot-*", "clip"]) {
      expect(forWindow(window), window).not.toContain("rec_open");
    }
    for (const command of ["rec_status", "rec_set", "rec_screen", "rec_dismiss", "rec_move", "rec_pause", "rec_resume", "rec_resize", "rec_start", "rec_stop", "rec_close"]) {
      for (const window of ["notes", "note-*", "main", "capture-*", "shot-*", "clip"]) {
        expect(forWindow(window), `${window} ${command}`).not.toContain(command);
      }
    }
  });
});
