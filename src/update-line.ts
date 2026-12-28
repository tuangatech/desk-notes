// The line on My desk that says a newer version is out (functional spec 20). Rust does the
// asking; this only shows what it says.

import { getCurrentWindow } from "@tauri-apps/api/window";

import { updateDismiss, updateOffer, updateOpen } from "./api";

export function showUpdateLine(line: HTMLElement, text: HTMLElement, open: HTMLElement, close: HTMLElement): void {
  const show = (version: string): void => {
    text.textContent = `Version ${version} is out`;
    line.hidden = false;
  };
  // Told while the app runs, or asked for when the page loads after Rust has already heard.
  void getCurrentWindow().listen<string>("update-available", (event) => show(event.payload));
  void updateOffer()
    .then((version) => {
      if (version) show(version);
    })
    .catch(() => {});
  open.addEventListener("click", () => void updateOpen().catch(() => {}));
  close.addEventListener("click", () => {
    line.hidden = true;
    void updateDismiss().catch(() => {});
  });
}
