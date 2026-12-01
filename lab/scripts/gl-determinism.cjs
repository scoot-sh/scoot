#!/usr/bin/env node
// Check that scenes bake to the same bytes every time, those with WebGL
// layers (shader, terrain3d, scene3d) or filter layers (duotone, pixelate, outline)
// above all: each scene under each look is rendered twice in one
// browser and once more in a fresh one, and compared at three points: each
// GL layer's raw RGBA (a 64-bit hash), its encoded bitmap (SHA-256), and the
// final WebP (SHA-256).
// CI's GL determinism job (lab-gl) runs it with the pinned Chromium
// (nixpkgs', from the flake) whenever the wallpaper renderer, the scenes or
// the bake scripts change; run it yourself after touching src/wallpaper/gl/,
// src/wallpaper/filters.ts or the scenes, and before re-baking a shipped WebP.
//
//   CHROME=/path/to/chromium node scripts/gl-determinism.cjs [scene ...] [--looks afterglow,linen] [--size 1920x1080] [--max-ms N] [--max-mb N]
//
// --max-ms and --max-mb bound each render as wallpapers.cjs does: one past N
// ms kills the browser and fails the run, naming it; one whose buffers are
// estimated over N MB is refused before it draws.
//
// Scenes default to every library scene (src/scenes/*.scene.json); a name
// that is a look (../looks/<name>) checks that look's own scene. The browser
// is the bake's (scripts/bake.cjs): WebGL on SwiftShader (refused otherwise,
// before any GL job), the 2D canvas on the CPU. CHROME names a Chromium
// binary if Playwright's own is not installed. Exits 1 on any difference.

const crypto = require("node:crypto")
const fs = require("node:fs")
const path = require("node:path")
const { bakeLimits, closeBrowser, drawHashed, estimateBytes, glBundle, open, paletteOf, rasterize, withDeadline } = require("./bake.cjs")

const LOOKS = path.join(__dirname, "..", "..", "looks")
const SCENES = path.join(__dirname, "..", "src", "scenes")
const sha = (buf) => crypto.createHash("sha256").update(buf).digest("hex").slice(0, 16)

async function main() {
  const { maxMs, maxMb, rest: args } = bakeLimits(process.argv.slice(2))
  const valueOf = (flag) => {
    const i = args.indexOf(flag)
    return i >= 0 ? args[i + 1] : null
  }
  const looks = (valueOf("--looks") ?? "afterglow,linen").split(",").filter(Boolean)
  const [w, h] = (valueOf("--size") ?? "1920x1080").split("x").map(Number)
  const flagValues = new Set(["--looks", "--size"].map(valueOf).filter(Boolean))
  const names = args.filter((a) => !a.startsWith("--") && !flagValues.has(a))
  const library = fs.readdirSync(SCENES).filter((f) => f.endsWith(".scene.json")).map((f) => f.replace(/\.scene\.json$/, ""))
  const scenes = names.length ? names : library
  const { parse } = require("smol-toml")
  const { validateSpec } = await import("../src/wallpaper/spec.ts")
  const { renderSpec, defaultGeometry } = await import("../src/wallpaper/render.ts")
  const { derivePalette } = await import("../src/wallpaper/palette.ts")
  const { jobKey } = await import("../src/wallpaper/gl/jobs.ts")
  const bundle = await glBundle()
  const specOf = (name) => {
    const file = library.includes(name) ? path.join(SCENES, `${name}.scene.json`) : path.join(LOOKS, name, "wallpaper.scene.json")
    const v = validateSpec(fs.readFileSync(file, "utf8"))
    if (!v.spec) throw new Error(`${name}: ${v.errors.join("; ")}`)
    return v.spec
  }
  const paletteFor = (look) => paletteOf(derivePalette, parse(fs.readFileSync(path.join(LOOKS, look, "look.toml"), "utf8")))

  // One render of a scene under a look in `page`, bounded (bake.cjs): its GL layers' hashes and its WebP's.
  const renderOne = async (page, scene, look) => {
    const spec = specOf(scene)
    const palette = paletteFor(look)
    const geo = defaultGeometry(1920, 1080)
    const first = renderSpec(spec, palette, geo, { w, h })
    const mb = estimateBytes(w, h, first.gl.jobs) / 1e6
    if (mb > maxMb) throw new Error(`${scene} under ${look}: its buffers at ${w}x${h} come to about ${Math.round(mb)} MB, over --max-mb ${maxMb}: refusing to bake`)
    const layers = []
    const bitmaps = new Map()
    for (const job of first.gl.jobs) {
      const r = await drawHashed(page, job)
      bitmaps.set(jobKey(job), r.url)
      layers.push({ kind: job.kind, pixels: r.rgba, bitmap: sha(r.url) })
    }
    const r = renderSpec(spec, palette, geo, { w, h }, undefined, (job) => bitmaps.get(jobKey(job)) ?? null)
    if (r.errors.length || r.gl.pending.length) throw new Error(`${scene} under ${look}: ${r.errors.join("; ") || "pending GL layers"}`)
    return { layers, webp: sha(await rasterize(page, r.svg, w, h, r.grain)) }
  }
  // One pass: every scene under every look, in one browser.
  const pass = async (browser, page) => {
    const out = new Map()
    for (const scene of scenes)
      for (const look of looks) out.set(`${scene} @ ${look}`, await withDeadline(browser, `${scene} under ${look} at ${w}x${h}`, maxMs, () => renderOne(page, scene, look)))
    return out
  }
  let fingerprint = null
  const run = async (times) => {
    // Refuses a browser without WebGL2 on SwiftShader before any GL job draws.
    const { browser, page, toolchain } = await open()
    fingerprint ??= toolchain
    try {
      await page.addScriptTag({ content: bundle })
      const results = []
      for (let i = 0; i < times; i++) results.push(await pass(browser, page))
      return results
    } finally {
      await closeBrowser(browser)
    }
  }
  const t0 = Date.now()
  const [a, b] = await run(2)
  const [c] = await run(1)
  const f = fingerprint
  console.log(`toolchain: Chromium ${f.chromium}, ${f.renderer}, CPU ${f.cpu ? f.cpu.relevant.join(" ") : "unknown"} (all flags ${f.cpu ? f.cpu.all : "unknown"})`)
  let bad = 0
  for (const [key, ra] of a) {
    const same = [b.get(key), c.get(key)].every((r) => JSON.stringify(r) === JSON.stringify(ra))
    if (!same) bad++
    const gl = ra.layers.map((l) => `${l.kind} rgba ${l.pixels} bitmap ${l.bitmap}`).join(", ") || "no GL layers"
    console.log(`${same ? "same" : "DIFFERENT"}  ${key} (${w}x${h}): ${gl}; webp ${ra.webp}`)
    if (!same) console.log(`  same browser: ${JSON.stringify(b.get(key))}\n  fresh browser: ${JSON.stringify(c.get(key))}`)
  }
  console.log(bad ? `\nFAIL: ${bad} of ${a.size} differ` : `\nok: ${a.size} scene/look pairs, byte-identical across 3 renders (2 in one browser, 1 in a fresh one), ${((Date.now() - t0) / 1000).toFixed(1)} s`)
  process.exit(bad ? 1 : 0)
}

main().catch((e) => {
  console.error(e)
  process.exit(1)
})
