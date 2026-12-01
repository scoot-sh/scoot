#!/usr/bin/env node
// Check that scenes bake to the same bytes every time, those with WebGL
// layers (shader, terrain3d), filter layers (duotone, pixelate, outline) or
// a style chain above all: each scene under each look is rendered twice in
// one browser and once more in a fresh one, and compared at three points:
// each GL layer's raw RGBA (a 64-bit hash), its encoded bitmap (SHA-256),
// and the final WebP (SHA-256), which includes the style chain's output.
// Not run in CI (it needs a browser); run it after touching
// src/wallpaper/gl/, src/wallpaper/chain/, src/wallpaper/filters.ts or the
// scenes, and before re-baking a shipped WebP.
//
//   NODE_PATH=/path/to/node_modules node scripts/gl-determinism.cjs [scene ...] [--looks afterglow,linen] [--size 1920x1080] [--styles]
//
// --styles  also checks each scene with a style chain of the test-only
//           fixture stages (tests/chain/fixture-stages.ts: merged point-wise
//           stages, a two-pass box blur, a half-scale round trip, a region,
//           seeded noise) appended, as `<scene> +chain`, and with a chain
//           that reads the G-buffer (an outline from it and a layer scope),
//           as `<scene> +ids`, whose resolved ID raster is hashed too. No
//           shipped stage exists yet; this proves the runner itself is
//           deterministic.
//
// Scenes default to every library scene (src/scenes/*.scene.json); a name
// that is a look (../looks/<name>) checks that look's own scene. The browser
// is the bake's (scripts/bake.cjs): WebGL on SwiftShader, the 2D canvas on
// the CPU. CHROME names a Chromium binary if Playwright's own is not
// installed. Exits 1 on any difference.

const crypto = require("node:crypto")
const fs = require("node:fs")
const path = require("node:path")
const { glBundle, launch, paletteOf, rasterize } = require("./bake.cjs")

const FIXTURE_PAGE = path.join(__dirname, "..", "tests", "chain", "fixture-page.ts")
// The chain --styles appends: every fixture kind, in class order, noise
// included (so the spec's grain goes to 0). A scene it would put over the
// raster budget gets the point-wise part only.
const CHAIN = [
  { type: "tint", color: "accent", strength: 0.25 },
  { type: "invert", amount: 1, mix: 0.15, region: { top: "bar", bottom: "horizon", feather: 40 } },
  { type: "boxblur", radius: 2 },
  { type: "halfsoft", mix: 0.5 },
  { type: "posterize", levels: 12 },
  { type: "speckle", amount: 0.06 },
]
const CHAIN_CHEAP = CHAIN.filter((s) => s.type !== "boxblur" && s.type !== "halfsoft")
// The chain --styles also appends as `<scene> +ids`: stages that read the
// G-buffer (an outline from it, a scope), so the ID raster (terrain3d's ID
// bitmap included) is hashed too.
const CHAIN_IDS = [
  { type: "tint", color: "accent", strength: 0.3, exceptLayers: "solid" },
  { type: "idedge", width: 1.5 },
]

const LOOKS = path.join(__dirname, "..", "..", "looks")
const SCENES = path.join(__dirname, "..", "src", "scenes")
const sha = (buf) => crypto.createHash("sha256").update(buf).digest("hex").slice(0, 16)

async function main() {
  const args = process.argv.slice(2)
  const valueOf = (flag) => {
    const i = args.indexOf(flag)
    return i >= 0 ? args[i + 1] : null
  }
  const looks = (valueOf("--looks") ?? "afterglow,linen").split(",").filter(Boolean)
  const [w, h] = (valueOf("--size") ?? "1920x1080").split("x").map(Number)
  const styles = args.includes("--styles")
  const flagValues = new Set(["--looks", "--size"].map(valueOf).filter(Boolean))
  const names = args.filter((a) => !a.startsWith("--") && !flagValues.has(a))
  const library = fs.readdirSync(SCENES).filter((f) => f.endsWith(".scene.json")).map((f) => f.replace(/\.scene\.json$/, ""))
  const scenes = names.length ? names : library
  const { parse } = require("smol-toml")
  const { validateSpec } = await import("../src/wallpaper/spec.ts")
  const { renderSpec, defaultGeometry } = await import("../src/wallpaper/render.ts")
  const { derivePalette } = await import("../src/wallpaper/palette.ts")
  const { jobKey } = await import("../src/wallpaper/gl/jobs.ts")
  if (styles) (await import("../tests/chain/fixture-stages.ts")).registerFixtureStages()
  const bundle = await glBundle(styles ? FIXTURE_PAGE : undefined)
  const SUFFIX = " +chain"
  const IDS = " +ids"
  const specOf = (name) => {
    const suffix = name.endsWith(SUFFIX) ? SUFFIX : name.endsWith(IDS) ? IDS : ""
    const base = name.slice(0, name.length - suffix.length)
    const file = library.includes(base) ? path.join(SCENES, `${base}.scene.json`) : path.join(LOOKS, base, "wallpaper.scene.json")
    const raw = JSON.parse(fs.readFileSync(file, "utf8"))
    let v = validateSpec(raw)
    if (v.spec && suffix === SUFFIX) {
      v = validateSpec({ ...raw, grain: 0, style: CHAIN })
      if (!v.spec) v = validateSpec({ ...raw, grain: 0, style: CHAIN_CHEAP })
      if (!v.spec) return null
    }
    if (v.spec && suffix === IDS) {
      v = validateSpec({ ...raw, grain: 0, style: CHAIN_IDS })
      if (!v.spec) return null
    }
    if (!v.spec) throw new Error(`${name}: ${v.errors.join("; ")}`)
    return v.spec
  }
  if (styles)
    for (const s of [...scenes]) {
      // A scene already at the raster budget has no room for a chain.
      if (specOf(s + SUFFIX)) scenes.push(s + SUFFIX)
      else console.log(`skipped  ${s}${SUFFIX}: the scene leaves no room in the raster budget for even the point-wise chain`)
      if (specOf(s + IDS)) scenes.push(s + IDS)
      else console.log(`skipped  ${s}${IDS}: the scene leaves no room in the raster budget for the G-buffer`)
    }
  const paletteFor = (look) => paletteOf(derivePalette, parse(fs.readFileSync(path.join(LOOKS, look, "look.toml"), "utf8")))

  // One pass: every scene under every look, in one browser.
  const pass = async (page) => {
    const out = new Map()
    for (const scene of scenes)
      for (const look of looks) {
        const spec = specOf(scene)
        const palette = paletteFor(look)
        const geo = defaultGeometry(1920, 1080)
        const first = renderSpec(spec, palette, geo, { w, h })
        const layers = []
        const bitmaps = new Map()
        for (const job of first.gl.jobs) {
          const r = await page.evaluate(async (j) => {
            // Two 32-bit FNV-1a hashes over the RGBA words, from different seeds
            // (crypto.subtle needs a secure context, which about:blank is not).
            const px = new Uint32Array(window.scootGl.jobPixels(j).buffer)
            let a = 0x811c9dc5
            let b = 0x01000193
            for (let i = 0; i < px.length; i++) {
              a = Math.imul(a ^ px[i], 0x01000193) >>> 0
              b = Math.imul(b ^ px[i] ^ i, 0x5bd1e995) >>> 0
            }
            const { url } = await window.scootGl.drawJob(j)
            return { pixels: a.toString(16).padStart(8, "0") + b.toString(16).padStart(8, "0"), url }
          }, job)
          bitmaps.set(jobKey(job), r.url)
          layers.push({ kind: job.id ? `${job.kind} ID` : job.kind, pixels: r.pixels, bitmap: sha(r.url) })
        }
        const r = renderSpec(spec, palette, geo, { w, h }, undefined, (job) => bitmaps.get(jobKey(job)) ?? null)
        if (r.errors.length || r.gl.pending.length) throw new Error(`${scene} under ${look}: ${r.errors.join("; ") || "pending GL layers"}`)
        const chain = r.style ? r.style.stages.map((s) => s.type).join(",") : null
        // The G-buffer as the chain reads it: the ID-mode SVG drawn and resolved.
        const ids = r.style?.gbuffer
          ? await page.evaluate(
              async ({ job, w, h }) => {
                const px = window.scootGl.idPixels(await window.scootGl.idImage(job), w, h, job)
                const u = new Uint32Array(px.buffer, px.byteOffset, px.byteLength >> 2)
                let a = 0x811c9dc5
                let b = 0x01000193
                for (let i = 0; i < u.length; i++) {
                  a = Math.imul(a ^ u[i], 0x01000193) >>> 0
                  b = Math.imul(b ^ u[i] ^ i, 0x5bd1e995) >>> 0
                }
                return a.toString(16).padStart(8, "0") + b.toString(16).padStart(8, "0")
              },
              { job: r.style, w, h },
            )
          : null
        out.set(`${scene} @ ${look}`, { layers, chain, ids, webp: sha(await rasterize(page, r.svg, w, h, r.grain, undefined, r.style)) })
      }
    return out
  }
  const run = async (times) => {
    const browser = await launch()
    try {
      const page = await browser.newPage()
      await page.addScriptTag({ content: bundle })
      const results = []
      for (let i = 0; i < times; i++) results.push(await pass(page))
      return results
    } finally {
      await browser.close()
    }
  }
  const [a, b] = await run(2)
  const [c] = await run(1)
  let bad = 0
  for (const [key, ra] of a) {
    const same = [b.get(key), c.get(key)].every((r) => JSON.stringify(r) === JSON.stringify(ra))
    if (!same) bad++
    const gl = (ra.layers.map((l) => `${l.kind} rgba ${l.pixels} bitmap ${l.bitmap}`).join(", ") || "no GL layers") + (ra.chain ? `; chain ${ra.chain}` : "") + (ra.ids ? `; ids ${ra.ids}` : "")
    console.log(`${same ? "same" : "DIFFERENT"}  ${key} (${w}x${h}): ${gl}; webp ${ra.webp}`)
    if (!same) console.log(`  same browser: ${JSON.stringify(b.get(key))}\n  fresh browser: ${JSON.stringify(c.get(key))}`)
  }
  console.log(bad ? `\nFAIL: ${bad} of ${a.size} differ` : `\nok: ${a.size} scene/look pairs, byte-identical across 3 renders (2 in one browser, 1 in a fresh one)`)
  process.exit(bad ? 1 : 0)
}

main().catch((e) => {
  console.error(e)
  process.exit(1)
})
