import { fileURLToPath, URL } from "node:url"
import vue from "@vitejs/plugin-vue"
import { defineConfig } from "vitest/config"

// The lab reads the shipped looks straight from ../looks (and the example
// desktops from ../docs/examples), so the presets can never drift from the
// files scoot ships. `fs.allow` lets the dev server serve those two
// directories and the lab itself, and nothing else in the repository.
const allow = ["./", "../looks", "../docs/examples"].map((p) => fileURLToPath(new URL(p, import.meta.url)))

export default defineConfig({
  plugins: [vue()],
  base: "./",
  server: { fs: { allow } },
  build: { target: "es2022", chunkSizeWarningLimit: 900 },
  test: { include: ["tests/**/*.test.ts"], environment: "node" },
})
