// What the parts of the recording frame show and allow, for what Rust says is going on
// (`View` in `rec.rs`). No DOM, no Tauri imports, so that it is tested.

export type RecPhase = "ready" | "starting" | "recording" | "paused" | "saving";
export type RecQuality = "low" | "medium" | "high";
export type RecFormat = "gif" | "mp4";
export type RecShape = "free" | "1:1" | "4:3" | "3:2" | "full";

/** What Rust sends with the `rec-state` event, and answers `rec_status` with. */
export type RecView = {
  phase: RecPhase;
  /** The choices of the bar. */
  fps: number;
  quality: RecQuality;
  format: RecFormat;
  /** What the frame covers: any area, one that keeps a ratio, or a whole screen. */
  shape: RecShape;
  /** The screens' sizes in pixels, from the left, and which one the recorder is on. */
  screens: [number, number][];
  screen: number;
  /** This computer can make an MP4, so the bar offers it (not yet on Windows). */
  mp4: boolean;
  /** An MP4 gets the computer's sound; and whether that can be had here. */
  sound: boolean;
  canSound: boolean;
  /** The area recorded, in the unit of the screen (points on a Mac, pixels on Windows). */
  width: number;
  height: number;
  /** The size of the pictures in the file, in pixels. */
  fileWidth: number;
  fileHeight: number;
  /** Milliseconds since the recording began. */
  ms: number;
  /** About how many bytes the file will be. */
  bytes: number;
  /** Said while the file is made: the recording ended early (the disk is nearly full). */
  notice: string | null;
  /** While saving: from 0 to 1. */
  progress: number;
  /** What went wrong; the frame is then ready again. */
  error: string | null;
};

/** The longest recording of a format, as `Format::longest` in `recorder.rs`: an MP4's file is much smaller. */
export const longestMs = (format: RecFormat): number => (format === "mp4" ? 120_000 : 60_000);

/** What the bar offers, as in `FPS_CHOICES` in `recorder.rs` and the names of `Quality`. */
export const FPS_CHOICES = [5, 8, 10, 15, 30] as const;
/** The rates a format offers, as `Format::fps_choices`: an MP4 is cheap enough for 30, and 5 saves it almost nothing. */
export const fpsChoices = (format: RecFormat): readonly number[] => (format === "mp4" ? [8, 10, 15, 30] : [5, 8, 10, 15]);

/** The note while the second before recording runs: its dots go one by one, so that the wait can be seen. */
export function startingNote(elapsedMs: number): string {
  const dots = Math.max(0, 3 - Math.floor(elapsedMs / 250));
  return `Starting${".".repeat(dots)}`;
}
export const FORMATS: readonly { name: RecFormat; label: string }[] = [
  { name: "gif", label: "GIF" },
  { name: "mp4", label: "MP4" },
];
/** What the frame covers, as `Shape` in `rec.rs`: no ratio for free and a whole screen. Portrait ones are not offered. */
export const SHAPES: readonly { name: RecShape; label: string; ratio: readonly [number, number] | null }[] = [
  { name: "free", label: "Free", ratio: null },
  { name: "1:1", label: "1:1", ratio: [1, 1] },
  { name: "4:3", label: "4:3", ratio: [4, 3] },
  { name: "3:2", label: "3:2", ratio: [3, 2] },
  { name: "full", label: "Full screen", ratio: null },
];

/** A whole screen is offered for an MP4 only: a GIF of one is big and its text is unreadable. */
export const offersFull = (view: RecView): boolean => view.mp4 && view.format === "mp4";

/** Sound is offered for an MP4 only, where it can be had: a GIF holds none. */
export const offersSound = (view: RecView): boolean => view.canSound && view.format === "mp4";

export const SOUNDS: readonly { name: "off" | "on"; label: string }[] = [
  { name: "off", label: "Off" },
  { name: "on", label: "On" },
];

export const isFull = (view: RecView): boolean => view.shape === "full";

/** While a whole screen is recorded and saved, the panel is a small control. */
export const isControl = (view: RecView): boolean => isFull(view) && view.phase !== "ready";

/** The row that chooses a screen: with a whole screen and more screens than one. */
export type ScreenChoice = { count: number; chosen: number; size: string };

export function screenChoice(view: RecView): ScreenChoice | null {
  if (!isFull(view) || view.phase !== "ready" || view.screens.length < 2) return null;
  const [width, height] = view.screens[view.screen] ?? view.screens[0]!;
  return { count: view.screens.length, chosen: view.screen, size: `${width} × ${height}` };
}

/** The little rectangle before a ratio's label (Free has its own drawing in `rec.ts`): the same area for each, so that none looks bigger. */
export function shapeIcon(ratio: readonly [number, number]): { width: number; height: number } {
  const area = 150;
  const [a, b] = ratio;
  return { width: Math.round(Math.sqrt((area * a) / b) * 10) / 10, height: Math.round(Math.sqrt((area * b) / a) * 10) / 10 };
}

export const QUALITIES: readonly { name: RecQuality; label: string }[] = [
  { name: "low", label: "Low" },
  { name: "medium", label: "Medium" },
  { name: "high", label: "High" },
];

const two = (n: number): string => String(n).padStart(2, "0");

/** `00:07`: whole seconds, and never more than the longest. */
export function clock(ms: number, longest: number): string {
  const seconds = Math.floor(Math.min(Math.max(ms, 0), longest) / 1000);
  return `${two(Math.floor(seconds / 60))}:${two(seconds % 60)}`;
}

/** The size of the pictures in the file, the one number that matters: "1280 × 720". When the file
 * is the clear area's size, the area is said, as the frame was drawn. The pixel a side that Windows
 * leaves off, and the one that makes an MP4's size even, are no change of size. */
export function sizeText(view: RecView): string {
  return sameSize(view) ? `${view.width} × ${view.height}` : `${view.fileWidth} × ${view.fileHeight}`;
}

const sameSize = (view: RecView): boolean =>
  Math.abs(view.width - view.fileWidth) <= 3 && Math.abs(view.height - view.fileHeight) <= 3;

/** What the pointer on the size says: the clear area, when the file's pictures are another size. */
export function sizeTip(view: RecView): string {
  const file = "The size of the pictures in the file.";
  return sameSize(view) ? file : `${file} The ${isFull(view) ? "screen" : "clear area"} is ${view.width} × ${view.height}.`;
}

/** The frame is red from Record until the recording ends. */
export const isRed = (view: RecView): boolean => view.phase === "starting" || view.phase === "recording";

/** What may be done in each state. The frame resizes, and closes, only when ready; it moves also
 * while paused (the capture then goes on from the new place), but not while recording. A whole
 * screen is not resized, and its panel or control moves at any time: it is not in the picture. */
export type Allowed = {
  move: boolean;
  resize: boolean;
  close: boolean;
  record: boolean;
  pause: boolean;
  resume: boolean;
  stop: boolean;
  choose: boolean;
};

export function allowed(view: RecView): Allowed {
  const ready = view.phase === "ready";
  return {
    move: ready || view.phase === "paused" || isFull(view),
    resize: ready && !isFull(view),
    close: ready,
    record: ready,
    pause: view.phase === "recording",
    resume: view.phase === "paused",
    stop: view.phase === "recording" || view.phase === "paused",
    choose: ready,
  };
}

/** The frame is amber while the recording is held. */
export const isPaused = (view: RecView): boolean => view.phase === "paused";

/** The header: the title, and the size of the clear area while the frame can still be changed. */
export type Header = { title: string; size: string | null; live: boolean; paused: boolean };

export function headerOf(view: RecView): Header {
  const ready = view.phase === "ready";
  return {
    title: isRed(view)
      ? "Recording"
      : isPaused(view)
        ? "Paused"
        : view.phase === "saving"
          ? "Saving"
          : "Screen recorder",
    size: ready ? sizeText(view) : null,
    live: isRed(view),
    paused: isPaused(view),
  };
}

/** About how big the file will be: "≈ 240 KB", "≈ 1.4 MB". */
export function fileSizeText(bytes: number): string {
  if (bytes < 1000) return "< 1 KB";
  if (bytes < 1_000_000) return `≈ ${Math.round(bytes / 1000)} KB`;
  return `≈ ${(bytes / 1_000_000).toFixed(1)} MB`;
}

/** The time and the size of a recording that is going on. */
export type Readout = { time: string; of: string; size: string; fraction: number };

/** The bar's middle and its button. */
export type Bar = {
  /** The FPS and quality choices and the format. */
  choices: boolean;
  readout: Readout | null;
  /** A line of its own (Starting…, Saving…, an error). */
  note: string | null;
  isError: boolean;
  /** Under the note while saving, from 0 to 1. */
  progress: number | null;
  /** The buttons at the right, in order. */
  buttons: ButtonName[];
};

export type ButtonName = "ok" | "record" | "pause" | "resume" | "stop";

const making = (view: RecView): string => `Making the ${view.format === "mp4" ? "MP4" : "GIF"}…`;

export function barOf(view: RecView): Bar {
  const none = { choices: false, readout: null, note: null, isError: false, progress: null, buttons: [] as ButtonName[] };
  switch (view.phase) {
    case "starting":
      return { ...none, note: startingNote(0) };
    case "recording":
    case "paused": {
      // The same readout; while paused the clock stands still and the one button is Resume.
      const longest = longestMs(view.format);
      return {
        ...none,
        readout: {
          time: clock(view.ms, longest),
          of: `/ ${clock(longest, longest)}`,
          size: fileSizeText(view.bytes),
          fraction: Math.min(Math.max(view.ms / longest, 0), 1),
        },
        buttons: view.phase === "paused" ? ["resume", "stop"] : ["pause", "stop"],
      };
    }
    case "saving":
      return { ...none, note: view.notice ? `${view.notice} ${making(view)}` : making(view), progress: Math.min(Math.max(view.progress, 0), 1) };
    case "ready":
      // An error takes the place of the choices: OK brings them back, Record tries again.
      return view.error
        ? { ...none, note: view.error, isError: true, buttons: ["ok", "record"] }
        : { ...none, choices: true, buttons: ["record"] };
  }
}

/** The strips and grips that start a resize, by the sides they move. */
export const EDGES = ["n", "s", "e", "w", "nw", "ne", "sw", "se"] as const;
export type Edge = (typeof EDGES)[number];
