// The keys that start a capture (the camera button does the same) or a recording (the film button
// does the same) from My desk. No DOM and no Tauri imports. A Mac has Cmd+Ctrl+S and Cmd+Ctrl+R;
// Windows has Ctrl+Shift+S and Ctrl+Shift+R, as Ctrl+Alt may be AltGr, which types letters on some
// keyboards.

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

function isKey(event: KeyPress, code: string, mac: boolean): boolean {
  if (event.code !== code || event.repeat || event.isComposing || event.altKey) return false;
  return mac
    ? event.metaKey && event.ctrlKey && !event.shiftKey
    : event.ctrlKey && event.shiftKey && !event.metaKey;
}

export const isCaptureKey = (event: KeyPress, mac: boolean): boolean => isKey(event, "KeyS", mac);

/** The keys of the film button. */
export const isRecordKey = (event: KeyPress, mac: boolean): boolean => isKey(event, "KeyR", mac);

/** The shortcut as the platform writes it. */
export const captureShortcut = (mac: boolean): string => (mac ? "⌃⌘S" : "Ctrl+Shift+S");

/** The camera button's own words. */
export const captureTitle = (mac: boolean): string => `Capture the screen (${captureShortcut(mac)})`;

/** The shortcut of the film button as the platform writes it. */
export const recordShortcut = (mac: boolean): string => (mac ? "⌃⌘R" : "Ctrl+Shift+R");

/** The film button's own words. */
export const recordTitle = (mac: boolean): string => `Record the screen (${recordShortcut(mac)})`;
