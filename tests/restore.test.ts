import { describe, expect, it, vi } from "vitest";

import { restoreOnDoubleClick } from "../src/restore";

/** A header that keeps its listener, and a click on something inside it (or on the header). */
function header() {
  let listener: ((event: Event) => void) | undefined;
  const fake = {
    addEventListener: (_type: string, fn: (event: Event) => void) => {
      listener = fn;
    },
  } as unknown as HTMLElement;
  const click = (inside: string | null) =>
    listener?.({
      target: { closest: (selector: string) => (inside && selector.includes(inside) ? {} : null) },
    } as unknown as Event);
  return { fake, click };
}

describe("restoreOnDoubleClick", () => {
  it("asks for the normal size on a double-click on the header itself", () => {
    const restore = vi.fn(() => Promise.resolve(true));
    const { fake, click } = header();
    restoreOnDoubleClick(fake, restore);
    click(null);
    expect(restore).toHaveBeenCalledTimes(1);
  });

  it("leaves a double-click on a button to the button", () => {
    const restore = vi.fn(() => Promise.resolve(true));
    const { fake, click } = header();
    restoreOnDoubleClick(fake, restore);
    click("button");
    expect(restore).not.toHaveBeenCalled();
  });

  it("does not mind a refused call", async () => {
    const restore = vi.fn(() => Promise.reject(new Error("not allowed")));
    const { fake, click } = header();
    restoreOnDoubleClick(fake, restore);
    click(null);
    await Promise.resolve();
    expect(restore).toHaveBeenCalled();
  });
});
