#!/usr/bin/env node
// Check the paper style stage (src/wallpaper/chain/stages/paper.ts) in the
// bake's browser (headless Chromium, WebGL on SwiftShader). Not run in CI (it
// needs a browser); run it after touching the stage.
//
//   CHROME=/path/to/chromium node scripts/paper-check.cjs [--no-bench]
//
// It runs paper over a flat grey image with a G-buffer drawn here: the sky
// (ID 1, depth 0), a hill (ID 2, depth 100) across the bottom and a card
// (ID 3, depth 200) in the middle, lit from the left edge at the card's
// height. At 960x540 (k = 0.5) unless said otherwise, it checks:
//
// - every part at 0 leaves the input's bytes as they were;
// - the shadow: the sky just right of the card (away from the light)
//   darkens, most near the card and less further out; past `depth` it is
//   untouched, and so are the sky left of the card (toward the light) and
//   the card's own pixels; a red shadowColor keeps red and takes green and
//   blue; softness spreads it past the card's corner, where softness 0
//   leaves the sky clean; it is shorter near the light (a card 60 design px
//   from it shadows less of the gap behind it than one 1500 px away);
// - the edge: the card's left edge (facing the light) brightens; its right
//   edge (facing away) and the sky beside the lit edge do not;
// - the fiber: each sheet varies (an sd over a few levels), and sheets of
//   one color take different mean tones;
// - quiet 1 keeps the fiber and the edge out of the bar band; quiet does
//   not change the shadow;
// - a card one output px wide still casts a shadow;
// - the same picture at two sizes: at 1920 and 3840 wide (the larger
//   averaged over 2 x 2 blocks), the shadow at design points and the fiber
//   over the whole canvas agree;
// - the same bytes twice, and in a fresh browser; another seed moves the
//   fiber;
// - speed (unless --no-bench): runChain ms at 1920x1080 and 3840x2160 for
//   paper at its defaults and at its widest, beside the invert fixture.
//
// CHROME names a Chromium binary if Playwright's own is not installed.
// Exits 1 on any failure.

const fs = require("node:fs")
const path = require("node:path")
const { glBundle, launch } = require("./bake.cjs")

const FIXTURE_PAGE = path.join(__dirname, "..", "tests", "chain", "fixture-page.ts")

// The test G-buffer, design px (1920 x 1080): later sheets over earlier ones.
const CARD = { x0: 760, y0: 340, x1: 1160, y1: 740 }
const SHEETS = [
  { r: 1, depth: 0, x0: 0, y0: 0, x1: 1920, y1: 1080 },
  { r: 2, depth: 100, x0: 0, y0: 700, x1: 1920, y1: 1080 },
  { r: 3, depth: 200, ...CARD },
]
// The light: the left edge, at the card's middle height.
const LIGHT = [0, 540]

async function main() {
  const bench = !process.argv.includes("--no-bench")
  const { registerFixtureStages } = await import("../tests/chain/fixture-stages.ts")
  const { styleJob } = await import("../src/wallpaper/chain/job.ts")
  const { validateSpec } = await import("../src/wallpaper/spec.ts")
  registerFixtureStages()
  const bundle = await glBundle(FIXTURE_PAGE)

  const roles = { ink: "#000000", red: "#ff0000", paper: "#f2ede4" }
  /** A job at w x h; the focus is LIGHT, the bar band ends at `bar` design px. */
  const jobFor = (style, w, h, { bar = 0, seed = 7 } = {}) => {
    const v = validateSpec({ version: 1, seed, grain: 0, layers: [{ type: "sky" }], style })
    if (!v.spec) throw new Error(v.errors.join("; "))
    const W = 1920
    const H = Math.round((h * W) / w)
    return styleJob(v.spec.style, {
      color: (c) => roles[c] ?? "#808080",
      x: (p) => (p === "focus" ? LIGHT[0] : W / 2),
      y: (p) => (p === "focus" ? LIGHT[1] : H / 2),
      W,
      H,
      bar,
      w,
      h,
      seed,
      layers: [{ type: "sky", solid: true }],
      gbuffer: { svg: "", ids: [] },
    })
  }

  const browser = await launch()
  const page = await browser.newPage()
  await page.addScriptTag({ content: bundle })
  const PAGE_HELPERS = () => {
    window.flat = (w, h, v) => {
      const px = new Uint8Array(w * h * 4)
      for (let i = 0; i < px.length; i += 4) {
        px[i] = px[i + 1] = px[i + 2] = v
        px[i + 3] = 255
      }
      return px
    }
    // The G-buffer: each sheet a rectangle in design px (k output px per design px), R its ID, G its depth.
    window.ids = (w, h, sheets) => {
      const k = w / 1920
      const px = new Uint8Array(w * h * 4)
      for (const s of sheets)
        for (let y = Math.round(s.y0 * k); y < Math.min(h, Math.round(s.y1 * k)); y++)
          for (let x = Math.round(s.x0 * k); x < Math.min(w, Math.max(Math.round(s.x0 * k) + 1, Math.round(s.x1 * k))); x++) {
            const i = (y * w + x) * 4
            px[i] = s.r
            px[i + 1] = s.depth
            px[i + 2] = 0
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
  /** Run a job over flat grey `v` with the sheets' G-buffer; returns input, output and the output's hash. */
  const run = async (pg, job, w, h, { v = 160, sheets = SHEETS } = {}) => {
    const r = await pg.evaluate(
      ({ job, w, h, v, sheets }) => {
        const input = window.flat(w, h, v)
        const out = input.slice()
        window.scootGl.runChain(out, w, h, job, window.ids(w, h, sheets))
        const b64 = (px) => {
          let t = ""
          for (let i = 0; i < px.length; i += 0x8000) t += String.fromCharCode.apply(null, px.subarray(i, i + 0x8000))
          return btoa(t)
        }
        return { input: b64(input), out: b64(out), hash: window.hash(out) }
      },
      { job, w, h, v, sheets },
    )
    return { input: new Uint8Array(Buffer.from(r.input, "base64")), out: new Uint8Array(Buffer.from(r.out, "base64")), hash: r.hash, w }
  }
  /** The pixel at design point (dx, dy). */
  const at = (r, dx, dy) => {
    const k = r.w / 1920
    const i = (Math.floor(dy * k) * r.w + Math.floor(dx * k)) * 4
    return [r.out[i], r.out[i + 1], r.out[i + 2]]
  }
  const same = (a, b) => a.length === b.length && a.every((v, i) => v === b[i])
  const diffCount = (a, b) => {
    let n = 0
    for (let i = 0; i < a.length; i += 4) if (a[i] !== b[i] || a[i + 1] !== b[i + 1] || a[i + 2] !== b[i + 2]) n++
    return n
  }
  /** Mean and sd of R over a design-px rectangle. */
  const stats = (r, x0, y0, x1, y1) => {
    const k = r.w / 1920
    let s = 0
    let s2 = 0
    let n = 0
    for (let y = Math.ceil(y0 * k); y < Math.floor(y1 * k); y++)
      for (let x = Math.ceil(x0 * k); x < Math.floor(x1 * k); x++) {
        const v = r.out[(y * r.w + x) * 4]
        s += v
        s2 += v * v
        n++
      }
    const mean = s / n
    return { mean, sd: Math.sqrt(Math.max(0, s2 / n - mean * mean)) }
  }

  const W = 960
  const H = 540
  const NONE = { shadow: 0, edge: 0, fiber: 0 }
  const SHADOW = { ...NONE, shadow: 1, depth: 14, softness: 0 }
  const midY = (CARD.y0 + CARD.y1) / 2

  // --- every part at 0 -------------------------------------------------------------------
  {
    const r = await run(page, jobFor([{ type: "paper", ...NONE }], W, H), W, H)
    check("every part at 0 leaves the input's bytes", same(r.input, r.out), `${diffCount(r.input, r.out)} pixels differ`)
  }

  // --- the shadow --------------------------------------------------------------------------
  {
    const r = await run(page, jobFor([{ type: "paper", ...SHADOW }], W, H), W, H)
    const near = at(r, CARD.x1 + 4, midY)[0]
    const further = at(r, CARD.x1 + 11, midY)[0]
    const past = at(r, CARD.x1 + 30, midY)[0]
    const lit = at(r, CARD.x0 - 6, midY)[0]
    const own = at(r, CARD.x1 - 6, midY)[0]
    check("the shadow darkens the sky beside the card, away from the light", near < 100, `${near} (input 160)`)
    check("the shadow fades further from the card", further > near + 20 && further < 160, `${further} at 11 design px, ${near} at 4`)
    check("past depth the sky is untouched", past === 160, `${past}`)
    check("the sky toward the light takes no shadow", lit === 160, `${lit}`)
    check("the card takes no shadow of its own", own === 160, `${own}`)
    const red = await run(page, jobFor([{ type: "paper", ...SHADOW, shadowColor: "red" }], W, H), W, H)
    const c = at(red, CARD.x1 + 4, midY)
    check("the shadow multiplies toward shadowColor (red keeps red)", c[0] === 160 && c[1] < 100 && c[1] === c[2], c.join(","))
    // Just above the card's top corner, away from the light: only taps fanned sideways reach the card.
    const corner = [CARD.x1 + 8, CARD.y0 - 6]
    const hard = await run(page, jobFor([{ type: "paper", ...SHADOW, softness: 0 }], W, H), W, H)
    const soft = await run(page, jobFor([{ type: "paper", ...SHADOW, softness: 16 }], W, H), W, H)
    check("softness 0 leaves the sky past the card's corner clean", at(hard, ...corner)[0] === 160, `${at(hard, ...corner)[0]}`)
    check("softness spreads the shadow past the card's corner", at(soft, ...corner)[0] < 158, `${at(soft, ...corner)[0]}`)
  }

  // --- a shadow lengthens away from the light ------------------------------------------------
  {
    // Two small cards on the light's row, one near it (60 design px off) and one far (1500): the same gap behind each.
    const cards = [SHEETS[0], { r: 4, depth: 200, x0: 40, y0: 500, x1: 60, y1: 580 }, { r: 5, depth: 200, x0: 1480, y0: 500, x1: 1500, y1: 580 }]
    const r = await run(page, jobFor([{ type: "paper", ...SHADOW }], W, H), W, H, { sheets: cards })
    const near = at(r, 60 + 6, 540)[0]
    const far = at(r, 1500 + 6, 540)[0]
    check("a shadow is shorter near the light", near > far + 20, `6 design px behind the near card ${near}, behind the far card ${far}`)
  }

  // --- the edge --------------------------------------------------------------------------
  {
    const r = await run(page, jobFor([{ type: "paper", ...NONE, edge: 1 }], W, H), W, H)
    const litEdge = at(r, CARD.x0 + 0.5, midY)[0]
    const darkEdge = at(r, CARD.x1 - 1, midY)[0]
    const beside = at(r, CARD.x0 - 3, midY)[0]
    check("the edge facing the light brightens", litEdge > 230, `${litEdge}`)
    check("the edge facing away does not", darkEdge === 160, `${darkEdge}`)
    check("the farther sheet beside a lit edge does not", beside === 160, `${beside}`)
  }

  // --- the fiber -------------------------------------------------------------------------
  {
    const r = await run(page, jobFor([{ type: "paper", ...NONE, fiber: 0.2 }], W, H), W, H)
    const sky = stats(r, 40, 40, 700, 320)
    const hill = stats(r, 40, 760, 700, 1060)
    const card = stats(r, CARD.x0 + 10, CARD.y0 + 10, CARD.x1 - 10, CARD.y1 - 50)
    check("each sheet has fiber", Math.min(sky.sd, hill.sd, card.sd) > 2, `sd sky ${sky.sd.toFixed(2)}, hill ${hill.sd.toFixed(2)}, card ${card.sd.toFixed(2)}`)
    const means = [sky.mean, hill.mean, card.mean]
    const spread = Math.max(...means) - Math.min(...means)
    check("sheets of one color take different tones", spread > 1, `means ${means.map((m) => m.toFixed(1)).join(", ")}`)
  }

  // --- quiet ----------------------------------------------------------------------------
  {
    const bar = 400 // the band covers the card's top 60 design px
    const fiber = (quiet) => run(page, jobFor([{ type: "paper", ...NONE, fiber: 0.2, edge: 1, quiet }], W, H, { bar }), W, H)
    const calm = await fiber(1)
    const loud = await fiber(0)
    check("quiet 1 keeps the fiber out of the bar band", stats(calm, 40, 40, 700, 360).sd === 0, `sd ${stats(calm, 40, 40, 700, 360).sd.toFixed(2)}`)
    check("quiet 0 keeps it there", stats(loud, 40, 40, 700, 360).sd > 2, `sd ${stats(loud, 40, 40, 700, 360).sd.toFixed(2)}`)
    const edge = (r) => at(r, CARD.x0 + 0.5, CARD.y0 + 20)[0]
    const inside = (r) => at(r, CARD.x0 + 20, CARD.y0 + 20)[0]
    check("quiet 1 keeps the edge out of the bar band", edge(calm) === inside(calm), `edge ${edge(calm)}, the card beside it ${inside(calm)}`)
    check("quiet 0 keeps the edge there", edge(loud) > inside(loud) + 30, `edge ${edge(loud)}, the card beside it ${inside(loud)}`)
    const shade = (quiet) => run(page, jobFor([{ type: "paper", ...SHADOW, softness: 6, quiet }], W, H, { bar: 1080 }), W, H)
    check("quiet does not change the shadow", (await shade(0)).hash === (await shade(1)).hash)
  }

  // --- a thin card -------------------------------------------------------------------------
  {
    const thin = [SHEETS[0], { r: 4, depth: 220, x0: 1300, y0: 300, x1: 1302, y1: 800 }]
    const r = await run(page, jobFor([{ type: "paper", ...SHADOW }], W, H), W, H, { sheets: thin })
    check("a card one output px wide casts a shadow", at(r, 1306, 540)[0] <= 150, `${at(r, 1306, 540)[0]}`)
  }

  // --- the same picture at two sizes -----------------------------------------------------
  // 1920 and 3840 wide (k = 1 and 2), the larger averaged over each 2 x 2 block: the same design px.
  const block = (r, dx, dy) => {
    const x = Math.floor(dx) * 2
    const y = Math.floor(dy) * 2
    let v = 0
    for (const [ox, oy] of [[0, 0], [1, 0], [0, 1], [1, 1]]) v += r.out[((y + oy) * r.w + x + ox) * 4]
    return v / 4
  }
  {
    const style = [{ type: "paper", ...SHADOW, softness: 6 }]
    const small = await run(page, jobFor(style, 1920, 1080), 1920, 1080)
    const big = await run(page, jobFor(style, 3840, 2160), 3840, 2160)
    let worst = 0
    for (let dx = 1; dx <= 14; dx++) for (const dy of [400, 540, 680]) worst = Math.max(worst, Math.abs(at(small, CARD.x1 + dx, dy)[0] - block(big, CARD.x1 + dx, dy)))
    check("the shadow is the same picture at 1920 and 3840 wide", worst <= 14, `worst difference ${worst.toFixed(1)} levels at design points 1 to 14 px from the card (one tap is 13)`)
  }
  {
    const style = [{ type: "paper", ...NONE, fiber: 0.2 }]
    const small = await run(page, jobFor(style, 1920, 1080), 1920, 1080)
    const big = await run(page, jobFor(style, 3840, 2160), 3840, 2160)
    let diff = 0
    let n = 0
    for (let y = 10; y < 1070; y += 3)
      for (let x = 10; x < 1910; x += 3) {
        diff += Math.abs(at(small, x, y)[0] - block(big, x, y))
        n++
      }
    const sd = stats(small, 40, 40, 700, 320).sd
    check("the fiber is the same picture at 1920 and 3840 wide", diff / n < 0.25 * sd, `mean difference ${(diff / n).toFixed(2)} levels against a fiber sd of ${sd.toFixed(2)}`)
  }

  // --- determinism ------------------------------------------------------------------------
  const jobs = {
    defaults: jobFor([{ type: "paper" }], W, H, { bar: 52 }),
    widest: jobFor([{ type: "paper", shadow: 1, depth: 40, softness: 16, edge: 1, fiber: 0.2, quiet: 0 }], W, H, { bar: 52 }),
    scoped: jobFor([{ type: "paper", layers: "solid" }], W, H, { bar: 52 }),
  }
  const hashes = {}
  for (const [k, job] of Object.entries(jobs)) {
    const a = await run(page, job, W, H)
    const b = await run(page, job, W, H)
    hashes[k] = a.hash
    check(`${k}: the same bytes twice`, a.hash === b.hash, `${a.hash} vs ${b.hash}`)
  }
  {
    const other = await run(page, jobFor([{ type: "paper" }], W, H, { bar: 52, seed: 8 }), W, H)
    check("another seed moves the fiber", other.hash !== hashes.defaults)
    const fresh = await launch()
    const p2 = await fresh.newPage()
    await p2.addScriptTag({ content: bundle })
    await p2.evaluate(PAGE_HELPERS)
    const off = []
    for (const [k, job] of Object.entries(jobs)) {
      const r = await run(p2, job, W, H)
      if (r.hash !== hashes[k]) off.push(`${k} ${hashes[k]} vs ${r.hash}`)
    }
    await fresh.close()
    check(`all ${Object.keys(jobs).length} outputs byte-identical in a fresh browser`, off.length === 0, off.join(", "))
  }

  if (bench) {
    const chains = {
      "invert (fixture, 1 point pass, 3 taps)": [{ type: "invert" }],
      "invert scoped (reads the G-buffer)": [{ type: "invert", layers: "solid" }],
      "paper defaults": [{ type: "paper" }],
      "paper widest": [{ type: "paper", shadow: 1, depth: 40, softness: 16, edge: 1, fiber: 0.2, quiet: 0 }],
    }
    console.log(`\nspeed (median of 5 after a warm-up; runChain is the GPU part; load ${fs.readFileSync("/proc/loadavg", "utf8").trim()}):`)
    for (const [w, h] of [
      [1920, 1080],
      [3840, 2160],
    ]) {
      for (const [name, style] of Object.entries(chains)) {
        const job = jobFor(style, w, h, { bar: 52 })
        const t = await page.evaluate(
          ({ job, w, h, sheets }) => {
            const px = window.flat(w, h, 160)
            const g = window.ids(w, h, sheets)
            const first = window.scootGl.runChain(px.slice(), w, h, job, g)
            const xs = []
            for (let i = 0; i < 5; i++) xs.push(window.scootGl.runChain(px.slice(), w, h, job, g).ms)
            xs.sort((a, b) => a - b)
            return { compile: first.compileMs, ms: xs[2], min: xs[0], max: xs[4] }
          },
          { job, w, h, sheets: SHEETS },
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
