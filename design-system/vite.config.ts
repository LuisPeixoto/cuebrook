import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  root: "gallery",
  base: "./",
  plugins: [react()],
  server: { port: 5210, fs: { allow: [".."] } },
  build: { outDir: "../dist", emptyOutDir: true },
});
