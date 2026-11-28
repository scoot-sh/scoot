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
// Needs `playwright` resolvable (NODE_PATH works) and Node 22.18+ (type stripping).

const fs = require("node:fs")
const path = require("node:path")

const LOOKS = path.join(__dirname, "..", "..", "looks")
const QUALITY = 0.9
const SHIP = [2560, 1440]
const SIZES = [SHIP, [1920, 1080], [3840, 2160]]

async function main() {
  const args = process.argv.slice(2)
  const writeSvg = args.includes("--svg")
  const sizesAt = args.indexOf("--sizes")
  const sizesDir = sizesAt >= 0 ? args[sizesAt + 1] : null
  const names = args.filter((a, i) => !a.startsWith("--") && !(sizesAt >= 0 && i === sizesAt + 1))
  const all = fs.readdirSync(LOOKS).filter((d) => fs.existsSync(path.join(LOOKS, d, "wallpaper.scene.json")))
  const todo = names.length ? names : all
  const { parse } = require("smol-toml")
  const { validateSpec } = await import("../src/wallpaper/spec.ts")
  const { renderSpec, defaultGeometry } = await import("../src/wallpaper/render.ts")
  const { derivePalette } = await import("../src/wallpaper/palette.ts")
  const { chromium } = require("playwright")
  const browser = await chromium.launch()
  const page = await browser.newPage()
  for (const name of todo) {
    const dir = path.join(LOOKS, name)
    const look = parse(fs.readFileSync(path.join(dir, "look.toml"), "utf8"))
    const v = validateSpec(fs.readFileSync(path.join(dir, "wallpaper.scene.json"), "utf8"))
    if (!v.spec) throw new Error(`${name}: ${v.errors.join("; ")}`)
    const palette = derivePalette({
      background: look.palette.background,
      foreground: look.palette.foreground,
      accent: look.palette.accent,
      polarity: look.polarity,
      terminal: look.terminal && look.terminal.colors,
    })
    const sizes = sizesDir ? SIZES : [SHIP]
    const report = []
    for (const [w, h] of sizes) {
      const t0 = Date.now()
      const r = renderSpec(v.spec, palette, defaultGeometry(1920, 1080), { w, h })
      if (r.errors.length) throw new Error(`${name}: ${r.errors.join("; ")}`)
      const shipped = w === SHIP[0] && h === SHIP[1]
      if (writeSvg && shipped) fs.writeFileSync(path.join(dir, "wallpaper.svg"), r.svg)
      const dataUrl = await page.evaluate(
        async ({ text, w, h, q, amp }) => {
          const img = new Image()
          img.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(text)
          await img.decode()
          const c = document.createElement("canvas")
          c.width = w
          c.height = h
          const ctx = c.getContext("2d")
          ctx.drawImage(img, 0, 0, w, h)
          // The grain loop of src/wallpaper/grain.ts (addGrainPixels), inlined
          // because it runs inside the page; keep the two identical.
          if (amp > 0) {
            const im = ctx.getImageData(0, 0, w, h)
            const d = im.data
            let s = 0x9e3779b9
            const rnd = () => (s = (Math.imul(s, 1664525) + 1013904223) >>> 0) / 4294967296
            for (let i = 0; i < d.length; i += 4) {
              const n = (rnd() + rnd() - 1) * amp
              d[i] += n
              d[i + 1] += n
              d[i + 2] += n
            }
            ctx.putImageData(im, 0, 0)
          }
          return c.toDataURL("image/webp", q)
        },
        { text: r.svg, w, h, q: QUALITY, amp: r.grain * 100 },
      )
      const buf = Buffer.from(dataUrl.split(",")[1], "base64")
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
