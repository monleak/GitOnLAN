import path from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";

const repo = path.dirname(fileURLToPath(import.meta.url));

export default defineConfig({
  root: "ui",
  base: "./",
  build: {
    outDir: "dist",
    emptyOutDir: true,
    target: "es2022",
  },
  server: {
    port: 1420,
    strictPort: true,
    fs: { allow: [repo] },
  },
});
