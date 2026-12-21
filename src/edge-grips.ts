// Edge and corner grips for a note window and My desk on a Mac (technical design 15.10). A window
// with no title bar is resized by the system only from a hair-thin strip at its edge, and the page
// changes the pointer back to an arrow over it. So the page draws its own grips, with the
// pointers of resizing, and Rust sizes the window. Windows has its own border and gets none.

import { edgeBegin, edgeResize } from "./api";
import { Coalescer } from "./rec-drag";

export type GripEdge = "n" | "s" | "e" | "w" | "nw" | "ne" | "sw" | "se";

export const GRIP_EDGES: readonly GripEdge[] = ["n", "s", "e", "w", "nw", "ne", "sw", "se"];

/** Puts the eight grips over the page, on a Mac only. */
export function installEdgeGrips(): void {
  if (!/Mac/i.test(navigator.userAgent)) return;
  for (const edge of GRIP_EDGES) {
    const grip = document.createElement("div");
    grip.className = `edge-grip edge-${edge}`;
    grip.setAttribute("aria-hidden", "true");
    document.body.append(grip);
    follow(grip, edge);
  }
}

/** A drag of the pointer on one grip. `screenX` and `screenY` do not change when the window under
 * the pointer moves, so the distance is right however late the window follows. */
function follow(grip: HTMLElement, edge: GripEdge): void {
  const coalescer = new Coalescer((dx, dy, last) => edgeResize(edge, dx, dy, last));
  let last: { x: number; y: number } | null = null;
  grip.addEventListener("pointerdown", (event) => {
    if (event.button !== 0) return;
    last = { x: event.screenX, y: event.screenY };
    grip.setPointerCapture(event.pointerId);
    event.preventDefault();
    void edgeBegin().catch(() => {});
  });
  grip.addEventListener("pointermove", (event) => {
    if (!last) return;
    coalescer.add(event.screenX - last.x, event.screenY - last.y);
    last = { x: event.screenX, y: event.screenY };
  });
  const end = () => {
    if (last) coalescer.finish();
    last = null;
  };
  grip.addEventListener("pointerup", end);
  grip.addEventListener("pointercancel", end);
}
