// Keeps a part of the recording frame inside its window (technical design 21.2). Windows, at a
// display scale such as 150 %: when a window's size is not a whole number of CSS pixels, its page
// is up to a pixel larger than the window, and the outer line on the right (or at the bottom)
// falls outside it. Only the window knows its real size, in the screen's pixels.

interface Size {
  width: number;
  height: number;
}

interface Sized {
  innerSize(): Promise<Size>;
  onResized(handler: (event: { payload: Size }) => void): Promise<unknown>;
}

/** How far a page of `page` CSS pixels reaches past a window that holds `real` of them. More than
 * the rounding can make means that one of the two is not yet told of a change of size. */
export function overhang(page: number, real: number): number {
  const over = page - real;
  return over > 0 && over < 1.5 ? over : 0;
}

/** Draws `part`, which fills the page, short of the page's right and bottom by what is outside the
 * window. It still follows the page while the window's news of a new size is on the way. */
export function keepToWindow(part: HTMLElement, here: Sized): void {
  let size: Size | null = null;
  const fit = (): void => {
    const page = window.visualViewport;
    if (!size || !page) return;
    const scale = window.devicePixelRatio;
    part.style.right = `${overhang(page.width, size.width / scale)}px`;
    part.style.bottom = `${overhang(page.height, size.height / scale)}px`;
  };
  void here.onResized(({ payload }) => {
    size = payload;
    fit();
  });
  window.addEventListener("resize", fit);
  void here.innerSize().then(
    (first) => {
      size ??= first;
      fit();
    },
    () => {},
  );
}
