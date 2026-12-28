import { describe, expect, it } from "vitest";

import { menuKey } from "../src/tray-menu-keys";

describe("the keys of the tray menu", () => {
  it("starts at the top with Down and at the bottom with Up", () => {
    expect(menuKey("ArrowDown", -1, 3)).toEqual({ focus: 0 });
    expect(menuKey("ArrowUp", -1, 3)).toEqual({ focus: 2 });
  });

  it("goes round at both ends", () => {
    expect(menuKey("ArrowDown", 2, 3)).toEqual({ focus: 0 });
    expect(menuKey("ArrowUp", 0, 3)).toEqual({ focus: 2 });
    expect(menuKey("Home", 2, 3)).toEqual({ focus: 0 });
    expect(menuKey("End", 0, 3)).toEqual({ focus: 2 });
  });

  it("closes with Esc and leaves other keys alone", () => {
    expect(menuKey("Escape", 1, 3)).toBe("close");
    // Enter and Space press the highlighted button by themselves.
    expect(menuKey("Enter", 1, 3)).toBeNull();
    expect(menuKey("a", 1, 3)).toBeNull();
  });
});
