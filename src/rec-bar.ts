// What the parts of the recording frame show and allow, for what Rust says is going on
// (`View` in `rec.rs`). No DOM, no Tauri imports, so that it is tested.

export type RecPhase = "ready" | "starting" | "recording" | "saving";
export type RecQuality = "low" | "medium" | "high";

/** What Rust sends with the `rec-state` event, and answers `rec_status` with. */
export type RecView = {
  phase: RecPhase;
  /** The choices of the bar. */
  fps: number;
  quality: RecQuality;
  format: "gif";
  /** The clear area, in the unit of the screen (points on a Mac, pixels on Windows). */
  width: number;
  height: number;
  /** Milliseconds since the recording began. */
  ms: number;
  frames: number;
  /** While saving: from 0 to 1. */
  progress: number;
  /** What went wrong; the frame is then ready again. */
  error: string | null;
};

/** The longest recording, as in `LONGEST` in `recorder.rs`. */
export const LONGEST_MS = 60_000;

/** What the bar offers, as in `FPS_CHOICES` in `recorder.rs` and the names of `Quality`. */
export const FPS_CHOICES = [5, 8, 10, 15] as const;
export const QUALITIES: readonly { name: RecQuality; label: string }[] = [
  { name: "low", label: "Low" },
  { name: "medium", label: "Medium" },
  { name: "high", label: "High" },
];

const two = (n: number): string => String(n).padStart(2, "0");

/** `00:07`: whole seconds, and never more than the longest. */
export function clock(ms: number): string {
  const seconds = Math.floor(Math.min(Math.max(ms, 0), LONGEST_MS) / 1000);
  return `${two(Math.floor(seconds / 60))}:${two(seconds % 60)}`;
}

export const sizeText = (view: RecView): string => `${view.width} × ${view.height}`;

/** The frame is red from Record until the recording ends. */
export const isRed = (view: RecView): boolean => view.phase === "starting" || view.phase === "recording";

/** What may be done in each state. The frame moves and resizes, and closes, only when ready. */
export type Allowed = { move: boolean; close: boolean; record: boolean; stop: boolean; choose: boolean };

export function allowed(view: RecView): Allowed {
  const ready = view.phase === "ready";
  return { move: ready, close: ready, record: ready, stop: view.phase === "recording", choose: ready };
}

/** The header: the title, and the size of the clear area while the frame can still be changed. */
export type Header = { title: string; size: string | null; live: boolean };

export function headerOf(view: RecView): Header {
  const ready = view.phase === "ready";
  return {
    title: isRed(view) ? "Recording" : view.phase === "saving" ? "Saving" : "Screen recorder",
    size: ready ? sizeText(view) : null,
    live: isRed(view),
  };
}

/** The time and frames of a recording that is going on. */
export type Readout = { time: string; of: string; frames: string; fraction: number };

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
  button: "record" | "stop" | null;
};

export function barOf(view: RecView): Bar {
  const none = { choices: false, readout: null, note: null, isError: false, progress: null, button: null };
  switch (view.phase) {
    case "starting":
      return { ...none, note: "Starting…" };
    case "recording":
      return {
        ...none,
        readout: {
          time: clock(view.ms),
          of: `/ ${clock(LONGEST_MS)}`,
          frames: view.frames === 1 ? "1 frame" : `${view.frames} frames`,
          fraction: Math.min(Math.max(view.ms / LONGEST_MS, 0), 1),
        },
        button: "stop",
      };
    case "saving":
      return { ...none, note: "Making the GIF…", progress: Math.min(Math.max(view.progress, 0), 1) };
    case "ready":
      // An error takes the place of the choices until Record is pressed again.
      return view.error
        ? { ...none, note: view.error, isError: true, button: "record" }
        : { ...none, choices: true, button: "record" };
  }
}

/** The strips and grips that start a resize, by the sides they move. */
export const EDGES = ["n", "s", "e", "w", "nw", "ne", "sw", "se"] as const;
export type Edge = (typeof EDGES)[number];
