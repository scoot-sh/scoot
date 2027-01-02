import { createHash } from "node:crypto"
import { readdirSync, readFileSync } from "node:fs"
import { fileURLToPath, URL } from "node:url"
import vue from "@vitejs/plugin-vue"
import { defineConfig } from "vitest/config"
import { thirdPartyLicenses } from "./vite-licenses.ts"
import { trialMetaTags } from "./origin-trial.mjs"

// The lab reads the shipped looks straight from ../looks (and the example
// desktops from ../docs/examples, scootbar's built-in default bar, and the
// letters scoot draws itself), so
// the presets can never drift from the files scoot ships. `fs.allow` lets
// the dev server serve those and the lab itself, and nothing else in the
// repository.
const allow = ["./", "../looks", "../docs/examples", "../addons/looks", "../addons/examples", "../resources/default-bar.toml", "../src/scoot/strokes.blood"].map((p) => fileURLToPath(new URL(p, import.meta.url)))

// The add-on looks' photos are not free, so the lab shows them only in a
// local run that asks: with SCOOT_LAB_UNFREE=1, src/tokens/presets.ts's
// `./addon-wallpapers` resolves to the module that imports them; otherwise
// to the empty one, and no build carries them (scripts/check-bundle.mjs
// refuses them besides).
const unfree = process.env.SCOOT_LAB_UNFREE === "1"
const alias = unfree ? [{ find: /^\.\/addon-wallpapers$/, replacement: fileURLToPath(new URL("./src/tokens/addon-wallpapers.unfree.ts", import.meta.url)) }] : []

// The renderer's version for the bitmap cache's keys: a hash of the files
// that decide a scene's pixels, so a bitmap cached by an older renderer is
// never shown. Computed when the config loads (each build, each dev start).
const renderer = createHash("sha256")
for (const f of [
  "wallpaper/prims.ts",
  "wallpaper/catalog.ts",
  "wallpaper/svg.ts",
  "wallpaper/render.ts",
  "wallpaper/anchors.ts",
  "wallpaper/keepclear.ts",
  "wallpaper/styles.ts",
  "wallpaper/emblems.ts",
  "wallpaper/filters.ts",
  "wallpaper/palette.ts",
  "wallpaper/variants.ts",
  "wallpaper/budget.ts",
  "wallpaper/grain.ts",
  "wallpaper/gl/jobs.ts",
  "wallpaper/gl/prims.ts",
  "wallpaper/gl/programs.ts",
  "wallpaper/gl/terrain.ts",
  "wallpaper/gl/draw.ts",
  // The golden and blue hours' height fog (GLSL that draw.ts puts in the terrain shader).
  "wallpaper/gl/fog.ts",
  // The hour presets and light params that light.ts turns into each job's light.
  "wallpaper/gl/light.ts",
  // The dunes, mesas and snowfield heightfields terrain3d draws.
  "wallpaper/gl/shapes.ts",
  "wallpaper/places/observatory.ts",
  "wallpaper/places/trails.ts",
  "wallpaper/places/lights.ts",
  "wallpaper/places/skyline.ts",
  "wallpaper/places/archetypes.ts",
  "wallpaper/places/landmark.ts",
  "wallpaper/places/catenary.ts",
  "wallpaper/places/bridge.ts",
  "wallpaper/places/rooftop.ts",
  "scene/raster.ts",
  // The open anchor follows the default layouts.
  "scene/visibility.ts",
  "scene/layout.ts",
  "tokens/color.ts",
  // The scene3d layer: its geometry, props, lighting and shaders, every file.
  ...(readdirSync(fileURLToPath(new URL("./src/wallpaper/gl/scene3d", import.meta.url)), { recursive: true }) as string[])
    .filter((f) => f.endsWith(".ts"))
    .sort()
    .map((f) => `wallpaper/gl/scene3d/${f}`),
  // The style chain: its runner, planner and every stage's GLSL.
  ...readdirSync(fileURLToPath(new URL("./src/wallpaper/chain", import.meta.url)), { recursive: true, encoding: "utf8" })
    .filter((f) => f.endsWith(".ts"))
    .sort()
    .map((f) => `wallpaper/chain/${f}`),
])
  renderer.update(readFileSync(fileURLToPath(new URL(`./src/${f}`, import.meta.url))))
// three.js draws the shader, terrain3d and scene3d layers: a new version can change their pixels.
renderer.update(JSON.parse(readFileSync(fileURLToPath(new URL("./node_modules/three/package.json", import.meta.url)), "utf8")).version)

export default defineConfig({
  // origin-trial.mjs: the published page's origin-trial tokens (WebMCP).
  plugins: [vue(), thirdPartyLicenses(), { name: "origin-trials", transformIndexHtml: () => trialMetaTags() }],
  define: { __RENDERER__: JSON.stringify(renderer.digest("hex").slice(0, 12)) },
  base: "./",
  resolve: { alias },
  server: { fs: { allow } },
  // Only fonts are inlined (as data: URLs, under Vite's 4 KiB default): every
  // other asset imported as a URL is emitted as a file, which
  // scripts/check-bundle.mjs checks. An explicit `?inline` import still
  // inlines, as a base64 data: URL; that gate fails any
  // `data:image/<type>;base64,` with a real payload in the page, JS or CSS.
  build: { target: "es2022", chunkSizeWarningLimit: 900, assetsInlineLimit: (file) => (/\.woff2?$/.test(file) ? undefined : false) },
  test: {
    include: ["tests/**/*.test.ts"],
    environment: "node",
    alias: { "vitest-environment-vue-client": fileURLToPath(new URL("./tests/vue-client-env.ts", import.meta.url)) },
  },
})
