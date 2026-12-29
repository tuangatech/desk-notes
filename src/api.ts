// The Rust commands, and the events Rust sends. A note window never names its note: Rust
// takes it from the window that calls.

import { getVersion } from "@tauri-apps/api/app";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { disable, enable, isEnabled } from "@tauri-apps/plugin-autostart";

import type { Files } from "./buffer";
import type { CaptureStarted, RecOpened } from "./capture-reply";
import type { Clock } from "./clock";
import type { FocusSettings } from "./focus";
import { type Kind, kindNamed, type ListKind } from "./kind";
import type { Edge, RecFormat, RecQuality, RecShape, RecView } from "./rec-bar";
import type { Area } from "./picker";
import type { ApiResult, ListRound } from "./reply";
import type { Server } from "./session";

/** What a note window needs to draw itself, from Rust. */
export type NoteView = { kind: Kind; color: string; pinned: boolean; font_size: number };

/** A row of the My desk window. */
export type Row = {
  uid: string;
  kind: Kind;
  title: string;
  color: string;
  /** Text that has not reached Andy. */
  unsent: boolean;
  /** It has no text that this computer knows of. */
  blank: boolean;
  /** A Focus whose whole text is here. */
  focus: { text: string; clocks: Clock[] } | null;
  open: boolean;
  /** When Andy last stored the text, in UTC; null for a note it does not have. */
  updatedAt: string | null;
};

/** What My desk shows: the two rows at the top, and a card for each other note. */
export type Desk = {
  focus: Row;
  reminders: Row;
  notes: Row[];
  /** There are as many notes as Andy takes. */
  full: boolean;
};

/** The window's own note file; the names are the one-note app's and are not used. */
export const files: Files = {
  read: () => invoke<string | null>("read_note"),
  write: (_name, text) => invoke<void>("write_note", { text }),
  setAside: () => invoke<void>("set_aside_note"),
};

export const server: Server = {
  connection: () => invoke<string | null>("connection"),
  get: (ifNoneMatch) => invoke<ApiResult>("sticky_get", { ifNoneMatch }),
  put: (content, baseVersion) => invoke<ApiResult>("sticky_put", { content, baseVersion }),
  delete: () => invoke<ApiResult>("sticky_delete"),
};

/** The uid of this window's note: `main`, or what follows `note-` in the label. */
export function noteUid(): string {
  const label = getCurrentWindow().label;
  return label.startsWith("note-") ? label.slice("note-".length) : label;
}

export const noteState = (): Promise<NoteView> => invoke<NoteView>("note_state");
/** Whether this window's menu has Delete. */
export const deleteOffered = (): Promise<boolean> => invoke<boolean>("delete_offered");
export const setPinned = (pinned: boolean): Promise<void> => invoke("set_pinned", { pinned });
export const setColor = (color: string): Promise<void> => invoke("set_color", { color });
export const setFontSize = (size: number): Promise<void> => invoke("set_font_size", { size });
export const newNote = (): Promise<string> => invoke<string>("new_note_command");
/** From My desk only: the Focus, or the Reminders, made the first time. */
export const openList = (kind: ListKind): Promise<void> =>
  invoke("open_list_command", { kind });
export const openNote = (uid: string): Promise<void> => invoke("open_note_command", { uid });
export const openAllNotes = (): Promise<void> => invoke("open_all_notes");
export const focusSettings = (): Promise<FocusSettings> =>
  invoke<FocusSettings>("focus_settings");
/** From All notes only. */
export const setFocusSettings = (focus: FocusSettings): Promise<void> =>
  invoke("set_focus_settings", { focus });
/** Whether a reminder that rings brings its window to the front. From All notes only. */
export const remindersFront = (): Promise<boolean> => invoke<boolean>("reminders_front");
export const setRemindersFront = (on: boolean): Promise<void> =>
  invoke("set_reminders_front", { on });
/** The clocks of this window's note, which Rust keeps. */
export const readClocks = (): Promise<Clock[]> => invoke<Clock[]>("read_clocks");
export const writeClocks = (clocks: Clock[]): Promise<void> => invoke("write_clocks", { clocks });
/** A reminder is due: this window comes in front of the others, without taking the keys. */
export const bringForward = (): Promise<void> => invoke("bring_forward");
export const releaseNote = (): Promise<void> => invoke("release_note");
export const noteDeleted = (): Promise<void> => invoke("note_deleted");
export const flushed = (): Promise<void> => invoke("flushed");
/**
 * Takes the picture of the screen and opens the picker on it. `hide`: the window steps aside and
 * is not in the picture (the keys in Settings or in a note's window keep it).
 */
export const startCapture = (hide: boolean): Promise<CaptureStarted> =>
  invoke<CaptureStarted>("start_capture", { hide });
/** From the picker: the picture, as `frame_bytes` in Rust writes it. */
export const captureFrame = (): Promise<ArrayBuffer> => invoke<ArrayBuffer>("capture_frame");
/** From the picker: the chosen area as fractions of the picture. Rust opens the editor on it, or
 * does nothing when the area is too small. */
export const captureChoose = (area: Area): Promise<void> => invoke("capture_choose", { ...area });
export const captureCancel = (): Promise<void> => invoke("capture_cancel");
export const openCaptureSettings = (): Promise<void> => invoke("open_capture_settings");

// Screen recording: My desk opens the frame, the four windows of the frame do the rest.
/** From My desk: hides it and opens the frame. */
export const recOpen = (): Promise<RecOpened> => invoke<RecOpened>("rec_open");
export const recStatus = (): Promise<RecView> => invoke<RecView>("rec_status");
/** FPS, quality, format, shape and sound, before Record; kept for next time. */
export const recSet = (fps: number, quality: RecQuality, format: RecFormat, shape: RecShape, sound: boolean): Promise<void> =>
  invoke("rec_set", { fps, quality, format, shape, sound });
/** A screen chosen by its number, for a whole screen. */
export const recScreen = (index: number): Promise<void> => invoke("rec_screen", { index });
/** OK under a message of something that went wrong: the choices come back. */
export const recDismiss = (): Promise<void> => invoke("rec_dismiss");
/** The header (or the small control's grip) was dragged: how far the pointer went, in logical
 * pixels; `last`: it was let go, and it is dropped on one screen. */
export const recMove = (dx: number, dy: number, last: boolean): Promise<void> =>
  invoke("rec_move", { dx, dy, last });
/** An edge or a corner was dragged. */
export const recResize = (edge: Edge, dx: number, dy: number): Promise<void> =>
  invoke("rec_resize", { edge, dx, dy });
/** On a Mac: the mouse went down on a grip of this window (src/edge-grips.ts). */
export const edgeBegin = (): Promise<void> => invoke("edge_begin");
/** On a Mac: the mouse went `dx` and `dy` further on a grip; `last`: it was let go. */
export const edgeResize = (edge: string, dx: number, dy: number, last: boolean): Promise<void> =>
  invoke("edge_resize", { edge, dx, dy, last });
/** Record: `name` is what the Save dialog starts with, without its ending. */
export const recStart = (name: string): Promise<void> => invoke("rec_start", { name });
export const recPause = (): Promise<void> => invoke("rec_pause");
export const recResume = (): Promise<void> => invoke("rec_resume");
export const recStop = (): Promise<void> => invoke("rec_stop");
export const recClose = (): Promise<void> => invoke("rec_close");
/** Rust tells the frame how things are, now and then (`rec-state`, a `RecView`). */
export const REC_EVENT = "rec-state";
/** From an editor window: the PNG of its picture. */
export const shotImage = (): Promise<ArrayBuffer> => invoke<ArrayBuffer>("shot_image");
/** What Save… came to: the file's name (never its folder), or the dialog was closed. */
export type Saved = { status: "saved"; name: string } | { status: "cancelled" };
/** The picture with its marks as pixels (`packFrame`), to the clipboard. */
export const shotCopy = (frame: ArrayBuffer): Promise<void> => invoke("shot_copy", frame);
/** The picture with its marks as a PNG, to a file the user chooses in a Save dialog. */
export const shotSave = (png: ArrayBuffer, name: string): Promise<Saved> =>
  invoke<Saved>("shot_save", png, { headers: { "x-file-name": name } });
/** Opens the file that this window saved last in the system's program for its type. Rust knows
 * the path; the page never does. Rejects with a sentence to show. */
export const savedOpen = (): Promise<void> => invoke<void>("saved_open");
/** Shows that file in its folder (Finder, Explorer). */
export const savedShow = (): Promise<void> => invoke<void>("saved_show");
/** One remembered text of clipboard history, as the window shows it: a short preview, never the text. */
export type ClipRow = { id: number; preview: string; star: boolean };
/** The two lists of the clipboard window. */
export type ClipTab = "history" | "favorites";
/** The newer version My desk offers, or null (functional spec 20). */
export const updateOffer = (): Promise<string | null> => invoke<string | null>("update_offer");
/** Opens that release's page in the browser. */
export const updateOpen = (): Promise<void> => invoke<void>("update_open");
/** The line was closed: this version is not offered again. */
export const updateDismiss = (): Promise<void> => invoke<void>("update_dismiss");
/** The tray menu on Windows: does what the item `show`, `all` or `quit` says, and hides the menu. */
export const trayMenuPick = (item: string): Promise<void> => invoke<void>("tray_menu_pick", { item });
export const trayMenuClose = (): Promise<void> => invoke<void>("tray_menu_close");
/** For Settings: whether this system has clipboard history, whether it is on, its hotkey as the owner reads it, whether a pick is pasted at once, and how many favorites are saved. */
export type ClipState = { available: boolean; on: boolean; hotkey: string; paste: boolean; favorites: number };
/** From My desk: opens the clipboard history beside the pointer, or closes it. Refused, with the reason, while it is off. */
export const clipOpen = (): Promise<void> => invoke("clip_open");
export const clipState = (): Promise<ClipState> => invoke<ClipState>("clip_state");
/** Switches it on or off; rejects with the reason when it cannot be switched on. */
export const clipSwitch = (on: boolean): Promise<void> => invoke("clip_switch", { on });
/** Another hotkey (`Control+Alt+KeyH`); resolves to it as the owner reads it, rejects with the reason it was refused. */
export const clipSetHotkey = (hotkey: string): Promise<string> => invoke<string>("clip_set_hotkey", { hotkey });
export const clipSetPaste = (on: boolean): Promise<void> => invoke("clip_set_paste", { on });
export const clipList = (tab: ClipTab): Promise<ClipRow[]> => invoke<ClipRow[]>("clip_list", { tab });
/** Puts that text on the clipboard, closes the window and gives the focus back. */
export const clipPick = (id: number, tab: ClipTab): Promise<void> => invoke("clip_pick", { id, tab });
/** Stars or unstars a row; gives that tab's rows as they are now. Rejects with the reason when there are 12 favorites already. */
export const clipStar = (id: number, tab: ClipTab, on: boolean): Promise<ClipRow[]> => invoke<ClipRow[]>("clip_star", { id, tab, on });
/** From Settings: forgets every favorite. */
export const clipFavoritesClear = (): Promise<void> => invoke("clip_favorites_clear");
export const clipClose = (): Promise<void> => invoke("clip_close");
export const clipClear = (): Promise<ClipRow[]> => invoke<ClipRow[]>("clip_clear");
/** A double-click on the header: the normal size back, if the system made the window fill the screen. */
export const restoreSize = (): Promise<boolean> => invoke<boolean>("restore_size");
export const refreshList = (): Promise<void> => invoke("refresh_list");
export const listNotes = (): Promise<Desk> => invoke<Desk>("list_notes");
/** From All notes only. Resolves to the server's status (0 with no answer), or 202 when the note's own window will delete it. */
export const deleteNote = (uid: string): Promise<number> => invoke<number>("delete_note", { uid });
export const wouldSetAside = (address: string): Promise<boolean> =>
  invoke<boolean>("would_set_aside", { address });
export const connect = (address: string, token: string): Promise<ApiResult> =>
  invoke<ApiResult>("connect", { serverUrl: address, token });
export const connection = (): Promise<string | null> => invoke<string | null>("connection");
export const openWeb = (backupId: number | null = null): Promise<void> =>
  invoke<void>("open_web", { backupId });
export const openReleases = (): Promise<void> => invoke("open_releases");
export const appVersion = (): Promise<string> => getVersion();
export const autostart = { isEnabled, enable, disable };

/** What Rust sets in the window before the page loads. */
export function start(): { color: string; kind: Kind; isNew: boolean } {
  const given = (
    window as unknown as { __DESKNOTES__?: { color?: string; kind?: string; isNew?: boolean } }
  ).__DESKNOTES__;
  return {
    color: given?.color ?? "blue",
    kind: kindNamed(given?.kind),
    isNew: given?.isNew === true,
  };
}

type Unlisten = () => void;
// Listens through this window, not through the app. A plain `listen` has the target "any", and
// Tauri gives that target every event, including those Rust sent to one window with `emit_to`:
// a colour, a delete request or a close meant for one note would reach all of them.
const on = <T>(name: string, handler: (payload: T) => void): Promise<Unlisten> =>
  getCurrentWebviewWindow().listen<T>(name, (event) => handler(event.payload));

/** Rust stopped a clock of this note: another started, or the note was closed. */
export const onClocks = (handler: (clocks: Clock[]) => void) => on("clocks", handler);
export const onFocusSettings = (handler: (chosen: FocusSettings) => void) =>
  on("focus-settings", handler);
export const onNoteState = (handler: (view: NoteView) => void) => on("note-state", handler);
export const onFontSize = (handler: (size: number) => void) => on("font-size", handler);
export const onList = (handler: (round: ListRound) => void) => on("list-changed", handler);
export const onListChangedLocally = (handler: () => void) => on("list-changed-locally", handler);
export const onConnectionChanged = (handler: () => void) => on("connection-changed", handler);
/** Quit, or a change of server: write and send what there is, then call `flushed`. */
export const onFlush = (handler: () => void) => on("flush", handler);
export const onClosing = (handler: () => void) => on("closing", handler);
export const onOpened = (handler: () => void) => on("opened", handler);
export const onDeleteRequest = (handler: () => void) => on("delete-request", handler);
/** For My desk: something a tray item could not do. */
