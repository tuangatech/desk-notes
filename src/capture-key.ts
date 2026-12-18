// The keys that start a capture from All notes (the camera button does the same). No DOM and no
// Tauri imports. A Mac has Cmd+Ctrl+S; Windows has Ctrl+Shift+S, as Ctrl+Alt may be AltGr, which
// types letters on some keyboards.

/** What the page needs to know about a key press. */
export type KeyPress = {
  code: string;
  metaKey: boolean;
  ctrlKey: boolean;
  shiftKey: boolean;
  altKey: boolean;
  repeat: boolean;
  isComposing: boolean;
};

export function isCaptureKey(event: KeyPress, mac: boolean): boolean {
  if (event.code !== "KeyS" || event.repeat || event.isComposing || event.altKey) return false;
  return mac
    ? event.metaKey && event.ctrlKey && !event.shiftKey
    : event.ctrlKey && event.shiftKey && !event.metaKey;
}

/** The shortcut as the platform writes it. */
export const captureShortcut = (mac: boolean): string => (mac ? "⌃⌘S" : "Ctrl+Shift+S");

/** The camera button's own words. */
export const captureTitle = (mac: boolean): string => `Capture the screen (${captureShortcut(mac)})`;
