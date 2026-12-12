#!/usr/bin/env node
// Check the film style stage (src/wallpaper/chain/stages/film.ts) in the
// bake's browser (headless Chromium, WebGL on SwiftShader). Not run in CI (it
// needs a browser); run it after touching the stage.
//
//   CHROME=/path/to/chromium node scripts/film-check.cjs [--no-bench]
//
// It checks, on synthetic images at 960x540 (k = 0.5) unless said otherwise:
//
// - every part at 0 (bloom, halation, vignette, grain) leaves the input's
//   bytes as they were, and so does bloom and halation over an image with
//   nothing near the threshold;
// - bloom: around a bright disc on a dark ground the dark pixels just
//   outside it get lighter, the far corner stays as it was, and a larger
//   radius carries the glow further;
// - halation: around a grey disc a red halationColor lights a rim whose
//   red rises more than its green and blue, and the disc's own pixels are
//   the same as with halation 0 (grey has headroom: a tint would show);
// - grain: on flat greys it averages to the input (within a level), is
//   strongest at mid grey and absent at black and white, and a larger
//   grainSize makes neighboring pixels more alike;
// - the vignette leaves the focus as it was and darkens the farthest corner
//   by `vignette` (squared falloff);
// - quiet 1 keeps the grain out of the bar band; quiet does not change bloom;
// - the same picture at two sizes: the glow at a design point differs by a
//   few levels at most between 960 and 1920 wide, and the grain (its cells
//   in design px) agrees pixel for pixel up to its clumping octave;
// - the same bytes twice, and in a fresh browser; another seed moves the grain;
// - speed (unless --no-bench): runChain ms at 1920x1080 and 3840x2160 for
//   film at its defaults, at radius 1, grain-only, beside the invert fixture.
//
// CHROME names a Chromium binary if Playwright's own is not installed.
// Exits 1 on any failure.

const fs = require("node:fs")
const path = require("node:path")
const { glBundle, launch } = require("./bake.cjs")

const FIXTURE_PAGE = path.join(__dirname, "..", "tests", "chain", "fixture-page.ts")

async function main() {
  const bench = !process.argv.includes("--no-bench")
  const { registerFixtureStages } = await import("../tests/chain/fixture-stages.ts")
  const { styleJob } = await import("../src/wallpaper/chain/job.ts")
  const { validateSpec } = await import("../src/wallpaper/spec.ts")
  registerFixtureStages()
  const bundle = await glBundle(FIXTURE_PAGE)

  const roles = { horizon: "#c08060", red: "#ff0000", ink: "#101418", paper: "#f2ede4" }
  /** A job at w x h; the focus is at 2/3 across and 1/2 down, the bar band ends at `bar` design px. */
  const jobFor = (style, w, h, { bar = 0, seed = 7 } = {}) => {
    const v = validateSpec({ version: 1, seed, grain: 0, layers: [{ type: "sky" }], style })
    if (!v.spec) throw new Error(v.errors.join("; "))
    const W = 1920
    const H = Math.round((h * W) / w)
    return styleJob(v.spec.style, {
      color: (c) => roles[c] ?? "#808080",
      x: (p) => (p === "focus" ? (W * 2) / 3 : typeof p === "number" ? p * W : W / 2),
      y: (p) => (p === "focus" ? H / 2 : typeof p === "number" ? p * H : p === "bar" ? bar : H / 2),
      W,
      H,
      bar,
      w,
      h,
      seed,
      layers: [{ type: "sky", solid: true }],
      gbuffer: null,
    })
  }

  const browser = await launch()
  const page = await browser.newPage()
  await page.addScriptTag({ content: bundle })
  const PAGE_HELPERS = () => {
    window.makeImage = (w, h, img) => {
      const px = new Uint8Array(w * h * 4)
      for (let y = 0; y < h; y++)
        for (let x = 0; x < w; x++) {
          const i = (y * w + x) * 4
          let c
          if (img.kind === "flat") c = img.rgb
          else if (img.kind === "test") c = [Math.round((x * 255) / (w - 1)), Math.round((y * 255) / (h - 1)), (x + 2 * y) & 255]
          else {
            // A disc of `fg`, radius r (a fraction of the height), centered, on `bg`.
            const r = img.r * h
            c = Math.hypot(x + 0.5 - w / 2, y + 0.5 - h / 2) <= r ? img.fg : img.bg
          }
          px[i] = c[0]
          px[i + 1] = c[1]
          px[i + 2] = c[2]
          px[i + 3] = 255
        }
      return px
    }
    window.hash = (px) => {
      const u = new Uint32Array(px.buffer, px.byteOffset, px.byteLength >> 2)
      let a = 0x811c9dc5
      let b = 0x01000193
      for (let i = 0; i < u.length; i++) {
        a = Math.imul(a ^ u[i], 0x01000193) >>> 0
        b = Math.imul(b ^ u[i] ^ i, 0x5bd1e995) >>> 0
      }
      return a.toString(16).padStart(8, "0") + b.toString(16).padStart(8, "0")
    }
  }
  await page.evaluate(PAGE_HELPERS)
  const renderer = await page.evaluate(() => {
    const gl = document.createElement("canvas").getContext("webgl2")
    const d = gl && gl.getExtension("WEBGL_debug_renderer_info")
    return gl ? gl.getParameter(d ? d.UNMASKED_RENDERER_WEBGL : gl.RENDERER) : "none"
  })
  console.log(`webgl: ${renderer}`)

  let failures = 0
  const check = (name, ok, detail = "") => {
    if (!ok) failures++
    console.log(`${ok ? "ok  " : "FAIL"}  ${name}${detail ? `: ${detail}` : ""}`)
  }
  /** Run a job over an image the page builds; returns input, output (Uint8Array) and the output's hash. */
  const run = async (pg, job, w, h, img) => {
    const r = await pg.evaluate(
      ({ job, w, h, img }) => {
        const input = window.makeImage(w, h, img)
        const out = input.slice()
        window.scootGl.runChain(out, w, h, job)
        // Base64, not arrays: a 1920x1080 image as a JSON array is 8 M numbers.
        const b64 = (px) => {
          let t = ""
          for (let i = 0; i < px.length; i += 0x8000) t += String.fromCharCode.apply(null, px.subarray(i, i + 0x8000))
          return btoa(t)
        }
        return { input: b64(input), out: b64(out), hash: window.hash(out) }
      },
      { job, w, h, img },
    )
    return { input: new Uint8Array(Buffer.from(r.input, "base64")), out: new Uint8Array(Buffer.from(r.out, "base64")), hash: r.hash }
  }
  const at = (px, w, x, y) => {
    const i = (y * w + x) * 4
    return [px[i], px[i + 1], px[i + 2]]
  }
  const same = (a, b) => a.length === b.length && a.every((v, i) => v === b[i])
  const diffCount = (a, b) => {
    let n = 0
    for (let i = 0; i < a.length; i += 4) if (a[i] !== b[i] || a[i + 1] !== b[i + 1] || a[i + 2] !== b[i + 2]) n++
    return n
  }
  const stats = (px, w, y0 = 0, y1 = Infinity) => {
    let s = 0
    let s2 = 0
    let n = 0
    let nb = 0
    const h = px.length / 4 / w
    for (let y = y0; y < Math.min(h, y1); y++)
      for (let x = 0; x < w; x++) {
        const v = px[(y * w + x) * 4]
        s += v
        s2 += v * v
        n++
        if (x > 0) nb += Math.abs(v - px[(y * w + x - 1) * 4])
      }
    const mean = s / n
    return { mean, sd: Math.sqrt(Math.max(0, s2 / n - mean * mean)), neighbor: nb / (n - (y1 === Infinity ? h : y1 - y0)) }
  }
  const lum = (c) => 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]

  const W = 960
  const H = 540
  const NONE = { bloom: 0, halation: 0, vignette: 0, grain: 0 }
  const disc = { kind: "disc", bg: [20, 20, 30], fg: [255, 240, 200], r: 0.08 }
  const cx = W / 2
  const cy = H / 2
  const R = disc.r * H

  // --- every part at 0, and nothing over the threshold ---------------------------------
  {
    const r = await run(page, jobFor([{ type: "film", ...NONE }], W, H), W, H, { kind: "test" })
    check("every part at 0 leaves the input's bytes", same(r.input, r.out), `${diffCount(r.input, r.out)} pixels differ`)
    const dim = { ...disc, fg: [150, 150, 150] }
    const g = await run(page, jobFor([{ type: "film", bloom: 1, halation: 1, vignette: 0, grain: 0 }], W, H), W, H, dim)
    check("bloom and halation leave an image under the threshold as it was", same(g.input, g.out), `${diffCount(g.input, g.out)} pixels differ`)
  }

  // --- bloom ----------------------------------------------------------------------------
  {
    const glow = async (radius) => run(page, jobFor([{ type: "film", ...NONE, bloom: 1, threshold: 0.5, radius }], W, H), W, H, disc)
    const tight = await glow(0)
    const wide = await glow(1)
    const near = Math.round(cx + R + 6)
    const far = Math.round(cx + R + 40)
    const bg = lum(disc.bg)
    check("bloom lights the dark pixels just outside a bright disc", lum(at(tight.out, W, near, cy)) > bg + 4, `${lum(at(tight.out, W, near, cy)).toFixed(1)} vs ${bg.toFixed(1)}`)
    check("bloom leaves the far corner as it was", same(at(tight.out, W, 2, 2), disc.bg), at(tight.out, W, 2, 2).join(","))
    check("a larger radius carries the glow further", lum(at(wide.out, W, far, cy)) > lum(at(tight.out, W, far, cy)) + 1.5, `radius 1 ${lum(at(wide.out, W, far, cy)).toFixed(1)}, radius 0 ${lum(at(tight.out, W, far, cy)).toFixed(1)}`)
  }

  // --- halation ---------------------------------------------------------------------------
  {
    // A grey disc over the threshold (luma 0.9) with headroom in every channel, so a red tint on it would show.
    const grey = { ...disc, fg: [230, 230, 230] }
    const style = (halation) => [{ type: "film", ...NONE, halation, halationColor: "red" }]
    const r = await run(page, jobFor(style(1), W, H), W, H, grey)
    const none = await run(page, jobFor(style(0), W, H), W, H, grey)
    const rim = at(r.out, W, Math.round(cx + R + 4), cy)
    const dr = rim[0] - disc.bg[0]
    const dg = rim[1] - disc.bg[1]
    check("halation lights a rim outside the disc toward its color (red rises most)", dr > 8 && dr > 3 * Math.max(dg, rim[2] - disc.bg[2], 0), `rim ${rim.join(",")} over ${disc.bg.join(",")}`)
    // Inside the disc, short of its edge (the knee's soft edge is a pixel or two), the bright pixels keep their color.
    let worst = 0
    for (let y = Math.round(cy - R + 4); y <= Math.round(cy + R - 4); y += 3)
      for (let x = Math.round(cx - R + 4); x <= Math.round(cx + R - 4); x += 3) {
        if (Math.hypot(x + 0.5 - cx, y + 0.5 - cy) > R - 4) continue
        const a = at(r.out, W, x, y)
        const b = at(none.out, W, x, y)
        worst = Math.max(worst, ...a.map((v, k) => Math.abs(v - b[k])))
      }
    check("halation leaves the disc's own pixels (the same as halation 0)", worst === 0, `worst channel difference ${worst} levels; center ${at(r.out, W, cx, cy).join(",")}`)
  }

  // --- grain ----------------------------------------------------------------------------
  {
    const grain = (v, extra = {}) => run(page, jobFor([{ type: "film", ...NONE, grain: 0.2, ...extra }], W, H), W, H, { kind: "flat", rgb: [v, v, v] })
    const mid = stats((await grain(128)).out, W)
    const quarter = stats((await grain(64)).out, W)
    const black = await grain(0)
    const white = await grain(255)
    check("grain averages to the input at mid grey", Math.abs(mid.mean - 128) < 1, mid.mean.toFixed(2))
    check("grain is strongest at mid grey", mid.sd > quarter.sd && mid.sd > 5, `sd at 128 ${mid.sd.toFixed(2)}, at 64 ${quarter.sd.toFixed(2)}`)
    check("grain leaves black and white clean", same(black.input, black.out) && same(white.input, white.out), `${diffCount(black.input, black.out)} and ${diffCount(white.input, white.out)} pixels differ`)
    const fine = stats((await grain(128, { grainSize: 0.5 })).out, W)
    const coarse = stats((await grain(128, { grainSize: 4 })).out, W)
    check("a larger grainSize makes neighbors more alike", coarse.neighbor < fine.neighbor * 0.7, `mean neighbor step ${coarse.neighbor.toFixed(2)} at 4, ${fine.neighbor.toFixed(2)} at 0.5`)
  }

  // --- vignette -------------------------------------------------------------------------
  {
    const r = await run(page, jobFor([{ type: "film", ...NONE, vignette: 0.5 }], W, H), W, H, { kind: "flat", rgb: [200, 200, 200] })
    const f = at(r.out, W, Math.round((W * 2) / 3), Math.round(H / 2))
    const corner = at(r.out, W, 0, 0)
    check("the vignette leaves the focus as it was", Math.abs(f[0] - 200) <= 1, f.join(","))
    check("the vignette darkens the farthest corner by its strength", Math.abs(corner[0] - 100) <= 2, corner.join(","))
  }

  // --- quiet ----------------------------------------------------------------------------
  {
    const bar = 100 // design px: 50 output rows at k = 0.5
    const grainy = (quiet) => run(page, jobFor([{ type: "film", ...NONE, grain: 0.2, quiet }], W, H, { bar }), W, H, { kind: "flat", rgb: [128, 128, 128] })
    const calm = await grainy(1)
    const loud = await grainy(0)
    check("quiet 1 keeps the grain out of the bar band", stats(calm.out, W, 0, 50).sd === 0, `sd ${stats(calm.out, W, 0, 50).sd.toFixed(2)}`)
    check("quiet 0 grains the bar band", stats(loud.out, W, 0, 50).sd > 5, `sd ${stats(loud.out, W, 0, 50).sd.toFixed(2)}`)
    check("below the band quiet changes nothing", stats(calm.out, W, 100, H).sd > 5, `sd ${stats(calm.out, W, 100, H).sd.toFixed(2)}`)
    const glow = (quiet) => run(page, jobFor([{ type: "film", ...NONE, bloom: 0.6, halation: 0.5, vignette: 0.2, quiet }], W, H, { bar: 400 }), W, H, disc)
    check("quiet does not change bloom, halation or the vignette", (await glow(0)).hash === (await glow(1)).hash)
  }

  // --- the same picture at two sizes ------------------------------------------------------
  {
    const style = [{ type: "film", ...NONE, bloom: 0.6, halation: 0.5 }]
    const small = await run(page, jobFor(style, W, H), W, H, disc)
    const big = await run(page, jobFor(style, 2 * W, 2 * H), 2 * W, 2 * H, disc)
    let worst = 0
    // Design points just outside the disc, where the glow falls off (output px at the small size).
    for (const dx of [6, 12, 20, 32, 48]) {
      const a = lum(at(small.out, W, Math.round(cx + R + dx), cy))
      const b = lum(at(big.out, 2 * W, Math.round(2 * (cx + R + dx)), 2 * cy))
      worst = Math.max(worst, Math.abs(a - b))
    }
    check("the glow is the same picture at 960 and 1920 wide", worst <= 6, `worst luma difference ${worst.toFixed(1)} levels`)
  }

  {
    // The grain's cells are in design px: at 960 and 1920 wide (cells of 4 design px: 2 and 4 output px) the
    // two images agree pixel for pixel, up to the clumping octave's sampling point within a cell.
    const style = [{ type: "film", ...NONE, grain: 0.2, grainSize: 4 }]
    const small = await run(page, jobFor(style, W, H), W, H, { kind: "flat", rgb: [128, 128, 128] })
    const big = await run(page, jobFor(style, 2 * W, 2 * H), 2 * W, 2 * H, { kind: "flat", rgb: [128, 128, 128] })
    let diff = 0
    let n = 0
    for (let y = 0; y < H; y += 2)
      for (let x = 0; x < W; x += 2) {
        diff += Math.abs(at(small.out, W, x, y)[0] - at(big.out, 2 * W, 2 * x, 2 * y)[0])
        n++
      }
    const sd = stats(small.out, W).sd
    check("the grain is the same picture at 960 and 1920 wide", diff / n < 0.25 * sd, `mean difference ${(diff / n).toFixed(2)} levels against a grain sd of ${sd.toFixed(2)}`)
  }

  // --- determinism ------------------------------------------------------------------------
  const jobs = {
    defaults: jobFor([{ type: "film" }], W, H, { bar: 52 }),
    widest: jobFor([{ type: "film", radius: 1, bloom: 1, halation: 1, threshold: 0, grain: 0.2, grainSize: 0.5, vignette: 0.5, quiet: 0 }], W, H, { bar: 52 }),
    grainOnly: jobFor([{ type: "film", ...NONE, grain: 0.1 }], W, H, { bar: 52 }),
  }
  const hashes = {}
  for (const [k, job] of Object.entries(jobs)) {
    const a = await run(page, job, W, H, { kind: "test" })
    const b = await run(page, job, W, H, { kind: "test" })
    hashes[k] = a.hash
    check(`${k}: the same bytes twice`, a.hash === b.hash, `${a.hash} vs ${b.hash}`)
  }
  {
    const other = await run(page, jobFor([{ type: "film" }], W, H, { bar: 52, seed: 8 }), W, H, { kind: "test" })
    check("another seed moves the grain", other.hash !== hashes.defaults)
    const fresh = await launch()
    const p2 = await fresh.newPage()
    await p2.addScriptTag({ content: bundle })
    await p2.evaluate(PAGE_HELPERS)
    const off = []
    for (const [k, job] of Object.entries(jobs)) {
      const r = await run(p2, job, W, H, { kind: "test" })
      if (r.hash !== hashes[k]) off.push(`${k} ${hashes[k]} vs ${r.hash}`)
    }
    await fresh.close()
    check(`all ${Object.keys(jobs).length} outputs byte-identical in a fresh browser`, off.length === 0, off.join(", "))
  }

  if (bench) {
    const chains = {
      "invert (fixture, 1 point pass, 3 taps)": [{ type: "invert" }],
      "film defaults": [{ type: "film" }],
      "film radius 1": [{ type: "film", radius: 1 }],
      "film grain only": [{ type: "film", ...NONE, grain: 0.05 }],
    }
    console.log(`\nspeed (median of 5 after a warm-up; runChain is the GPU part; load ${fs.readFileSync("/proc/loadavg", "utf8").trim()}):`)
    for (const [w, h] of [
      [1920, 1080],
      [3840, 2160],
    ]) {
      for (const [name, style] of Object.entries(chains)) {
        const job = jobFor(style, w, h, { bar: 52 })
        const t = await page.evaluate(
          ({ job, w, h }) => {
            const px = window.makeImage(w, h, { kind: "test" })
            const first = window.scootGl.runChain(px.slice(), w, h, job)
            const xs = []
            for (let i = 0; i < 5; i++) xs.push(window.scootGl.runChain(px.slice(), w, h, job).ms)
            xs.sort((a, b) => a - b)
            return { compile: first.compileMs, ms: xs[2], min: xs[0], max: xs[4] }
          },
          { job, w, h },
        )
        console.log(`  ${w}x${h}  ${name.padEnd(40)} runChain ${t.ms.toFixed(1)} ms (min ${t.min.toFixed(1)}, max ${t.max.toFixed(1)}; first compile ${t.compile.toFixed(0)} ms)`)
      }
    }
  }
  await browser.close()

  console.log(failures ? `\nFAIL: ${failures} check(s)` : "\nok: every check passed")
  process.exit(failures ? 1 : 0)
}

main().catch((e) => {
  console.error(e)
  process.exit(1)
})
