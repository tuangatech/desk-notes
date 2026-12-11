// The Rust commands, and the events Rust sends.

import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

import type { Files } from "./buffer";
import type { ApiResult } from "./reply";
import type { Server } from "./session";

export const files: Files = {
  read: (name) => invoke<string | null>("read_state", { name }),
  write: (name, text) => invoke<void>("write_state", { name, text }),
  setAside: (name) => invoke<void>("set_aside_state", { name }),
};

export const server: Server = {
  connection: () => invoke<string | null>("connection"),
  connect: (address, token) => invoke<ApiResult>("connect", { serverUrl: address, token }),
  disconnect: () => invoke<void>("disconnect"),
  get: (ifNoneMatch) => invoke<ApiResult>("sticky_get", { ifNoneMatch }),
  put: (content, baseVersion) => invoke<ApiResult>("sticky_put", { content, baseVersion }),
};

export function quitApp(): Promise<void> {
  return invoke<void>("quit_app");
}

/** Called when the tray's Quit is chosen. The app waits a few seconds for `quitApp`. */
export async function onQuitRequested(handler: () => void): Promise<void> {
  await listen("flush-and-quit", handler);
}

/** Called when the tray's Settings is chosen. */
export async function onOpenSettings(handler: () => void): Promise<void> {
  await listen("open-settings", handler);
}
