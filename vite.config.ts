import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Tauri expects a fixed port and does not want the screen cleared. The Rust
// build output (target/) must not be watched: on Windows, watching files
// cargo is still writing fails with EBUSY and stops the dev server.
const isTauri = Boolean(process.env.TAURI_ENV_PLATFORM || process.env.TAURI_PLATFORM);

export default defineConfig({
  plugins: [react()],
  // Pre-bundle the on-demand stadium decoder to avoid a reload at kick-off.
  optimizeDeps: { include: ["three", "three/examples/jsm/loaders/KTX2Loader.js"] },
  clearScreen: false,
  server: {
    host: isTauri ? "127.0.0.1" : "0.0.0.0",
    port: isTauri ? 1420 : 3000,
    strictPort: isTauri,
    hmr: isTauri ? undefined : false,
    watch: {
      ignored: ["**/src-tauri/**", "**/target/**", "**/crates/**", "**/data/**", "**/.playwright-cli/**"],
    },
  },
  build: {
    chunkSizeWarningLimit: 900,
    rollupOptions: {
      output: {
        manualChunks(id) {
          if (id.includes("/node_modules/three/")) return "three";
          if (id.includes("node_modules")) return "vendor";
          if (id.includes("/src/analytics/")) return "analytics";
          if (id.includes("/src/studio/")) return "studio";
          return undefined;
        },
      },
    },
  },
});
