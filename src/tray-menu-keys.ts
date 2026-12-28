// What a key does in the tray menu.

export type MenuKey = { focus: number } | "close" | null;

/** `current` is the highlighted item, or -1 for none. */
export function menuKey(key: string, current: number, count: number): MenuKey {
  switch (key) {
    case "ArrowDown":
      return { focus: (current + 1) % count };
    case "ArrowUp":
      return { focus: current <= 0 ? count - 1 : current - 1 };
    case "Home":
      return { focus: 0 };
    case "End":
      return { focus: count - 1 };
    case "Escape":
      return "close";
    default:
      return null;
  }
}
