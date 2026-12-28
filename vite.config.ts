import { defineConfig } from "vite";

import { resolve } from "node:path";

export default defineConfig({
  clearScreen: false,
  build: {
    rollupOptions: {
      // One page for a note window, one for All notes and Settings, one for the capture picker.
      input: {
        index: resolve(import.meta.dirname, "index.html"),
        notes: resolve(import.meta.dirname, "notes.html"),
        // The capture picker: a still picture of the screen to drag an area on.
        capture: resolve(import.meta.dirname, "capture.html"),
        // The picture editor, one window for each captured picture.
        shot: resolve(import.meta.dirname, "shot.html"),
        // The clipboard history window, opened by a hotkey.
        clip: resolve(import.meta.dirname, "clip.html"),
        // The four windows of the screen recording frame.
        rec: resolve(import.meta.dirname, "rec.html"),
        // The tray menu, drawn by the app on Windows.
        trayMenu: resolve(import.meta.dirname, "tray-menu.html"),
      },
    },
  },
  server: {
    // Must match build.devUrl in src-tauri/tauri.conf.json.
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
});
