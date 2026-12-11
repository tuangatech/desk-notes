// The note's color: the ⋯ button in the header and the strip of swatches under it.

import { element } from "./dom";
import { COLORS, type Color, type PreferenceStore } from "./preferences";

export function colorPicker(
  preferences: PreferenceStore,
  /** Paints behind the page, which shows while the window is resized. */
  paint: (color: Color) => Promise<void>,
  /** The strip was used or dismissed, and the keyboard goes back to the note. */
  onDone: () => void,
  /** A swatch was picked. It is kept and shared by the caller, which then calls `show`. */
  picked: (color: Color) => void,
) {
  const button = element<HTMLButtonElement>("#colors");
  const palette = element("#palette");
  const swatches = COLORS.map((color) => ({
    color,
    swatch: element<HTMLButtonElement>(`#palette [data-color="${color}"]`),
  }));

  const show = () => {
    const current = preferences.current.color;
    document.documentElement.dataset.color = current;
    for (const { color, swatch } of swatches) {
      swatch.setAttribute("aria-pressed", String(color === current));
    }
    void paint(current).catch(() => {});
    // color.js reads this before the page is first drawn.
    try {
      localStorage.setItem("color", current);
    } catch {
      // Then the next start is blue for a moment.
    }
  };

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
      show();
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
    /** Applies the saved color. */
    show,
    close: () => setOpen(false),
  };
}
