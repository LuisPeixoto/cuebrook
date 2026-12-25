import { readFileSync } from "node:fs";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

const { version } = JSON.parse(readFileSync(new URL("./package.json", import.meta.url), "utf8"));

export default defineConfig({
  plugins: [react()],
  define: { __VERSION__: JSON.stringify(version) },
  clearScreen: false,
  server: { port: 1440, strictPort: true, watch: { ignored: ["**/src-tauri/**"] } },
  // The oldest webview supported is the one of macOS 13.
  build: { target: "safari16", chunkSizeWarningLimit: 700 },
});
