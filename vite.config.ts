import { defineConfig } from "vite";

import { resolve } from "node:path";

export default defineConfig({
  clearScreen: false,
  build: {
    rollupOptions: {
      // One page for a note window, one for All notes and Settings.
      input: { index: resolve(import.meta.dirname, "index.html"), notes: resolve(import.meta.dirname, "notes.html") },
    },
  },
  server: {
    // Must match build.devUrl in src-tauri/tauri.conf.json.
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
});
