import { getCurrentWindow } from "@tauri-apps/api/window";

// Closing is how the window is hidden: the Rust side cancels the close and hides it.
document.querySelector<HTMLButtonElement>("#hide")?.addEventListener("click", () => {
  void getCurrentWindow().close();
});
