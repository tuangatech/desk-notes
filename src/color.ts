// The note's color: the palette button in the header and the strip of swatches under it. Picking one
// asks Rust, which keeps it, paints the window and shares it through Andy.

import { element } from "./dom";
import { COLORS, type Color } from "./preferences";

export function colorPicker(
  /** A swatch was picked. */
  picked: (color: Color) => void,
  /** The strip was used or dismissed, and the keyboard goes back to the note. */
  onDone: () => void,
) {
  const button = element<HTMLButtonElement>("#colors");
  const palette = element("#palette");
  const swatches = COLORS.map((color) => ({
    color,
    swatch: element<HTMLButtonElement>(`#palette [data-color="${color}"]`),
  }));

  const setOpen = (open: boolean) => {
    palette.hidden = !open;
    button.setAttribute("aria-expanded", String(open));
  };

  const done = () => {
    setOpen(false);
    onDone();
  };

  button.addEventListener("click", () => (palette.hidden ? setOpen(true) : done()));
  for (const { color, swatch } of swatches) {
    swatch.addEventListener("click", () => {
      picked(color);
      done();
    });
  }

  window.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && !palette.hidden) done();
  });
  // A click anywhere else, or on another window, puts the strip away.
  document.addEventListener("pointerdown", (event) => {
    const target = event.target as Node;
    if (!palette.contains(target) && !button.contains(target)) setOpen(false);
  });
  window.addEventListener("blur", () => setOpen(false));

  return {
    /** Shows the color in use. */
    show(current: string): void {
      document.documentElement.dataset.color = current;
      for (const { color, swatch } of swatches) {
        swatch.setAttribute("aria-pressed", String(color === current));
      }
    },
    close: () => setOpen(false),
    isOpen: () => !palette.hidden,
  };
}
