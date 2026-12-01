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
// --svg     also write wallpaper.svg beside the WebP, for inspection.
// The shipped file is looks/<name>/wallpaper.webp at 2560x1440: sharp on a
// 1440p or 1600p panel, scaled down cleanly for 1080p, and a third of the
// 4K file's size.
//
// --sizes   also render 1080p and 4K WebPs into DIR and print every size.
//
// --scenes DIR  instead bake every library scene (src/scenes/*.scene.json) under
//           each look in --looks (default afterglow,linen) to DIR/<scene>-<look>.webp
//           at the shipped size; nothing under ../looks changes.
//
// A scene with a shader or terrain3d layer draws those layers with WebGL2 in
// the same page (the GL renderer, src/wallpaper/gl/draw.ts, bundled by vite
// in memory), forced onto SwiftShader so the bytes do not depend on a GPU,
// then embeds each bitmap in the SVG before rasterizing it.
//
// Needs `playwright` (or `playwright-core`) resolvable (NODE_PATH works) and
// Node 22.18+ (type stripping). CHROME names a Chromium binary if
// Playwright's own is not installed.

const fs = require("node:fs")
const path = require("node:path")

const LOOKS = path.join(__dirname, "..", "..", "looks")
const SHIP = [2560, 1440]
const SIZES = [SHIP, [1920, 1080], [3840, 2160]]
const SCENES = path.join(__dirname, "..", "src", "scenes")
const { launch, paletteOf, rasterize, renderWithGl } = require("./bake.cjs")
async function main() {
  const args = process.argv.slice(2)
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
  const { validateSpec } = await import("../src/wallpaper/spec.ts")
  const { renderSpec, defaultGeometry } = await import("../src/wallpaper/render.ts")
  const { derivePalette } = await import("../src/wallpaper/palette.ts")
  const { jobKey } = await import("../src/wallpaper/gl/jobs.ts")
  const browser = await launch()
  const page = await browser.newPage()
  const ctx = { page, renderSpec, defaultGeometry, jobKey, glLoaded: false }
  const readLook = (name) => parse(fs.readFileSync(path.join(LOOKS, name, "look.toml"), "utf8"))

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
        const r = await renderWithGl(ctx, v.spec, paletteOf(derivePalette, readLook(name)), { w, h })
        if (r.errors.length) throw new Error(`${scene} under ${name}: ${r.errors.join("; ")}`)
        const buf = await rasterize(page, r.svg, w, h, r.grain, undefined, r.style)
        fs.writeFileSync(path.join(scenesDir, `${scene}-${name}.webp`), buf)
        console.log(`${scene} under ${name}: ${w}x${h} ${(buf.length / 1024).toFixed(0)} KiB (${Date.now() - t0} ms, ${r.gl.jobs.length} GL layer(s))`)
      }
    }
    await browser.close()
    return
  }

  const all = fs.readdirSync(LOOKS).filter((d) => fs.existsSync(path.join(LOOKS, d, "wallpaper.scene.json")))
  const todo = names.length ? names : all
  for (const name of todo) {
    const dir = path.join(LOOKS, name)
    const v = validateSpec(fs.readFileSync(path.join(dir, "wallpaper.scene.json"), "utf8"))
    if (!v.spec) throw new Error(`${name}: ${v.errors.join("; ")}`)
    const palette = paletteOf(derivePalette, readLook(name))
    const sizes = sizesDir ? SIZES : [SHIP]
    const report = []
    for (const [w, h] of sizes) {
      const t0 = Date.now()
      const r = await renderWithGl(ctx, v.spec, palette, { w, h })
      if (r.errors.length) throw new Error(`${name}: ${r.errors.join("; ")}`)
      const shipped = w === SHIP[0] && h === SHIP[1]
      if (writeSvg && shipped) fs.writeFileSync(path.join(dir, "wallpaper.svg"), r.svg)
      const buf = await rasterize(page, r.svg, w, h, r.grain, undefined, r.style)
      const out = shipped ? path.join(dir, "wallpaper.webp") : path.join(sizesDir, `${name}-${w}x${h}.webp`)
      if (!shipped) fs.mkdirSync(sizesDir, { recursive: true })
      fs.writeFileSync(out, buf)
      report.push(`${w}x${h} ${(buf.length / 1024).toFixed(0)} KiB (${Date.now() - t0} ms, svg ${(r.svg.length / 1024).toFixed(0)} KiB)`)
    }
    console.log(`${name}: ${report.join(", ")}`)
  }
  await browser.close()
}

main().catch((e) => {
  console.error(e)
  process.exit(1)
})
