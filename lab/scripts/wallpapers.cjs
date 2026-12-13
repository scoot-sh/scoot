#!/usr/bin/env node
// Rasterize the shipped looks' wallpapers from their scene specs.
//
// Every wallpaper is a scene spec (looks/<name>/wallpaper.scene.json):
// layers of primitives from the generator in src/wallpaper/, colored by
// palette roles derived from the look. This script renders each spec to SVG
// with that same generator (Node runs the TypeScript directly), then
// rasterizes it in headless Chromium into the WebP scoot loads
// (`wallpaper.image`), adding the spec's grain as triangular noise (which is
// also the dither that stops soft gradients banding).
//
//   NODE_PATH=/path/to/node_modules node scripts/wallpapers.cjs [name ...] [--svg] [--sizes DIR]
//
// --svg     also write wallpaper.svg beside the WebP, for inspection (a GL
//           layer the bake composites straight onto the canvas is an image
//           whose href is a scoot-gl: placeholder there).
//
// A scene's variants (its `variants`, but a season one, which only the lab
// shows) are baked too, at the shipped size: wallpaper.<variant>.webp and
// wallpaper.<variant>.bake.json beside the base, which look.toml's
// [wallpaper.variant.<variant>] names.
// A scene whose outputs.aspects lists more than 16:9 is baked at each
// other aspect too (src/wallpaper/aspects.ts bakeSize: 2560x1600, 3440x1440,
// 1440x2560), the base and each variant: wallpaper.21x9.webp,
// wallpaper.night.21x9.webp, each with its manifest, which look.toml's
// [wallpaper] aspects names and scootbg picks per output by shape.
// The shipped file is looks/<name>/wallpaper.webp at 2560x1440: sharp on a
// 1440p or 1600p panel, scaled down cleanly for 1080p, and a third of the
// 4K file's size.
//
// --sizes   also render 1080p and 4K WebPs into DIR and print every size.
//
// --max-ms N  kill the browser and fail when one job (a scene at one size)
//           takes longer than N ms (default: bake.cjs MAX_MS).
// --max-mb N  refuse a scene whose buffers at a size are estimated over N MB
//           (default: bake.cjs MAX_MB, which every valid scene passes up to
//           4K). Any other --max-* flag is refused with both defaults.
//
// --scenes DIR  instead bake every library scene (tests/fixtures/scenes/library/*.scene.json) under
//           each look in --looks (default afterglow,linen) to DIR/<scene>-<look>.webp
//           at the shipped size; nothing under ../looks changes.
//
// A scene with a shader, terrain3d or scene3d layer draws those layers with WebGL2 in
// the same page (the GL renderer, src/wallpaper/gl/draw.ts, bundled by vite
// in memory), forced onto SwiftShader so the bytes do not depend on a GPU,
// then embeds each bitmap in the SVG before rasterizing it.
//
// Every WebP it writes gets a manifest beside it (wallpaper.bake.json, or
// <scene>-<look>.bake.json under --scenes; scripts/manifest.cjs): the spec
// hash, each GL layer's raw RGBA hash, the WebP's SHA-256 and size, and the
// toolchain that made it. scripts/verify-bakes.cjs re-bakes against it. The
// browser must have WebGL2 on SwiftShader, or nothing is baked.
//
// Needs Node 22.18+ (type stripping) and the lab's own playwright-core
// (`pnpm install`; a `playwright` on NODE_PATH also works). CHROME names the Chromium binary: the
// pinned one is nixpkgs' (`nix build --inputs-from . nixpkgs#chromium`,
// the flake's nixpkgs), which CI's GL determinism job bakes with.

const fs = require("node:fs")
const path = require("node:path")

const LOOKS = path.join(__dirname, "..", "..", "looks")
const SCENES = path.join(__dirname, "..", "tests", "fixtures", "scenes", "library")
const { SHIP, bakeJob, bakeLimits, closeBrowser, open, paletteOf, sha256, sourceOf } = require("./bake.cjs")
const SIZES = [SHIP, [1920, 1080], [3840, 2160]]
const { buildManifest, writeManifest } = require("./manifest.cjs")

async function main() {
  const { maxMs, maxMb, rest: args } = bakeLimits(process.argv.slice(2))
  const writeSvg = args.includes("--svg")
  const valueOf = (flag) => {
    const i = args.indexOf(flag)
    return i >= 0 ? args[i + 1] : null
  }
  const sizesDir = valueOf("--sizes")
  const scenesDir = valueOf("--scenes")
  const lookList = (valueOf("--looks") ?? "afterglow,linen").split(",").filter(Boolean)
  const flagValues = new Set(["--sizes", "--scenes", "--looks"].map(valueOf).filter(Boolean))
  const names = args.filter((a) => !a.startsWith("--") && !flagValues.has(a))
  const { parse } = require("smol-toml")
  const { specHash, validateSpec, variantSpec } = await import("../src/wallpaper/spec.ts")
  const { renderSpec, defaultGeometry } = await import("../src/wallpaper/render.ts")
  const { derivePalette } = await import("../src/wallpaper/palette.ts")
  const { sceneHash } = await import("../src/wallpaper/grain.ts")
  const { aspectTag, aspectText, bakeSize, parseAspects } = await import("../src/wallpaper/aspects.ts")
  const { jobKey } = await import("../src/wallpaper/gl/jobs.ts")
  // Refuses (before any GL job) a browser without WebGL2 on SwiftShader.
  const { browser, page, toolchain } = await open()
  const ctx = { browser, page, renderSpec, defaultGeometry, jobKey, glLoaded: false, maxMs, maxMb }
  const readLook = (name) => parse(fs.readFileSync(path.join(LOOKS, name, "look.toml"), "utf8"))
  const manifest = (o) => buildManifest({ ...o, toolchain, webp: { sha256: sha256(o.buf), bytes: o.buf.length } })

  try {
    if (scenesDir) {
      // The library under each look, at the shipped size.
      fs.mkdirSync(scenesDir, { recursive: true })
      const all = fs.readdirSync(SCENES).filter((f) => f.endsWith(".scene.json")).map((f) => f.replace(/\.scene\.json$/, ""))
      for (const scene of names.length ? names : all) {
        const v = validateSpec(fs.readFileSync(path.join(SCENES, `${scene}.scene.json`), "utf8"))
        if (!v.spec) throw new Error(`${scene}: ${v.errors.join("; ")}`)
        for (const name of lookList) {
          const t0 = Date.now()
          const [w, h] = SHIP
          const palette = paletteOf(derivePalette, readLook(name))
          const { r, buf, memory } = await bakeJob(ctx, `${scene} under ${name} at ${w}x${h}`, v.spec, palette, { w, h })
          const bakeMs = Date.now() - t0
          fs.writeFileSync(path.join(scenesDir, `${scene}-${name}.webp`), buf)
          const source = await sourceOf(ctx, v.spec, palette, { w, h })
          const m = manifest({ buf, scene: `lab/tests/fixtures/scenes/library/${scene}.scene.json`, specHash: specHash(v.spec), look: name, palette: sceneHash(palette), size: [w, h], source, glLayers: r.glLayers, bakeMs, memory })
          writeManifest(path.join(scenesDir, `${scene}-${name}.bake.json`), m)
          console.log(`${scene} under ${name}: ${w}x${h} ${(buf.length / 1024).toFixed(0)} KiB (${bakeMs} ms, ${r.gl.jobs.length} GL layer(s))`)
        }
      }
      return
    }

    const all = fs.readdirSync(LOOKS).filter((d) => fs.existsSync(path.join(LOOKS, d, "wallpaper.scene.json")))
    const todo = names.length ? names : all
    for (const name of todo) {
      const dir = path.join(LOOKS, name)
      const text = fs.readFileSync(path.join(dir, "wallpaper.scene.json"), "utf8")
      const v = validateSpec(text)
      if (!v.spec) throw new Error(`${name}: ${v.errors.join("; ")}`)
      const palette = paletteOf(derivePalette, readLook(name))
      // Each variant scootbg can show (a season variant is the lab's
      // alone), at the shipped size: wallpaper.<variant>.webp beside the
      // base, with its manifest.
      for (const variant of v.spec.variants ?? []) {
        if (variant.when.season !== undefined) continue
        const vs = variantSpec(text, variant.name)
        if (!vs.spec) throw new Error(`${name} (${variant.name}): ${vs.errors.join("; ")}`)
        const [w, h] = SHIP
        const t0 = Date.now()
        const { r, buf, memory } = await bakeJob(ctx, `${name} (${variant.name}) at ${w}x${h}`, vs.spec, palette, { w, h })
        const bakeMs = Date.now() - t0
        const stem = `wallpaper.${variant.name}`
        fs.writeFileSync(path.join(dir, `${stem}.webp`), buf)
        if (writeSvg) fs.writeFileSync(path.join(dir, `${stem}.svg`), r.svg)
        const source = await sourceOf(ctx, vs.spec, palette, { w, h })
        writeManifest(path.join(dir, `${stem}.bake.json`), manifest({ buf, scene: `looks/${name}/wallpaper.scene.json#${variant.name}`, specHash: specHash(vs.spec), look: name, palette: sceneHash(palette), size: [w, h], source, glLayers: r.glLayers, bakeMs, memory }))
        console.log(`${name} (${variant.name}): ${w}x${h} ${(buf.length / 1024).toFixed(0)} KiB (${bakeMs} ms)`)
      }
      // Each other aspect the scene lists, the base and each variant
      // scootbg can show, beside the 16:9 files: wallpaper.21x9.webp,
      // wallpaper.night.21x9.webp.
      const listed = v.spec.outputs ? parseAspects(v.spec.outputs.aspects.join(","), 1) : { aspects: [] }
      if ("error" in listed) throw new Error(`${name}: outputs.aspects: ${listed.error}`)
      const shown = [{ label: name, stem: "wallpaper", scene: `looks/${name}/wallpaper.scene.json`, spec: v.spec }]
      for (const variant of v.spec.variants ?? []) {
        if (variant.when.season !== undefined) continue
        shown.push({ label: `${name} (${variant.name})`, stem: `wallpaper.${variant.name}`, scene: `looks/${name}/wallpaper.scene.json#${variant.name}`, spec: variantSpec(text, variant.name).spec })
      }
      for (const aspect of listed.aspects.slice(1)) {
        const [w, h] = bakeSize(aspect)
        for (const job of shown) {
          const t0 = Date.now()
          const label = `${job.label} at ${aspectText(aspect)}`
          const { r, buf, memory } = await bakeJob(ctx, `${label} ${w}x${h}`, job.spec, palette, { w, h })
          const bakeMs = Date.now() - t0
          const stem = `${job.stem}.${aspectTag(aspect)}`
          fs.writeFileSync(path.join(dir, `${stem}.webp`), buf)
          if (writeSvg) fs.writeFileSync(path.join(dir, `${stem}.svg`), r.svg)
          const source = await sourceOf(ctx, job.spec, palette, { w, h })
          writeManifest(path.join(dir, `${stem}.bake.json`), manifest({ buf, scene: `${job.scene}@${aspectText(aspect)}`, specHash: specHash(job.spec), look: name, palette: sceneHash(palette), size: [w, h], source, glLayers: r.glLayers, bakeMs, memory }))
          console.log(`${label}: ${w}x${h} ${(buf.length / 1024).toFixed(0)} KiB (${bakeMs} ms)`)
        }
      }
      const sizes = sizesDir ? SIZES : [SHIP]
      const report = []
      for (const [w, h] of sizes) {
        const t0 = Date.now()
        const { r, buf, memory } = await bakeJob(ctx, `${name} at ${w}x${h}`, v.spec, palette, { w, h })
        const shipped = w === SHIP[0] && h === SHIP[1]
        if (writeSvg && shipped) fs.writeFileSync(path.join(dir, "wallpaper.svg"), r.svg)
        const bakeMs = Date.now() - t0
        const out = shipped ? path.join(dir, "wallpaper.webp") : path.join(sizesDir, `${name}-${w}x${h}.webp`)
        if (!shipped) fs.mkdirSync(sizesDir, { recursive: true })
        fs.writeFileSync(out, buf)
        if (shipped) {
          const source = await sourceOf(ctx, v.spec, palette, { w, h })
          writeManifest(path.join(dir, "wallpaper.bake.json"), manifest({ buf, scene: `looks/${name}/wallpaper.scene.json`, specHash: specHash(v.spec), look: name, palette: sceneHash(palette), size: [w, h], source, glLayers: r.glLayers, bakeMs, memory }))
        }
        report.push(`${w}x${h} ${(buf.length / 1024).toFixed(0)} KiB (${bakeMs} ms, svg ${(r.svg.length / 1024).toFixed(0)} KiB, buffers ~${memory.estimateMb} MB, JS heap ${memory.jsHeapPeakMb ?? "?"} MB, renderer peak ${memory.rssPeakMb?.renderer ?? "?"} MB, GPU process peak ${memory.rssPeakMb?.gpu ?? "?"} MB)`)
      }
      console.log(`${name}: ${report.join(", ")}`)
    }
  } finally {
    await closeBrowser(browser)
  }
}

main().catch((e) => {
  console.error(e)
  process.exit(1)
})
