import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vitest/config";

import { steamArt } from "./scripts/steam-art.mjs";

// O Tauri carrega a interface de http://localhost:1420 em desenvolvimento.
export default defineConfig({
  plugins: [svelte(), steamArt()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  build: { target: "es2023", outDir: "dist", emptyOutDir: true },
  test: { environment: "node", include: ["src/**/*.test.ts"] },
});
