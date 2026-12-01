import { createHash } from "node:crypto"
import { readdirSync, readFileSync } from "node:fs"
import { fileURLToPath, URL } from "node:url"
import vue from "@vitejs/plugin-vue"
import { defineConfig } from "vitest/config"

// The lab reads the shipped looks straight from ../looks (and the example
// desktops from ../docs/examples, and scootbar's built-in default bar), so
// the presets can never drift from the files scoot ships. `fs.allow` lets
// the dev server serve those and the lab itself, and nothing else in the
// repository.
const allow = ["./", "../looks", "../docs/examples", "../crates/scootbar/default-bar.toml"].map((p) => fileURLToPath(new URL(p, import.meta.url)))

// The renderer's version for the bitmap cache's keys: a hash of the files
// that decide a scene's pixels, so a bitmap cached by an older renderer is
// never shown. Computed when the config loads (each build, each dev start).
const renderer = createHash("sha256")
for (const f of [
  "wallpaper/prims.ts",
  "wallpaper/catalog.ts",
  "wallpaper/svg.ts",
  "wallpaper/render.ts",
  "wallpaper/styles.ts",
  "wallpaper/emblems.ts",
  "wallpaper/filters.ts",
  "wallpaper/palette.ts",
  "wallpaper/grain.ts",
  "wallpaper/gl/jobs.ts",
  "wallpaper/gl/prims.ts",
  "wallpaper/gl/programs.ts",
  "wallpaper/gl/terrain.ts",
  "wallpaper/gl/draw.ts",
  "scene/raster.ts",
  "tokens/color.ts",
  // The style chain: its runner, planner and every stage's GLSL.
  ...readdirSync(fileURLToPath(new URL("./src/wallpaper/chain", import.meta.url)), { recursive: true, encoding: "utf8" })
    .filter((f) => f.endsWith(".ts"))
    .sort()
    .map((f) => `wallpaper/chain/${f}`),
])
  renderer.update(readFileSync(fileURLToPath(new URL(`./src/${f}`, import.meta.url))))
// three.js draws the shader and terrain3d layers: a new version can change their pixels.
renderer.update(JSON.parse(readFileSync(fileURLToPath(new URL("./node_modules/three/package.json", import.meta.url)), "utf8")).version)

export default defineConfig({
  plugins: [vue()],
  define: { __RENDERER__: JSON.stringify(renderer.digest("hex").slice(0, 12)) },
  base: "./",
  server: { fs: { allow } },
  build: { target: "es2022", chunkSizeWarningLimit: 900 },
  test: { include: ["tests/**/*.test.ts"], environment: "node" },
})
