import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Tauri expects a fixed port and does not want the screen cleared. The Rust
// build output (target/) must not be watched: on Windows, watching files
// cargo is still writing fails with EBUSY and stops the dev server.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true, watch: { ignored: ["**/src-tauri/**", "**/target/**", "**/crates/**", "**/data/**"] } },
});
