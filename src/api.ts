// The Rust commands, and the events Rust sends.

import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";

import type { Files } from "./buffer";
import type { Desktop } from "./options";
import type { ApiResult } from "./reply";
import type { ColorServer } from "./colorsync";
import type { Server } from "./session";

export const files: Files = {
  read: (name) => invoke<string | null>("read_state", { name }),
  write: (name, text) => invoke<void>("write_state", { name, text }),
  setAside: (name) => invoke<void>("set_aside_state", { name }),
};

export const server: Server = {
  connection: () => invoke<string | null>("connection"),
  connect: (address, token) => invoke<ApiResult>("connect", { serverUrl: address, token }),
  get: (ifNoneMatch) => invoke<ApiResult>("sticky_get", { ifNoneMatch }),
  put: (content, baseVersion) => invoke<ApiResult>("sticky_put", { content, baseVersion }),
};

export const colorServer: ColorServer = {
  list: (ifNoneMatch) => invoke<ApiResult>("sticky_list", { ifNoneMatch }),
  setColor: (color) => invoke<ApiResult>("sticky_color", { color }),
};

export const desktop: Desktop = {
  setPinned: (pinned) => invoke<void>("set_pinned", { pinned }),
  autostart: { isEnabled, enable, disable },
};

/** Opens Andy's sticky page, or one backup on it, in the browser. */
export function openWeb(backupId: number | null = null): Promise<void> {
  return invoke<void>("open_web", { backupId });
}

/** The version in package.json. */
export const appVersion = (): Promise<string> => getVersion();

export const paintWindow = (color: string): Promise<void> => invoke("paint_window", { color });

export const openReleases = (): Promise<void> => invoke("open_releases");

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

/** Called when always on top has changed, from here or from the tray menu. */
export async function onPinned(handler: (pinned: boolean) => void): Promise<void> {
  await listen<boolean>("pinned", (event) => handler(event.payload));
}
