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
// Since B-2b, lab.composeWallpaper rasterizes (timed) before it applies a
// scene and the page caches bitmaps in IndexedDB; lab/scripts/raster-fuzz.cjs
// calibrates the cost model against random valid specs. The table below is
// from before that change (cost model of blurs only, LIMITS.raster = 8).
// Recorded 2026-11-28 (4 vCPU container, headless Chrome 1600x1000 at
// deviceScaleFactor 1, software raster), two runs each, after the bitmap
// paint and the raster budget (LIMITS.raster = 8):
//   spec                  raster  raw      compose asp / nat      longest asp / nat   switch max asp / nat
//   blobs8                8.0     531-591  700-733 / 988-1246     550-583 / 650-883   244 / 42
//   blobs3_water          7.69    496-578  572-738 / 1021-1474    500-650 / 617-1050  140 / 83
//   blobs1_water2         7.84    417-460  507-900 / 1017-1313    417-617 / 567-817   92 / 53
//   texture_shadow_water  5.39    268-309  592-894 / 929-1240     317-433 / 350-517   139 / 65
//   aurora_stars_water2   4.19    234-324  386-616 / 673-900      233-317 / 283-417   123 / 64
//   halftone_water2       2.7     156-196  538-552 / 668-840      233-317 / 233-250   179 / 85
//   a look's scene       1.19    67-99    378-482 / 633-680      134-150 / 150       136 / 84
//   reload with blobs8 saved: 1498-2098 ms to the stage showing its bitmap.
// With the WebGL layers, recorded 2026-11-30 (8 vCPU box shared with cargo
// builds, headless Chrome 151, WebGL on SwiftShader; `raw` includes the GL
// draws):
//   spec              raster  raw   compose asp / nat   longest asp / nat   switch max asp / nat
//   blobs8            8.32    605   1063 / 979          599 / 699           67 / 46
//   warp6_ridges      8.16    430   1033 / 965          500 / 450           67 / 48
//   terrain400_sun    7.79    418   881 / 907           433 / 417           56 / 46
//   silk (removed)    6.87    321   959 / 1084          300 / 317           60 / 53
//   a look's scene   2.98    59    400 / 369           93 / 99             74 / 40
// Before (live SVG paint, no raster budget), the reviewer's runs: twelve
// such blobs took 6-12 s per switch, plus two mirroring water layers 18-65 s
// per switch and a 7.9 s reload; a shipped look's scene 27-462 ms per switch.
// (The looks and test scenes these rows measured have since been removed:
// skyline_scene stands in for a typical scene now, warp_scene for silk.)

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
  // A typical CPU scene: a skyline on the water under stars and a glow.
  skyline_scene: { version: 1, layers: [{ type: "sky" }, { type: "stars", top: "bar", bottom: 0.5 }, { type: "glow", x: "focus", y: "horizon" }, { type: "skyline", x: "focus", base: "horizon" }, { type: "water", y: "horizon" }] },
  // WebGL layers (WebGL on SwiftShader on a box with no GPU): the heaviest
  // of each near the budget, and a typical shader scene. `raw` adds the GL draws.
  warp6_ridges: { version: 1, layers: [{ type: "sky" }, { type: "shader", program: "warp", octaves: 6 }, { type: "ridges" }] },
  terrain400_sun: { version: 1, layers: [{ type: "sky" }, { type: "sun" }, { type: "terrain3d", detail: 400, octaves: 8, ridged: 1 }] },
  warp_scene: { version: 1, layers: [{ type: "sky" }, { type: "shader", program: "warp", bottom: "horizon", feather: 160 }, { type: "sun", x: "focus", y: 0.5, r: 120 }, { type: "ridges", count: 3 }] },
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
      L.applyLook("afterglow", "a", { fresh: true })
      const scene = typeof spec === "string" ? L.presetScene(spec).scene : spec
      const v = L.validateWallpaper(scene)
      if (!v.ok) return { refused: v.errors.join("; "), raster: v.raster }
      // One raw raster of the SVG (what the budget models), after its GL
      // layers' draws (timed too, each after its program compiled once).
      const R = await import("/src/wallpaper/render.ts")
      const P = await import("/src/wallpaper/palette.ts")
      const G = await import("/src/wallpaper/gl/draw.ts")
      const J = await import("/src/wallpaper/gl/jobs.ts")
      const pal = P.derivePalette({ background: "#14161c", foreground: "#e6e1d6", accent: "#e0a458", polarity: "dark" })
      const geo = R.defaultGeometry(1920, 1080)
      let rendered = R.renderSpec(v.spec, pal, geo)
      let glMs = 0
      if (rendered.gl.jobs.length) {
        const bitmaps = new Map()
        for (const job of rendered.gl.jobs) {
          // drawJob: a G-buffer's terrain ID job draws apart, losslessly.
          const d = await G.drawJob(job)
          glMs += d.ms
          bitmaps.set(J.jobKey(job), d.url)
        }
        rendered = R.renderSpec(v.spec, pal, geo, undefined, undefined, (job) => bitmaps.get(J.jobKey(job)) ?? null)
      }
      const img = new Image()
      img.src = R.svgDataUrl(rendered.svg)
      await img.decode()
      const c = document.createElement("canvas")
      c.width = 1920
      c.height = 1080
      const raw =
        Math.round(glMs) +
        (await time(async () => {
          c.getContext("2d").drawImage(img, 0, 0)
          c.getContext("2d").getImageData(0, 0, 1, 1)
        }))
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
          const c = await L.composeWallpaper(s)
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
  await page.evaluate(async (spec) => await window.lab.composeWallpaper(spec), SPECS.blobs8)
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
