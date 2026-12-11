// What a note window takes from Rust and sends back: its pin and the text size. Each takes
// effect at once, and Rust tells every window that shows it.

import { element } from "./dom";
import { nextSize } from "./preferences";

export type Desktop = {
  setPinned(pinned: boolean): Promise<void>;
  setFontSize(size: number): Promise<void>;
};

export type View = { pinned: boolean; font_size: number };

const SIZE_KEYS: Record<string, -1 | 0 | 1> = { "+": 1, "=": 1, "-": -1, _: -1, "0": 0 };

export function options(desktop: Desktop, say: (error: unknown) => void) {
  const pin = element<HTMLButtonElement>("#pin");
  let current: View = { pinned: true, font_size: 14 };

  pin.addEventListener("click", () => void desktop.setPinned(!current.pinned).catch(say));

  window.addEventListener("keydown", (event) => {
    const step = SIZE_KEYS[event.key];
    if (step === undefined || !(event.ctrlKey || event.metaKey) || event.altKey) return;
    event.preventDefault();
    void desktop.setFontSize(nextSize(current.font_size, step)).catch(say);
  });

  return {
    /** Shows what Rust has: the pin and the text size. */
    show(view: View): void {
      current = view;
      pin.setAttribute("aria-pressed", String(view.pinned));
      pin.title = view.pinned ? "Always on top: on" : "Always on top: off";
      document.documentElement.style.setProperty("--note-size", `${view.font_size}px`);
    },
    size(size: number): void {
      this.show({ ...current, font_size: size });
    },
  };
}
