// Pin, text size and start at login: the header pin and the switches at the top of the
// Settings page. Each takes effect at once.

import { element } from "./dom";
import { nextSize, type PreferenceStore } from "./preferences";

export type Desktop = {
  /** Rust answers with the `pinned` event, which every control follows. */
  setPinned(pinned: boolean): Promise<void>;
  autostart: {
    isEnabled(): Promise<boolean>;
    enable(): Promise<void>;
    disable(): Promise<void>;
  };
};

const SIZE_KEYS: Record<string, -1 | 0 | 1> = { "+": 1, "=": 1, "-": -1, _: -1, "0": 0 };

export function options(preferences: PreferenceStore, desktop: Desktop) {
  const pin = element<HTMLButtonElement>("#pin");
  const onTop = element<HTMLInputElement>("#on-top");
  const autostart = element<HTMLInputElement>("#autostart");
  const message = element("#options-message");

  const say = (error: unknown) => {
    message.textContent = error instanceof Error ? error.message : String(error);
  };

  const showSize = () => {
    document.documentElement.style.setProperty(
      "--note-size",
      `${preferences.current.font_size}px`,
    );
  };

  const showPinned = (pinned: boolean) => {
    pin.setAttribute("aria-pressed", String(pinned));
    pin.title = pinned ? "Always on top: on" : "Always on top: off";
    onTop.checked = pinned;
  };

  const setPinned = (pinned: boolean) => void desktop.setPinned(pinned).catch(say);
  pin.addEventListener("click", () => setPinned(!preferences.current.pinned));
  onTop.addEventListener("change", () => setPinned(onTop.checked));

  autostart.addEventListener("change", () => {
    const wanted = autostart.checked;
    message.textContent = "";
    const done = wanted ? desktop.autostart.enable() : desktop.autostart.disable();
    void done.catch((error: unknown) => {
      autostart.checked = !wanted;
      say(error);
    });
  });

  window.addEventListener("keydown", (event) => {
    const step = SIZE_KEYS[event.key];
    if (step === undefined || !(event.ctrlKey || event.metaKey) || event.altKey) return;
    event.preventDefault();
    void preferences.update({ font_size: nextSize(preferences.current.font_size, step) });
    showSize();
  });

  return {
    /** Applies what was saved. Never rejects. */
    async start(): Promise<void> {
      await preferences.load();
      showSize();
      showPinned(preferences.current.pinned);
      await desktop.setPinned(preferences.current.pinned).catch(say);
    },
    /** Always on top was changed here or in the tray menu. */
    pinned(pinned: boolean): void {
      showPinned(pinned);
      void preferences.update({ pinned });
    },
    /** The Settings page was opened: start at login may have been changed outside the app. */
    opened(): void {
      void desktop.autostart.isEnabled().then((enabled) => {
        autostart.checked = enabled;
      }, say);
    },
  };
}
