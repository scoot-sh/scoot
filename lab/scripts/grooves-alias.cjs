#!/usr/bin/env node
// Check that the grooves program (the groove sun) does not alias: random
// valid grooves layers are drawn at 720p, 1080p, 1440p and 4K, each image is
// averaged down to the same 320x180 grid of cells (GRID), and every size must match
// the 4K one there. Grooves finer than the output can hold fade to their
// mean, so the coarse picture is the same at every size; a moire (grooves
// sampled below their pitch) shows as cells that differ. Not run in CI (it
// needs a browser); run it after touching the grooves program.
//
//   NODE_PATH=/path/to/node_modules node scripts/grooves-alias.cjs [N] [--seed S]
//
// N (default 24) random layers from seed S (default 1), plus fixed cases at
// the extremes (the finest grooves on the smallest disc, tilted). The browser
// is the bake's (scripts/bake.cjs): WebGL on SwiftShader. Exits 1 when a
// cell differs by more than MAX_CELL levels of 255 (mean over the grid more
// than MAX_MEAN). The grooves are tinted toward `bg`, the strongest contrast
// afterglow has, so a moire shows as plainly as it can.
//
// Cells the disc's outer edge crosses (within EDGE_PX px at 720p) are left
// out: there the one-px anti-aliased ramp lands a few tenths of a px
// differently at each size, which is not a moire (before the mask, two 720p
// edge cells of N=24 read 5.49).
//
// Recorded 2026-12-01 (N=24, seed 1, 4 vCPU, Chrome on SwiftShader): 28
// layers, every comparison within max 3.98 and mean 0.093. With the grooves'
// fade turned off (vis = 1.0, as a control), 15 comparisons fail, up to 25.2
// (r 133, 111 grooves, 1080p): the bound tells the two apart. The track gaps
// and the label's ring were 1.5 px wide whatever the size at first; the 720p
// small discs then read up to 26.9, so they are box-filtered rings of the
// disc's own width now.

const { glBundle, launch, paletteOf } = require("./bake.cjs")
const fs = require("node:fs")
const path = require("node:path")

const SIZES = [
  [1280, 720],
  [1920, 1080],
  [2560, 1440],
  [3840, 2160],
]
const GRID = (process.env.GRID ?? "320x180").split("x").map(Number)
const MAX_CELL = Number(process.env.MAX_CELL ?? 5)
const EDGE_PX = 1.5
const MAX_MEAN = Number(process.env.MAX_MEAN ?? 0.15)

const FIXED = [
  { r: 40, grooves: 160, tilt: 0.6, tracks: 6, labelR: 0.1, sheen: 1, sheenAngle: 90 },
  { r: 600, grooves: 160, tilt: 0, tracks: 6, labelR: 0.5, sheen: 1, sheenAngle: 0 },
  { r: 120, grooves: 160, tilt: 0.3, tracks: 0, labelR: 0, sheen: 0.5, sheenAngle: 45 },
  { r: 300, grooves: 60, tilt: 0.1, tracks: 4, labelR: 0.32, sheen: 0.6, sheenAngle: 35 },
]

/**
 * The grid cells the disc's outer edge crosses, give or take EDGE_PX px of
 * the coarsest size: there a one-px anti-aliased ramp lands a few tenths of
 * a px differently at each size, which is not a moire, so they are left out
 * of the comparison (the edge itself is the same ramp at every size).
 * Cells are in readback order: rows from the bottom.
 */
function edgeCells(job) {
  const d = job.disc
  const [gw, gh] = GRID
  const cw = job.W / gw
  const ch = job.H / gh
  // EDGE_PX at 720p, in design px, then in rho (the disc's shorter axis: the larger step).
  const m = (EDGE_PX * (job.W / SIZES[0][0])) / (d.r * (1 - d.tilt))
  const rho = (x, y) => Math.hypot((x - d.x) / d.r, (y - d.y) / (d.r * (1 - d.tilt)))
  const out = new Uint8Array(gw * gh)
  for (let j = 0; j < gh; j++)
    for (let i = 0; i < gw; i++) {
      const x0 = i * cw
      const y0 = job.H - (j + 1) * ch
      const rs = [rho(x0, y0), rho(x0 + cw, y0), rho(x0, y0 + ch), rho(x0 + cw, y0 + ch), rho(x0 + cw / 2, y0 + ch / 2)]
      // Nearest point of the cell to the center (its rho can be below every corner's).
      const nx = Math.min(Math.max(d.x, x0), x0 + cw)
      const ny = Math.min(Math.max(d.y, y0), y0 + ch)
      const lo = Math.min(rho(nx, ny), ...rs)
      const hi = Math.max(...rs)
      if (lo < 1 + m && hi > 1 - m) out[j * gw + i] = 1
    }
  return out
}

async function main() {
  const args = process.argv.slice(2)
  const seedAt = args.indexOf("--seed")
  let s = seedAt >= 0 ? Number(args[seedAt + 1]) >>> 0 : 1
  const n = Number(args.find((a, i) => /^\d+$/.test(a) && args[i - 1] !== "--seed") ?? 24)
  const rnd = () => {
    s = (s + 0x6d2b79f5) >>> 0
    let t = s
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
  const { parse } = require("smol-toml")
  const { validateSpec } = await import("../src/wallpaper/spec.ts")
  const { renderSpec, defaultGeometry } = await import("../src/wallpaper/render.ts")
  const { derivePalette } = await import("../src/wallpaper/palette.ts")
  const palette = paletteOf(derivePalette, parse(fs.readFileSync(path.join(__dirname, "..", "..", "looks", "afterglow", "look.toml"), "utf8")))
  const cases = [...FIXED]
  for (let i = 0; i < n; i++)
    cases.push({
      r: Math.round(40 + rnd() * 560),
      grooves: Math.round(8 + rnd() * 152),
      tilt: Math.round(rnd() * 60) / 100,
      tracks: Math.floor(rnd() * 7),
      labelR: Math.round(rnd() * 50) / 100,
      sheen: Math.round(rnd() * 100) / 100,
      sheenAngle: Math.round(rnd() * 360 - 180),
    })
  const browser = await launch()
  const page = await browser.newPage()
  await page.addScriptTag({ content: await glBundle() })
  let bad = 0
  for (const c of cases) {
    const layer = { type: "shader", program: "grooves", x: 0.5, y: 0.5, colors: ["sun", "sun-low", "bg"], ...c }
    // A probe, not a scene: a large centered disc may reach the bar band.
    const v = validateSpec({ version: 1, seed: 7, keepClear: { bar: false }, layers: [layer] })
    if (!v.spec) throw new Error(`${JSON.stringify(c)}: ${v.errors.join("; ")}`)
    const grids = []
    for (const [w, h] of SIZES) {
      const job = renderSpec(v.spec, palette, defaultGeometry(1920, 1080), { w, h }).gl.jobs[0]
      grids.push(
        await page.evaluate(
          ([j, gw, gh]) => {
            // The job's raw RGBA (bottom row first), read back as bake.cjs drawHashed does.
            const { canvas } = window.scootGl.drawJobSync(j)
            const gl = canvas.getContext("webgl2")
            const px = new Uint8Array(canvas.width * canvas.height * 4)
            gl.readPixels(0, 0, canvas.width, canvas.height, gl.RGBA, gl.UNSIGNED_BYTE, px)
            const cw = j.w / gw
            const ch = j.h / gh
            const out = new Float64Array(gw * gh * 4)
            for (let y = 0; y < j.h; y++)
              for (let x = 0; x < j.w; x++) {
                const i = (y * j.w + x) * 4
                const o = (Math.floor(y / ch) * gw + Math.floor(x / cw)) * 4
                for (let k = 0; k < 4; k++) out[o + k] += px[i + k]
              }
            const n = cw * ch
            return Array.from(out, (v) => v / n)
          },
          [job, GRID[0], GRID[1]],
        ),
      )
    }
    const ref = grids[grids.length - 1]
    const edge = edgeCells(renderSpec(v.spec, palette, defaultGeometry(1920, 1080)).gl.jobs[0])
    const report = SIZES.slice(0, -1).map(([w, h], k) => {
      let max = 0
      let at = 0
      let sum = 0
      for (let i = 0; i < ref.length; i++) {
        if (edge[i >> 2]) continue
        const d = Math.abs(grids[k][i] - ref[i])
        if (d > max) [max, at] = [d, i]
        sum += d
      }
      const cell = at >> 2
      const mean = sum / ref.length
      const ok = max <= MAX_CELL && mean <= MAX_MEAN
      if (!ok) bad++
      // Where the worst cell is, as a fraction of the output (y from the top) and the channel.
      return `${h}p max ${max.toFixed(2)} mean ${mean.toFixed(3)}${ok ? "" : ` OVER at (${((cell % GRID[0]) / GRID[0]).toFixed(3)}, ${(1 - Math.floor(cell / GRID[0]) / GRID[1]).toFixed(3)}) ${"rgba"[at & 3]}`}`
    })
    // The groove pitch at 1080p, output px.
    const pitch = (c.r / c.grooves).toFixed(1)
    console.log(`r ${String(c.r).padStart(3)} grooves ${String(c.grooves).padStart(3)} tilt ${c.tilt.toFixed(2)} pitch@1080p ${pitch.padStart(5)} px: ${report.join(", ")}`)
  }
  await browser.close()
  console.log(bad ? `\nFAIL: ${bad} size comparisons over max ${MAX_CELL} / mean ${MAX_MEAN}` : `\nok: ${cases.length} layers, every size matches 4K on the ${GRID.join("x")} grid (max ${MAX_CELL}, mean ${MAX_MEAN})`)
  process.exit(bad ? 1 : 0)
}

main().catch((e) => {
  console.error(e)
  process.exit(1)
})
