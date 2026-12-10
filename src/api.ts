// The Rust commands, and the one event Rust sends.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

import type { Files } from "./buffer";

export const files: Files = {
  read: (name) => invoke<string | null>("read_state", { name }),
  write: (name, text) => invoke<void>("write_state", { name, text }),
  setAside: (name) => invoke<void>("set_aside_state", { name }),
};

export function quitApp(): Promise<void> {
  return invoke<void>("quit_app");
}

/** Called when the tray's Quit is chosen. The app waits a few seconds for `quitApp`. */
export async function onQuitRequested(handler: () => void): Promise<void> {
  await listen("flush-and-quit", handler);
}
