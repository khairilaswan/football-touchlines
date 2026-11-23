import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Tauri expects a fixed port and does not want the screen cleared. The Rust
// build output (target/) must not be watched: on Windows, watching files
// cargo is still writing fails with EBUSY and stops the dev server.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 1420, strictPort: true, watch: { ignored: ["**/src-tauri/**", "**/target/**", "**/crates/**", "**/data/**"] } },
  build: {
    chunkSizeWarningLimit: 900,
    rollupOptions: {
      output: {
        manualChunks(id) {
          if (id.includes("node_modules")) return "vendor";
          if (id.includes("/src/analytics/")) return "analytics";
          if (id.includes("/src/studio/")) return "studio";
          return undefined;
        },
      },
    },
  },
});
