import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";

// 前端源码统一放 ui/，构建产物交给 Tauri 作为 frontendDist（../ui/dist）。
export default defineConfig({
  root: "ui",
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
  },
  build: {
    outDir: "dist",
    emptyOutDir: true,
  },
  test: {
    environment: "jsdom",
    include: ["src/**/*.test.{ts,tsx}"],
  },
});
