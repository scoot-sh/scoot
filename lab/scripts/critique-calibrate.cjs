#!/usr/bin/env node
// Calibrate and time the critique loop's image metrics, in a real page.
// Not run in CI: it needs a browser and its timings are machine-specific.
//
//   pnpm --dir lab exec vite --port 5423 &   # the dev server
//   NODE_PATH=/path/to/node_modules node lab/scripts/critique-calibrate.cjs [URL] [OUTDIR]
//
// URL defaults to http://localhost:5423/. CHROME names a Chromium binary if
// Playwright's own is not installed. It prints, as tab-separated rows:
//
//   - each shipped look as it is (its photo), then each of the small
//     calibration scenes below composed under
//     afterglow and under linen (native mode): the metrics lab.critique()
//     reports in wallpaper.image (the worst busyness of the one-window and
//     two-columns layouts, the focal share, each subject's thumbnail
//     ratio, the banding run and grain, the palette drift) and the advisory
//     issues they raise, to check src/critique/score.ts's ADVISORY limits
//     against;
//   - lab.critique() wall time (median of 5 after a warm-up) and the metric
//     pass alone (measure() on the 480 px pixels, median of 20);
//   - lab.sweep() over 8 seeds at 480 px of OWN.afterglow (with and
//     without the PNGs) and of the terrain calibration scene (GL);
//   - each look's response sizes: its preview's two images at 480 and 640
//     px, and how many of 8 sweep previews fit under the response cap.
//
// With OUTDIR it also writes lab.preview() for afterglow and linen and a
// contact sheet of the terrain sweep's previews there.

const fs = require("node:fs")
const path = require("node:path")

const URL_ = process.argv[2] ?? "http://localhost:5423/"
const OUT = process.argv[3] ?? null
const LOOKS = ["afterglow", "linen"]
// The lab ships no scene library and the shipped looks wear photos: small
// hand-written scenes, one per thing the metrics judge, are handed to the
// page. Not art: inputs for the metrics.
const LIBRARY = {
  // A subject on a calm field (focal share, thumbnail read).
  flat: { version: 1, layers: [{ type: "fill", color: "blue" }, { type: "fill", color: "ground", top: "horizon" }, { type: "emblem", kind: "planet", x: "focus", y: 0.45, size: 110 }] },
  // A sun over ranges in a smooth sky (banding).
  ridges: { version: 1, grain: 0, layers: [{ type: "sky" }, { type: "sun", x: "focus", y: 0.5, r: 120 }, { type: "ridges", count: 3 }] },
  // A dithered pixel field (busyness).
  pixel: { version: 1, layers: [{ type: "sky" }, { type: "sun", x: "focus", y: 0.5, r: 100 }, { type: "ridges", count: 2 }, { type: "pixelate", cell: 8, dither: 1 }] },
  // A lit skyline on water (busyness under the windows, thumbnail).
  skyline: { version: 1, layers: [{ type: "sky" }, { type: "stars", top: "bar", bottom: 0.5 }, { type: "skyline", x: "focus", base: "horizon" }, { type: "water", y: "horizon" }] },
  // Colors pinned away from the look (palette drift).
  pinned: { version: 1, pin: { "sky-top": "#00ff00", horizon: "#004400" }, layers: [{ type: "sky" }, { type: "sun", x: "focus", y: 0.5, r: 120 }] },
  // WebGL: a shader field, and a terrain at a lit hour.
  warp: { version: 1, layers: [{ type: "sky" }, { type: "shader", program: "warp", bottom: "horizon", feather: 160 }, { type: "sun", x: "focus", y: 0.5, r: 120 }] },
  terrain: { version: 1, layers: [{ type: "sky" }, { type: "sun", x: "focus", y: 0.5, r: 90 }, { type: "terrain3d", hour: "golden" }] },
}
/** A scene of each look's own, for the sweep and the response sizes. */
const OWN = {
  afterglow: { version: 1, layers: [{ type: "sky" }, { type: "rings", x: "focus", y: 0.47, r: 220, count: 5 }, { type: "sun", x: "focus", y: 0.47, r: 180, bands: 5 }, { type: "waves", top: 0.7, bottom: 0.95 }] },
  linen: { version: 1, layers: [{ type: "sky" }, { type: "sun", x: "focus", y: 0.4, r: 150 }, { type: "ridges", count: 3 }, { type: "building", kind: "house", x: "focus", on: "land", line: 1 }] },
}

async function main() {
  const { chromium } = require("playwright")
  const browser = await chromium.launch({ executablePath: process.env.CHROME || undefined, args: ["--no-sandbox", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"] })
  const page = await browser.newPage({ viewport: { width: 1600, height: 1000 }, deviceScaleFactor: 1 })
  const errors = []
  page.on("pageerror", (e) => errors.push(e.message))
  await page.goto(URL_)
  await page.waitForFunction(() => !!window.lab)
  const rows = await page.evaluate(async ({ LOOKS, LIBRARY }) => {
    const L = window.lab
    const scenes = Object.keys(LIBRARY)
    const cases = [...LOOKS.map((look) => ({ look, scene: null })), ...scenes.flatMap((scene) => ["afterglow", "linen"].map((look) => ({ look, scene })))]
    const out = []
    for (const c of cases) {
      L.applyLook(c.look, "a", { fresh: true })
      L.setFidelity("native")
      if (c.scene) {
        const r = await L.composeWallpaper(LIBRARY[c.scene])
        if (!r.ok) {
          out.push({ ...c, error: r.error })
          continue
        }
      }
      const r = await L.critique()
      if (!r.ok || !r.wallpaper.image) {
        out.push({ ...c, error: r.error ?? r.wallpaper?.bar?.note ?? "no image metrics" })
        continue
      }
      const m = r.wallpaper.image
      const busy = Math.max(...m.busy.map((b) => b.sobel ?? 0))
      out.push({
        ...c,
        busy,
        focal: m.focal.share,
        thumb: m.thumbnail.map((t) => `${t.type} ${t.ratio}`).join(", ") || null,
        band: m.banding.run,
        grain: m.banding.grain,
        drift: m.palette.drift,
        issues: r.issues.filter((i) => /busy under the windows|draw the eye|thumbnail size|banding risk|drifts from/.test(i)),
      })
    }
    return out
  }, { LOOKS, LIBRARY })
  console.log(["look", "scene", "busy", "focal", "thumb", "band", "grain", "drift", "issues"].join("\t"))
  for (const r of rows) console.log(r.error ? `${r.look}\t${r.scene ?? "(own)"}\tERROR ${r.error}` : [r.look, r.scene ?? "(own)", r.busy, r.focal, r.thumb, r.band, r.grain, r.drift, r.issues.join(" | ") || "-"].join("\t"))

  const timing = await page.evaluate(async ({ LIBRARY, OWN }) => {
    const L = window.lab
    const S = await import("/src/critique/score.ts")
    const P = await import("/src/critique/picture.ts")
    const median = (xs) => xs.slice().sort((a, b) => a - b)[Math.floor(xs.length / 2)]
    const time = async (fn) => {
      const t = performance.now()
      await fn()
      return performance.now() - t
    }
    const res = {}
    for (const [label, look, scene] of [["afterglow", "afterglow", null], ["afterglow + warp (GL)", "afterglow", "warp"]]) {
      L.applyLook(look, "a", { fresh: true })
      L.setFidelity("native")
      // The look wears a photo: give it its own scene (the metric pass below reads the slot's scene).
      await L.composeWallpaper(scene ? LIBRARY[scene] : OWN[look])
      await L.critique()
      const runs = []
      for (let i = 0; i < 5; i++) runs.push(await time(() => L.critique()))
      // The metric pass alone, on the pixels the critique reads.
      const t = (await import("/src/design.ts")).target("a")
      const th = (await import("/src/scene/theme.ts")).buildTheme(t.look, t.desktop, t.basePreset, "native")
      const stage = P.stageOf(th)
      const shot = await P.shoot(th, { kind: "scene", spec: t.look.lab["wallpaper-scene"] }, 480, 270, stage, { pixels: true, images: false, windows: [] })
      const frame = P.frameOf(th, shot.rendered, t.look.lab["wallpaper-scene"], stage)
      const px = { data: shot.pixels.data, w: shot.pixels.width, h: shot.pixels.height }
      S.measure(px, frame)
      const m = []
      for (let i = 0; i < 20; i++) m.push(await time(() => S.measure(px, frame)))
      res[label] = { critique: Math.round(median(runs)), critiqueRuns: runs.map(Math.round), measure: Number(median(m).toFixed(1)) }
    }
    return res
  }, { LIBRARY, OWN })
  console.log("\ncritique timing (ms): median of 5 after a warm-up; measure(): median of 20")
  for (const [k, v] of Object.entries(timing)) console.log(`${k}\tcritique ${v.critique} (${v.critiqueRuns.join(", ")})\tmeasure ${v.measure}`)

  const sweep = await page.evaluate(async ({ LIBRARY, OWN }) => {
    const L = window.lab
    L.applyLook("afterglow", "a", { fresh: true })
    L.setFidelity("native")
    const spec = OWN.afterglow
    const seeds = [1, 2, 3, 4, 5, 6, 7, 8]
    const t0 = performance.now()
    const a = await L.sweep({ spec, seeds })
    const withImages = performance.now() - t0
    const t1 = performance.now()
    const b = await L.sweep({ spec, seeds: seeds.map((s) => s + 100), images: false })
    const without = performance.now() - t1
    const terrain = LIBRARY.terrain
    const t2 = performance.now()
    const g = await L.sweep({ spec: terrain, seeds })
    const gl = performance.now() - t2
    return {
      withImages: Math.round(withImages),
      without: Math.round(without),
      gl: Math.round(gl),
      perVariant: a.ok ? a.variants.map((v) => v.ms) : a.error,
      glPerVariant: g.ok ? g.variants.map((v) => v.ms ?? v.error) : g.error,
      bytes: a.ok ? a.variants.map((v) => (v.preview ? Math.round((v.preview.length * 3) / 4) : 0)) : [],
      issues: a.ok ? a.variants.map((v) => v.issues.length) : [],
      dropped: [a.ok ? a.previews?.dropped ?? [] : a.error, g.ok ? g.previews?.dropped ?? [] : g.error],
      // The contact sheet: two sweeps of four, so no preview is dropped by the response cap.
      previews: await (async () => {
        const halves = [await L.sweep({ spec: terrain, seeds: seeds.slice(0, 4) }), await L.sweep({ spec: terrain, seeds: seeds.slice(4) })]
        return halves.flatMap((h) => (h.ok ? h.variants.map((v) => v.preview) : []))
      })(),
      okB: b.ok,
    }
  }, { LIBRARY, OWN })
  console.log(`\nsweep, afterglow's scene, 8 seeds at 480 px: ${sweep.withImages} ms with previews, ${sweep.without} ms without; terrain (GL) 8 seeds with previews ${sweep.gl} ms`)
  console.log(`per variant ms: ${JSON.stringify(sweep.perVariant)}; terrain: ${JSON.stringify(sweep.glPerVariant)}; preview bytes: ${JSON.stringify(sweep.bytes)}; issues per variant: ${JSON.stringify(sweep.issues)}; previews dropped by the response cap (afterglow, terrain): ${JSON.stringify(sweep.dropped)}`)

  // Response sizes: each look's preview at 480 and 640 px (both images, in
  // base64 characters), and how many of 8 sweep previews of its own scene
  // fit under the response cap.
  const sizes = await page.evaluate(async ({ LOOKS, OWN }) => {
    const L = window.lab
    const out = []
    for (const look of LOOKS) {
      L.applyLook(look, "a", { fresh: true })
      L.setFidelity("native")
      const row = { look }
      for (const width of [480, 640]) {
        const p = await L.preview({ width })
        row[`preview${width}`] = p.ok ? p.desktop.length + (p.wallpaper?.length ?? 0) + (p.wallpaper === null ? " (wallpaper dropped)" : "") : p.error
        const s = await L.sweep({ spec: OWN[look], seeds: [1, 2, 3, 4, 5, 6, 7, 8], width })
        row[`kept${width}`] = s.ok ? s.variants.filter((v) => v.preview).length : s.error
      }
      out.push(row)
    }
    return out
  }, { LOOKS, OWN })
  console.log("\nresponse sizes: preview = both images' base64 characters; kept = sweep previews of 8 kept under the cap")
  console.log(["look", "preview480", "preview640", "kept480", "kept640"].join("\t"))
  for (const r of sizes) console.log([r.look, r.preview480, r.preview640, r.kept480, r.kept640].join("\t"))

  if (OUT) {
    fs.mkdirSync(OUT, { recursive: true })
    for (const look of ["afterglow", "linen"]) {
      const p = await page.evaluate(async (look) => {
        window.lab.applyLook(look, "a", { fresh: true })
        window.lab.setFidelity("native")
        return window.lab.preview({ width: 480 })
      }, look)
      if (!p.ok) {
        console.log(`preview ${look}: ${p.error}`)
        continue
      }
      fs.writeFileSync(path.join(OUT, `preview-${look}-desktop.png`), Buffer.from(p.desktop, "base64"))
      fs.writeFileSync(path.join(OUT, `preview-${look}-wallpaper.png`), Buffer.from(p.wallpaper, "base64"))
      console.log(`preview ${look}: ${p.width}x${p.height}, desktop ${p.bytes.desktop} B, wallpaper ${p.bytes.wallpaper} B`)
    }
    // The sweep's previews as a 4 x 2 contact sheet, each labelled with its seed.
    const sheet = await page.evaluate(async (previews) => {
      const imgs = await Promise.all(
        previews.map(async (b64) => {
          const img = new Image()
          img.src = `data:image/png;base64,${b64}`
          await img.decode()
          return img
        }),
      )
      const w = imgs[0].width
      const h = imgs[0].height
      const pad = 8
      const label = 18
      const c = document.createElement("canvas")
      c.width = 4 * w + 5 * pad
      c.height = 2 * (h + label) + 3 * pad
      const ctx = c.getContext("2d")
      ctx.fillStyle = "#202020"
      ctx.fillRect(0, 0, c.width, c.height)
      ctx.font = "13px sans-serif"
      imgs.forEach((img, i) => {
        const x = pad + (i % 4) * (w + pad)
        const y = pad + Math.floor(i / 4) * (h + label + pad)
        ctx.fillStyle = "#e0e0e0"
        ctx.fillText(`seed ${i + 1}`, x, y + 13)
        ctx.drawImage(img, x, y + label)
      })
      return c.toDataURL("image/png").split(",")[1]
    }, sweep.previews)
    fs.writeFileSync(path.join(OUT, "sweep-afterglow-terrain-seeds-1-8.png"), Buffer.from(sheet, "base64"))
    console.log(`wrote ${OUT}`)
  }
  if (errors.length) console.log(`page errors: ${errors.join(" | ")}`)
  await browser.close()
}

main().catch((e) => {
  console.error(e)
  process.exit(1)
})
