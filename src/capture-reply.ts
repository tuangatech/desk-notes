// What All notes says about the answer of `start_capture`. No DOM, no Tauri.

/** What Rust answers (`Started` in `capture.rs`). */
export type CaptureStarted =
  | { status: "ready"; id: number }
  | { status: "denied" }
  | { status: "busy" }
  | { status: "failed" };

/** What Rust answers to the film button (`Opened` in `rec.rs`). */
export type RecOpened = { status: "ready" } | { status: "denied" } | { status: "busy" } | { status: "failed" };

export type CaptureNote = {
  text: string;
  /** Show the button that opens System Settings. */
  settings: boolean;
};

export const DENIED =
  "Allow Desktop Toolkit in System Settings, Privacy & Security, Screen Recording, then quit and open it again.";
export const FAILED = "Can't capture the screen";

/** Null when there is nothing to say: the picker is opening, or a capture is already going on. */
export function captureNote(answer: CaptureStarted | RecOpened): CaptureNote | null {
  switch (answer.status) {
    case "denied":
      return { text: DENIED, settings: true };
    case "failed":
      return { text: FAILED, settings: false };
    default:
      return null;
  }
}
