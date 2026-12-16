// A double-click on a window's header gives the window its normal size back after the system
// made it fill the screen (on a Mac, a drag to the top edge). Rust decides whether there is
// anything to restore: a window of ordinary size is left alone.

/** What the listener needs of the header: a stand-in in tests. */
type Header = Pick<HTMLElement, "addEventListener">;

/** The buttons in the header are clicked in pairs too, and are not the header. */
const NOT_THE_HEADER = "button, a, input, select, textarea, [role='menu']";

export function restoreOnDoubleClick(header: Header, restore: () => Promise<unknown>): void {
  header.addEventListener("dblclick", (event) => {
    const target = event.target as Element | null;
    if (target?.closest?.(NOT_THE_HEADER)) return;
    void restore().catch(() => {});
  });
}
