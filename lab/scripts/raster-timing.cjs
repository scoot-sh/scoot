#!/usr/bin/env node
// Time what a heavy wallpaper scene costs the page, under software raster.
// Not run in CI: it needs a browser and its numbers are machine-specific.
//
//   pnpm --dir lab exec vite --port 5423 &   # the dev server
//   NODE_PATH=/path/to/node_modules node lab/scripts/raster-timing.cjs [URL]
//
// URL defaults to http://localhost:5423/. CHROME names a Chromium binary if
// Playwright's own is not installed. Headless Chromium rasterizes in
// software, at deviceScaleFactor 1 in a 1600x1000 viewport.
//
// For each spec it reports, in ms:
//   raw      one raster of the scene's SVG at 1920x1080 (drawImage), what
//            the raster budget (LIMITS.raster in src/wallpaper/spec.ts) bounds;
//   compose  lab.composeWallpaper until the stage shows the scene's bitmap
//            (aspirational) or its baked WebP (native);
//   longest  the longest gap between frames meanwhile (how long the page froze);
//   switch   the two frames after each lab.scene("workspace", i).
// `raster` is the validator's estimate in full-canvas filter passes.
//
// Recorded 2026-11-28 (4 vCPU container, headless Chrome, software raster),
// after the bitmap paint and the raster budget:
//   spec              raster  raw   compose asp/nat   switch asp / nat (max)
//   blobs12           12.0    ~900  ~1100 / ~1250     <=110 / <=100
//   blobs5_water      11.75   ~1000 ~1200 / ~1350     <=110 / <=100
//   blobs2_water2     11.75   ~1000 ~1200 / ~1300     <=110 / <=100
//   hearth (preset)    1.19   ~120   ~250 /  ~300     <=110 / <=100
// Before (live SVG paint, no raster budget): 12 such blobs took 6-12 s per
// switch, plus two mirroring water layers 18-65 s; hearth 27-462 ms.
// See the PR for the raw runs.

const URL_ = process.argv[2] ?? "http://localhost:5423/"

const blob = (x) => ({ type: "blob", x, y: 0.5, rx: 2400, ry: 2400, blur: 300 })
const W = { type: "water", y: 0.3, mirror: 1, ripple: 2 }
const SPECS = {
  // The worst valid specs: each right at the raster budget.
  blobs8: { version: 1, layers: Array.from({ length: 8 }, (_, i) => blob(i / 8)) },
  blobs3_water: { version: 1, layers: [...Array.from({ length: 3 }, (_, i) => blob(i / 3)), { type: "blob", x: 0.5, y: 0.5, rx: 600, ry: 300, blur: 20 }, W] },
  blobs1_water2: { version: 1, layers: [{ type: "blob", x: 0.5, y: 0.5, rx: 600, ry: 300, blur: 100 }, { type: "blob", x: 0.5, y: 0.5, rx: 500, ry: 300, blur: 30 }, W, W] },
  // The other filters and elements, near the budget.
  texture_shadow_water: { version: 1, layers: [{ type: "sky" }, { type: "texture" }, { type: "ridges" }, { type: "shadowed", blur: 60 }, { type: "halftone", step: 10 }, W] },
  aurora_stars_water2: { version: 1, layers: [{ type: "sky" }, { type: "stars", count: 600 }, { type: "aurora", rays: 260 }, W, W] },
  halftone_water2: { version: 1, layers: [{ type: "sky" }, { type: "halftone", step: 18 }, W, W] },
  // Refused: just over the budget, and the reviewer's repro.
  blobs9: { version: 1, layers: Array.from({ length: 9 }, (_, i) => blob(i / 9)) },
  blobs12_water2: { version: 1, layers: [...Array.from({ length: 12 }, (_, i) => blob(i / 12)), W, W] },
  hearth: null,
}

async function main() {
  const { chromium } = require("playwright")
  const browser = await chromium.launch({ executablePath: process.env.CHROME || undefined, args: ["--no-sandbox"] })
  const page = await browser.newPage({ viewport: { width: 1600, height: 1000 }, deviceScaleFactor: 1 })
  const errors = []
  page.on("pageerror", (e) => errors.push(e.message))
  page.on("console", (m) => m.type() === "error" && errors.push(m.text()))
  await page.goto(URL_)
  await page.waitForFunction(() => !!window.lab)
  for (const [name, spec] of Object.entries(SPECS)) {
    const r = await page.evaluate(async (spec) => {
      const L = window.lab
      const frames = () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)))
      const time = async (fn) => {
        const t = performance.now()
        await fn()
        return Math.round(performance.now() - t)
      }
      const urls = () => [...document.querySelectorAll(".pan")].map((el) => el.style.backgroundImage)
      const until = async (ok, ms = 20000) => {
        const t = performance.now()
        while (!ok() && performance.now() - t < ms) await frames()
        return ok()
      }
      L.applyLook("hearth", "a", { fresh: true })
      const scene = spec ?? L.presetScene("hearth").scene
      const v = L.validateWallpaper(scene)
      if (!v.ok) return { refused: v.errors.join("; "), raster: v.raster }
      // One raw raster of the SVG (what the budget models).
      const R = await import("/src/wallpaper/render.ts")
      const P = await import("/src/wallpaper/palette.ts")
      const pal = P.derivePalette({ background: "#14161c", foreground: "#e6e1d6", accent: "#e0a458", polarity: "dark" })
      const img = new Image()
      img.src = R.svgDataUrl(R.renderSpec(v.spec, pal, R.defaultGeometry(1920, 1080)).svg)
      await img.decode()
      const c = document.createElement("canvas")
      c.width = 1920
      c.height = 1080
      const raw = await time(async () => {
        c.getContext("2d").drawImage(img, 0, 0)
        c.getContext("2d").getImageData(0, 0, 1, 1)
      })
      const out = { raster: v.raster, raw }
      for (const mode of ["aspirational", "native"]) {
        L.setFidelity(mode)
        L.scene("workspace", 0)
        await frames()
        // A fresh seed each time, so nothing is cached from the last mode.
        const s = { ...scene, seed: (scene.seed ?? 1) + (mode === "native" ? 7 : 3) }
        // Until the stage shows a bitmap it did not show before: the new scene's.
        const before = new Set(urls())
        // The longest gap between frames while composing: how long the page froze.
        let longest = 0
        let beat = true
        let last = performance.now()
        const tick = (now) => {
          longest = Math.max(longest, Math.round(now - last))
          last = now
          if (beat) requestAnimationFrame(tick)
        }
        requestAnimationFrame(tick)
        const compose = await time(async () => {
          const c = L.composeWallpaper(s)
          if (!c.ok) throw new Error(c.errors?.join("; ") ?? c.error)
          await until(() => urls().some((u) => u.startsWith('url("blob:') && !before.has(u)))
        })
        await new Promise((r) => setTimeout(r, 300))
        beat = false
        const switches = []
        for (const i of [1, 2, 0, 3, 0, 1, 2, 0]) switches.push(await time(async () => (L.scene("workspace", i), await frames())))
        out[mode] = { compose, longest, switches }
      }
      return out
    }, spec)
    console.log(name.padEnd(16), JSON.stringify(r))
  }
  // A reload with the heaviest valid scene saved: until the stage shows its bitmap.
  await page.evaluate((spec) => window.lab.composeWallpaper(spec), SPECS.blobs8)
  await page.waitForTimeout(1500)
  const t = Date.now()
  await page.reload()
  await page.waitForFunction(() => [...document.querySelectorAll(".pan")].some((el) => el.style.backgroundImage.startsWith('url("blob:')), null, { timeout: 30000 })
  console.log("reload blobs8".padEnd(16), JSON.stringify({ toBitmap: Date.now() - t }))
  console.log("page errors:", JSON.stringify(errors))
  await browser.close()
}

main().catch((e) => {
  console.error(e)
  process.exit(1)
})
