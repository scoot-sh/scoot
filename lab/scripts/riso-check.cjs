#!/usr/bin/env node
// Check the riso style stage (src/wallpaper/chain/stages/riso.ts) in the
// bake's browser (headless Chromium, WebGL on SwiftShader). Not run in CI (it
// needs a browser); run it after touching the stage.
//
//   CHROME=/path/to/chromium node scripts/riso-check.cjs [--no-bench]
//
// Inputs are drawn here, in design px over a 1920 x 1080 canvas, with colors
// printed by the stage's own CPU mirror (riso.ts print). At 960x540 (k = 0.5)
// unless said otherwise (the screens at 1920x1080), it checks:
//
// - the GPU print matches the CPU mirror: a duotone (offset 0, rotate 0,
//   grain 0, screen none) of bands of paper, each ink, their overprint and a
//   half tone gives each band back (both mixings), and blue over yellow in
//   km prints green; with tone fit, a black-to-white ramp prints as the
//   mirror's fitted separation, black as the darkest overprint, white as
//   the paper; three inks with one repeated or a few levels off (merged
//   onto its plate) or alike (a lighter blue) print as the mirror's
//   separation, each flat patch flat; frostline's mid and black stay two
//   plates and give back a picture printed in them to within 24 levels,
//   as the CPU does;
// - alike inks print no seams: a smooth gradient through three inks, two
//   of them alike (blue and blue 3 or 5 levels off or a lighter blue,
//   coral and a red near it, afterglow's near-blacks, frostline's mid and
//   black), misregistered by 3 design px, has no pixel whose second
//   difference exceeds 6 levels;
// - misregistration: over a square printed in both inks, the key plate (the
//   first ink) stays on the square and the second plate shifts out of it,
//   leaving an ink-only sliver about offset design px wide on each side;
//   offset 0 leaves none; rotate turns a plate about the centre, so a
//   square at the centre barely moves and one near a corner does;
// - the screens: a flat half tone prints as specks of solid ink and bare
//   paper (grain, a blue-noise map) or dots (dots), keeping the average in
//   linear light;
// - grain mottles a solid, and grain 0 leaves it even;
// - quiet 1 prints the bar band with no screen and no grain (byte for byte
//   as screen none, grain 0), quiet 0 keeps them there;
// - an ink of the paper's own color prints nothing, and nothing breaks;
// - the same picture at two sizes: at 1920 and 3840 wide, the misregistered
//   sliver's area in design px and the speck screen (2 x 2 blocks of the
//   larger) agree;
// - the same bytes twice, and in a fresh browser; another seed moves the
//   plates and the screen;
// - speed (unless --no-bench): runChain ms at 1920x1080 and 3840x2160 for
//   riso at its defaults, its widest and as a duotone, beside the invert
//   fixture (a 3-tap pass), for the cost model's taps.
//
// CHROME names a Chromium binary if Playwright's own is not installed.
// Exits 1 on any failure.

const fs = require("node:fs")
const path = require("node:path")
const { glBundle, launch } = require("./bake.cjs")

const FIXTURE_PAGE = path.join(__dirname, "..", "tests", "chain", "fixture-page.ts")
// cyan and magenta stand in for blue 3 and 5 levels off (merged onto blue's plate), green for a
// lighter blue (alike, so pulled toward blue's coverage, but a plate of its own), star for a red near coral.
const ROLES = { paper: "#f4efe4", blue: "#2a5bd7", accent: "#ff6b5a", yellow: "#f2c230", ink: "#1b2330", ground: "#141615", red: "#e0533f", cyan: "#2d58d4", magenta: "#2f60d2", green: "#3366cc", star: "#e3503c" }
// afterglow's paper, near-blacks and red (its derived roles), for the near-black near-repeats it ships.
const AFTERGLOW = { paper: "#f7f5f2", ground: "#010202", black: "#000000", near: "#050605", red: "#ff7a6b" }
// frostline's paper, mid and black: two dark inks that look different, so two plates.
const FROSTLINE = { paper: "#f8fafd", mid: "#35313f", black: "#000000" }
const rgb = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255)

async function main() {
  const bench = !process.argv.includes("--no-bench")
  const { registerFixtureStages } = await import("../tests/chain/fixture-stages.ts")
  const { styleJob } = await import("../src/wallpaper/chain/job.ts")
  const { validateSpec } = await import("../src/wallpaper/spec.ts")
  const { print, separate } = await import("../src/wallpaper/chain/stages/riso.ts")
  registerFixtureStages()
  const bundle = await glBundle(FIXTURE_PAGE)

  const PAPER = rgb(ROLES.paper)
  const BLUE = rgb(ROLES.blue)
  const CORAL = rgb(ROLES.accent)
  const YELLOW = rgb(ROLES.yellow)
  const to8 = (c) => c.map((v) => Math.round(v * 255))

  /** A job at w x h; the bar band ends at `bar` design px. */
  const jobFor = (style, w, h, { bar = 0, seed = 7, roles = ROLES } = {}) => {
    const v = validateSpec({ version: 1, seed, grain: 0, layers: [{ type: "sky" }], style })
    if (!v.spec) throw new Error(v.errors.join("; "))
    const W = 1920
    const H = Math.round((h * W) / w)
    return styleJob(v.spec.style, {
      color: (c) => roles[c] ?? "#808080",
      x: () => W / 2,
      y: () => H / 2,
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
    // An image: a background color, then rectangles in design px (k output px per design px), later over earlier.
    window.paint = (w, h, bg, rects) => {
      const k = w / 1920
      const px = new Uint8Array(w * h * 4)
      for (let i = 0; i < px.length; i += 4) {
        px[i] = bg[0]
        px[i + 1] = bg[1]
        px[i + 2] = bg[2]
        px[i + 3] = 255
      }
      for (const r of rects)
        for (let y = Math.round(r.y0 * k); y < Math.min(h, Math.round(r.y1 * k)); y++)
          for (let x = Math.round(r.x0 * k); x < Math.min(w, Math.round(r.x1 * k)); x++) {
            const i = (y * w + x) * 4
            px[i] = r.c[0]
            px[i + 1] = r.c[1]
            px[i + 2] = r.c[2]
          }
      return px
    }
    // A gradient: red rises left to right, blue falls, green falls toward the right more steeply lower down.
    window.gradient = (w, h) => {
      const px = new Uint8Array(w * h * 4)
      for (let y = 0; y < h; y++)
        for (let x = 0; x < w; x++) {
          const t = x / (w - 1)
          const u = y / (h - 1)
          px.set([Math.round(255 * t), Math.round(255 * (0.3 + 0.6 * u * (1 - t))), Math.round(255 * (1 - 0.7 * t)), 255], (y * w + x) * 4)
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
  /** Run a job over an image (bg and rects, 0..255 colors); returns the output and its hash. */
  const run = async (pg, job, w, h, bg, rects = []) => {
    const r = await pg.evaluate(
      ({ job, w, h, bg, rects }) => {
        const out = bg === "gradient" ? window.gradient(w, h) : window.paint(w, h, bg, rects)
        window.scootGl.runChain(out, w, h, job)
        let t = ""
        for (let i = 0; i < out.length; i += 0x8000) t += String.fromCharCode.apply(null, out.subarray(i, i + 0x8000))
        return { out: btoa(t), hash: window.hash(out) }
      },
      { job, w, h, bg, rects },
    )
    return { out: new Uint8Array(Buffer.from(r.out, "base64")), hash: r.hash, w, h }
  }
  /** The pixel at design point (dx, dy). */
  const at = (r, dx, dy) => {
    const k = r.w / 1920
    const i = (Math.floor(dy * k) * r.w + Math.floor(dx * k)) * 4
    return [r.out[i], r.out[i + 1], r.out[i + 2]]
  }
  const dist = (a, b) => Math.max(...a.map((v, i) => Math.abs(v - b[i])))
  /** Pixels of a design-px rectangle within `tol` of color c, as design px squared. */
  const area = (r, c, tol, x0 = 0, y0 = 0, x1 = 1920, y1 = r.h * (1920 / r.w)) => {
    const k = r.w / 1920
    let n = 0
    for (let y = Math.ceil(y0 * k); y < Math.floor(y1 * k); y++)
      for (let x = Math.ceil(x0 * k); x < Math.floor(x1 * k); x++) {
        const i = (y * r.w + x) * 4
        if (Math.abs(r.out[i] - c[0]) <= tol && Math.abs(r.out[i + 1] - c[1]) <= tol && Math.abs(r.out[i + 2] - c[2]) <= tol) n++
      }
    return n / (k * k)
  }
  const lin = (v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)
  /** Mean linear R, G, B and the sd of R (0..255) over a design-px rectangle. */
  const stats = (r, x0, y0, x1, y1) => {
    const k = r.w / 1920
    const m = [0, 0, 0]
    let s = 0
    let s2 = 0
    let n = 0
    for (let y = Math.ceil(y0 * k); y < Math.floor(y1 * k); y++)
      for (let x = Math.ceil(x0 * k); x < Math.floor(x1 * k); x++) {
        const i = (y * r.w + x) * 4
        for (let c = 0; c < 3; c++) m[c] += lin(r.out[i + c] / 255)
        s += r.out[i]
        s2 += r.out[i] * r.out[i]
        n++
      }
    return { lin: m.map((v) => v / n), sd: Math.sqrt(Math.max(0, s2 / n - (s / n) ** 2)) }
  }

  const W = 960
  const H = 540
  // A duotone in blue and coral, separating each pixel exactly (no tone fit).
  const DUO = { offset: 0, rotate: 0, grain: 0, screen: "none", tone: "exact", inks: ["blue", "accent"] }
  const P8 = to8(PAPER)

  // --- the GPU print matches the CPU mirror -----------------------------------------------
  for (const mixing of ["multiply", "km"]) {
    const inks = [BLUE, CORAL]
    const bands = [
      ["paper", [0, 0]],
      ["blue", [1, 0]],
      ["coral", [0, 1]],
      ["overprint", [1, 1]],
      ["half tone", [0.5, 0.3]],
    ]
    const rects = bands.map(([, cov], j) => ({ x0: j * 384, y0: 0, x1: (j + 1) * 384, y1: 1080, c: to8(print(PAPER, inks, cov, mixing)) }))
    const r = await run(page, jobFor([{ type: "riso", ...DUO, inks: ["blue", "accent"], mixing }], W, H), W, H, P8, rects)
    const worst = Math.max(...bands.map((_, j) => dist(at(r, j * 384 + 192, 540), rects[j].c)))
    check(`${mixing}: a duotone gives back a picture printed in its inks`, worst <= 3, `worst ${worst} levels over ${bands.map(([n]) => n).join(", ")}`)
  }
  {
    const green = to8(print(PAPER, [BLUE, YELLOW], [1, 1], "km"))
    const r = await run(page, jobFor([{ type: "riso", ...DUO, inks: ["blue", "yellow"] }], W, H), W, H, P8, [{ x0: 400, y0: 200, x1: 1500, y1: 900, c: green }])
    const c = at(r, 960, 540)
    check("km: blue over yellow prints green", c[1] > c[0] + 50 && c[1] > c[2] + 12 && dist(c, green) <= 3, `${c.join(",")} (CPU ${green.join(",")})`)
  }
  {
    // tone fit: a grey ramp from black to white prints as the CPU's fitted separation, black as
    // the darkest overprint and white as the paper.
    const greys = [0, 0.1, 0.25, 0.5, 0.75, 1]
    const rects = greys.map((g, j) => ({ x0: j * 320, y0: 0, x1: (j + 1) * 320, y1: 1080, c: to8([g, g, g]) }))
    const want = greys.map((g, j) => to8(print(PAPER, [BLUE, CORAL], separate(rects[j].c.map((v) => v / 255), PAPER, [BLUE, CORAL], "km", "fit"), "km")))
    const r = await run(page, jobFor([{ type: "riso", ...DUO, tone: "fit" }], W, H), W, H, P8, rects)
    const worst = Math.max(...greys.map((_, j) => dist(at(r, j * 320 + 160, 540), want[j])))
    const ends = dist(at(r, 160, 540), to8(print(PAPER, [BLUE, CORAL], [1, 1], "km"))) <= 3 && dist(at(r, 5 * 320 + 160, 540), P8) <= 3
    check("tone fit: a black-to-white ramp prints as the CPU's fitted separation, from the overprint to the paper", worst <= 3 && ends, `worst ${worst} levels`)
  }

  // --- a repeated ink, and a near-repeat -----------------------------------------------------
  {
    // 48 colors in an 8 x 6 grid, each separated on the GPU and on the CPU mirror. An ink that repeats
    // an earlier one, or is a few levels off it, merges onto its plate; a lighter blue keeps a plate of
    // its own, pulled toward the first's coverage, so fp32 does not flip pixels between the two.
    const grid = []
    for (let j = 0; j < 48; j++) {
      const t = j / 47
      grid.push([Math.round(255 * t), Math.round(255 * ((j * 37) % 48) / 47), Math.round(255 * (1 - t * 0.6))])
    }
    const rects = grid.map((c, j) => ({ x0: (j % 8) * 240, y0: Math.floor(j / 8) * 180, x1: (j % 8) * 240 + 240, y1: Math.floor(j / 8) * 180 + 180, c }))
    for (const [name, roles] of [
      ["blue, coral, blue", ["blue", "accent", "blue"]],
      ["blue, blue, blue", ["blue", "blue", "blue"]],
      ["blue, coral, a blue 3 levels off (as cyan)", ["blue", "accent", "cyan"]],
      ["blue, coral, a lighter blue (as green)", ["blue", "accent", "green"]],
    ]) {
      const inks = roles.map((x) => rgb(ROLES[x]))
      for (const tone of ["fit", "exact"]) {
        const r = await run(page, jobFor([{ type: "riso", ...DUO, inks: roles, tone, mixing: "km" }], W, H), W, H, P8, rects)
        let worst = 0
        let speck = 0
        rects.forEach((q, j) => {
          const want = to8(print(PAPER, inks, separate(q.c.map((v) => v / 255), PAPER, inks, "km", tone), "km"))
          const cx = q.x0 + 120
          const cy = q.y0 + 90
          worst = Math.max(worst, dist(at(r, cx, cy), want))
          // A flat patch prints flat: no pixel of its middle differs from its centre.
          for (let dy = -60; dy <= 60; dy += 6) for (let dx = -80; dx <= 80; dx += 6) if (dist(at(r, cx + dx, cy + dy), at(r, cx, cy)) > 1) speck++
        })
        check(`${tone}: ${name} prints as the CPU's separation, each patch flat`, worst <= 3 && speck === 0, `worst ${worst} levels, ${speck} off-centre pixels`)
      }
    }
  }

  // --- two dark inks that look different -----------------------------------------------------
  {
    // frostline's mid and black print as two plates: a picture printed in them separates back, on
    // the GPU as on the CPU, to within the pull's cost (the README's 34 levels at worst; 21 here).
    const P = rgb(FROSTLINE.paper)
    const inks = [rgb(FROSTLINE.mid), rgb(FROSTLINE.black)]
    const covs = [[1, 0], [0, 1], [1, 1], [0.5, 0], [0, 0.5], [0.4, 0.7]]
    const rects = covs.map((cov, j) => ({ x0: j * 320, y0: 0, x1: j * 320 + 320, y1: 1080, c: to8(print(P, inks, cov, "km")) }))
    const job = jobFor([{ type: "riso", ...DUO, inks: ["mid", "black"], mixing: "km" }], W, H, { roles: FROSTLINE })
    check("frostline's mid and black print as two plates", job.stages[0].uniforms.n === 2, `n ${job.stages[0].uniforms.n}`)
    const r = await run(page, job, W, H, to8(P), rects)
    let gpu = 0
    let back = 0
    rects.forEach((q) => {
      const got = at(r, q.x0 + 160, 540)
      gpu = Math.max(gpu, dist(got, to8(print(P, inks, separate(q.c.map((v) => v / 255), P, inks, "km", "exact"), "km"))))
      back = Math.max(back, dist(got, q.c))
    })
    check("exact: frostline's mid and black give back a picture printed in them, as the CPU does", gpu <= 3 && back <= 24, `GPU vs CPU ${gpu} levels, vs the picture ${back} levels`)
    check("and the mid patch prints apart from the black one", dist(at(r, 160, 540), at(r, 480, 540)) > 30, `${at(r, 160, 540)} vs ${at(r, 480, 540)}`)
  }

  // --- alike inks print no seams ------------------------------------------------------------
  {
    // A smooth gradient, printed with the plates misregistered (offset 3) and no screen or grain:
    // where two alike inks traded coverage from pixel to pixel, the offset drew the trade as seams.
    // A seam pixel is one whose second difference across or down exceeds 6 levels.
    const GW = 960
    const GH = 180
    for (const [name, inks, roles] of [
      ["blue, coral and blue 3 levels off", ["blue", "accent", "cyan"], ROLES],
      ["blue, coral and blue 5 levels off", ["blue", "accent", "magenta"], ROLES],
      ["blue, coral and a lighter blue", ["blue", "accent", "green"], ROLES],
      ["coral, a red near it and blue", ["accent", "star", "blue"], ROLES],
      ["afterglow's ground, red and black", ["ground", "red", "black"], AFTERGLOW],
      ["afterglow's near, red and ground", ["near", "red", "ground"], AFTERGLOW],
      ["frostline's mid and black", ["mid", "black"], FROSTLINE],
    ]) {
      for (const tone of ["fit", "exact"]) {
        const r = await run(page, jobFor([{ type: "riso", offset: 3, rotate: 0, grain: 0, screen: "none", inks, tone, mixing: "km" }], GW, GH, { roles }), GW, GH, "gradient")
        let seams = 0
        const v = (x, y, c) => r.out[(y * GW + x) * 4 + c]
        for (let y = 10; y < GH - 10; y++)
          for (let x = 10; x < GW - 10; x++)
            for (let c = 0; c < 3; c++)
              if (Math.abs(2 * v(x, y, c) - v(x - 1, y, c) - v(x + 1, y, c)) > 6 || Math.abs(2 * v(x, y, c) - v(x, y - 1, c) - v(x, y + 1, c)) > 6) {
                seams++
                break
              }
        check(`${tone}: ${name}, misregistered, print a gradient with no seams`, seams === 0, `${seams} seam pixels`)
      }
    }
  }

  // --- misregistration ---------------------------------------------------------------------
  const OVER = to8(print(PAPER, [BLUE, CORAL], [1, 1], "multiply"))
  const B8 = to8(BLUE)
  const C8 = to8(CORAL)
  const SQ = { x0: 760, y0: 340, x1: 1160, y1: 740 }
  {
    const off = 6
    const r = await run(page, jobFor([{ type: "riso", ...DUO, mixing: "multiply", offset: off }], W, H), W, H, P8, [{ ...SQ, c: OVER }])
    const blueOnly = area(r, B8, 6)
    const coralOnly = area(r, C8, 6)
    const S = SQ.x1 - SQ.x0
    check("the second plate shifts out of the square: a coral-only sliver outside it", coralOnly >= 0.7 * S * off && coralOnly <= 1.6 * S * off, `${coralOnly.toFixed(0)} design px² for a ${S} px square at offset ${off} (expect ${(S * off).toFixed(0)} to ${(1.42 * S * off).toFixed(0)})`)
    check("and leaves a blue-only sliver inside it, as wide", Math.abs(blueOnly - coralOnly) <= 0.25 * coralOnly, `${blueOnly.toFixed(0)} vs ${coralOnly.toFixed(0)}`)
    const outsideBlue = area(r, B8, 30, 0, 0, 1920, SQ.y0 - 2) + area(r, OVER, 30, 0, 0, 1920, SQ.y0 - 2) + area(r, B8, 30, 0, SQ.y1 + 2, 1920, 1080) + area(r, OVER, 30, 0, SQ.y1 + 2, 1920, 1080)
    check("the key plate (the first ink) never moves", outsideBlue === 0, `${outsideBlue} design px² of blue above or below the square`)
    const still = await run(page, jobFor([{ type: "riso", ...DUO, mixing: "multiply", offset: 0 }], W, H), W, H, P8, [{ ...SQ, c: OVER }])
    check("offset 0 and rotate 0 leave the plates in register", area(still, C8, 6) === 0 && area(still, B8, 6) === 0)
  }
  {
    const centre = { x0: 940, y0: 520, x1: 980, y1: 560 }
    const corner = { x0: 1780, y0: 940, x1: 1820, y1: 980 }
    const r = await run(page, jobFor([{ type: "riso", ...DUO, mixing: "multiply", offset: 0, rotate: 1 }], W, H), W, H, P8, [
      { ...centre, c: OVER },
      { ...corner, c: OVER },
    ])
    const c = area(r, C8, 20, 900, 480, 1020, 600) + area(r, B8, 20, 900, 480, 1020, 600)
    const k = area(r, C8, 20, 1700, 880, 1900, 1060) + area(r, B8, 20, 1700, 880, 1900, 1060)
    check("rotate turns a plate about the centre: a corner square misregisters, the centre's barely", k > 400 && c < 0.1 * k, `${c.toFixed(0)} design px² off register at the centre, ${k.toFixed(0)} near the corner`)
  }

  // --- the screens keep the average ---------------------------------------------------------
  {
    const half = to8(print(PAPER, [BLUE, CORAL], [0.5, 0], "multiply"))
    // At full size (k = 1), so an 8 design px dot cell is 8 output px and its anti-aliased rim is a minority.
    const flat = await run(page, jobFor([{ type: "riso", ...DUO, mixing: "multiply" }], 1920, 1080), 1920, 1080, half)
    const want = stats(flat, 40, 40, 1880, 1040).lin
    for (const screen of ["grain", "dots"]) {
      const r = await run(page, jobFor([{ type: "riso", ...DUO, mixing: "multiply", screen, cell: screen === "dots" ? 8 : 4 }], 1920, 1080), 1920, 1080, half)
      const got = stats(r, 40, 40, 1880, 1040).lin
      const err = Math.max(...got.map((v, c) => Math.abs(v - want[c])))
      const solid = (area(r, P8, 12, 40, 40, 1880, 1040) + area(r, B8, 12, 40, 40, 1880, 1040)) / (1840 * 1000)
      check(`screen ${screen}: a half tone prints as solid ink and bare paper`, solid > (screen === "grain" ? 0.95 : 0.5), `${(solid * 100).toFixed(0)}% of pixels within 12 levels of paper or blue`)
      check(`screen ${screen}: the area keeps its average in linear light`, err < (screen === "grain" ? 0.02 : 0.08), `linear ${got.map((v) => v.toFixed(3)).join(",")} vs ${want.map((v) => v.toFixed(3)).join(",")}`)
    }
  }

  // --- grain ------------------------------------------------------------------------------
  {
    const style = (grain) => [{ type: "riso", ...DUO, mixing: "multiply", grain }]
    const even = await run(page, jobFor(style(0), W, H), W, H, B8)
    const mottled = await run(page, jobFor(style(1), W, H), W, H, B8)
    const e = stats(even, 40, 40, 1880, 1040)
    const m = stats(mottled, 40, 40, 1880, 1040)
    check("grain 0 leaves a solid even", e.sd < 0.5, `sd ${e.sd.toFixed(2)}`)
    check("grain mottles a solid, starving the ink (lighter on average)", m.sd > 4 && m.lin[0] > e.lin[0], `sd ${m.sd.toFixed(2)}, linear R ${m.lin[0].toFixed(3)} vs ${e.lin[0].toFixed(3)}`)
  }

  // --- quiet ------------------------------------------------------------------------------
  {
    const bar = 300
    const half = to8(print(PAPER, [BLUE, CORAL], [0.5, 0.4], "km"))
    const loud = { type: "riso", inks: ["blue", "accent"], offset: 3, rotate: 0.2, grain: 1, screen: "grain", cell: 2 }
    const r1 = await run(page, jobFor([{ ...loud, quiet: 1 }], W, H, { bar }), W, H, half)
    const r0 = await run(page, jobFor([{ ...loud, quiet: 0 }], W, H, { bar }), W, H, half)
    const plain = await run(page, jobFor([{ ...loud, grain: 0, screen: "none" }], W, H, { bar }), W, H, half)
    const rows = (r) => r.out.subarray(0, Math.floor(bar * (W / 1920)) * W * 4)
    const same = (a, b) => a.length === b.length && a.every((v, i) => v === b[i])
    check("quiet 1 prints the bar band with no screen and no grain", same(rows(r1), rows(plain)))
    check("quiet 0 keeps them there", !same(rows(r0), rows(plain)))
    check("below the band quiet changes nothing", stats(r1, 40, 500, 1880, 1040).sd > 20, `sd ${stats(r1, 40, 500, 1880, 1040).sd.toFixed(1)}`)
  }

  // --- an ink of the paper's own color ---------------------------------------------------------
  {
    const r = await run(page, jobFor([{ type: "riso", ...DUO, inks: ["paper", "blue"], mixing: "km" }], W, H), W, H, P8, [{ ...SQ, c: B8 }])
    const c = at(r, 960, 540)
    const p = at(r, 100, 100)
    check("an ink of the paper's color prints nothing, and the other still prints", dist(c, B8) <= 3 && dist(p, P8) <= 3, `square ${c.join(",")}, paper ${p.join(",")}`)
  }

  // --- the same picture at two sizes -----------------------------------------------------
  {
    const style = [{ type: "riso", ...DUO, mixing: "multiply", offset: 5, rotate: 0.3 }]
    const small = await run(page, jobFor(style, 1920, 1080), 1920, 1080, P8, [{ ...SQ, c: OVER }])
    const big = await run(page, jobFor(style, 3840, 2160), 3840, 2160, P8, [{ ...SQ, c: OVER }])
    const a = area(small, C8, 8)
    const b = area(big, C8, 8)
    check("the misregistration is the same at 1920 and 3840 wide", Math.abs(a - b) <= 0.08 * a, `coral-only ${a.toFixed(0)} vs ${b.toFixed(0)} design px²`)
  }
  {
    const half = to8(print(PAPER, [BLUE, CORAL], [0.5, 0], "multiply"))
    const style = [{ type: "riso", ...DUO, mixing: "multiply", screen: "grain", cell: 2 }]
    const small = await run(page, jobFor(style, 1920, 1080), 1920, 1080, half)
    const big = await run(page, jobFor(style, 3840, 2160), 3840, 2160, half)
    let diff = 0
    let n = 0
    for (let y = 10; y < 1070; y += 3)
      for (let x = 10; x < 1910; x += 3) {
        const i = (y * 1920 + x) * 4
        let v = 0
        for (const [ox, oy] of [[0, 0], [1, 0], [0, 1], [1, 1]]) v += big.out[((2 * y + oy) * 3840 + 2 * x + ox) * 4]
        diff += Math.abs(small.out[i] - v / 4)
        n++
      }
    check("the speck screen is the same picture at 1920 and 3840 wide", diff / n < 2, `mean difference ${(diff / n).toFixed(2)} levels`)
  }

  // --- determinism ------------------------------------------------------------------------
  const scene = [
    { x0: 0, y0: 600, x1: 1920, y1: 1080, c: B8 },
    { x0: 600, y0: 200, x1: 1300, y1: 800, c: OVER },
    { x0: 200, y0: 100, x1: 500, y1: 400, c: to8(print(PAPER, [BLUE, CORAL], [0.3, 0.7], "km")) },
  ]
  const jobs = {
    defaults: jobFor([{ type: "riso" }], W, H, { bar: 52 }),
    widest: jobFor([{ type: "riso", inks: ["blue", "accent", "yellow"], offset: 8, rotate: 1, grain: 1, screen: "dots", cell: 1, quiet: 0 }], W, H, { bar: 52 }),
    duotone: jobFor([{ type: "riso", ...DUO, inks: ["ink", "accent"], mixing: "multiply" }], W, H, { bar: 52 }),
  }
  const hashes = {}
  for (const [k, job] of Object.entries(jobs)) {
    const a = await run(page, job, W, H, P8, scene)
    const b = await run(page, job, W, H, P8, scene)
    hashes[k] = a.hash
    check(`${k}: the same bytes twice`, a.hash === b.hash, `${a.hash} vs ${b.hash}`)
  }
  {
    const other = await run(page, jobFor([{ type: "riso" }], W, H, { bar: 52, seed: 8 }), W, H, P8, scene)
    check("another seed moves the plates and the screen", other.hash !== hashes.defaults)
    const fresh = await launch()
    const p2 = await fresh.newPage()
    await p2.addScriptTag({ content: bundle })
    await p2.evaluate(PAGE_HELPERS)
    const off = []
    for (const [k, job] of Object.entries(jobs)) {
      const r = await run(p2, job, W, H, P8, scene)
      if (r.hash !== hashes[k]) off.push(`${k} ${hashes[k]} vs ${r.hash}`)
    }
    await fresh.close()
    check(`all ${Object.keys(jobs).length} outputs byte-identical in a fresh browser`, off.length === 0, off.join(", "))
  }

  if (bench) {
    const chains = {
      "invert (fixture, 1 point pass, 3 taps)": [{ type: "invert" }],
      "riso defaults": [{ type: "riso" }],
      "riso widest": [{ type: "riso", inks: ["blue", "accent", "yellow"], offset: 8, rotate: 1, grain: 1, screen: "dots", cell: 1, quiet: 0 }],
      "riso duotone": [{ type: "riso", ...DUO, inks: ["ink", "accent"], mixing: "multiply" }],
      "riso 3 inks, no grain or screen": [{ type: "riso", inks: ["blue", "accent", "yellow"], grain: 0, screen: "none" }],
    }
    console.log(`\nspeed (median of 5 after a warm-up; runChain is the GPU part; load ${fs.readFileSync("/proc/loadavg", "utf8").trim()}):`)
    for (const [w, h] of [
      [1920, 1080],
      [3840, 2160],
    ]) {
      for (const [name, style] of Object.entries(chains)) {
        const job = jobFor(style, w, h, { bar: 52 })
        const t = await page.evaluate(
          ({ job, w, h, bg, rects }) => {
            const px = window.paint(w, h, bg, rects)
            const first = window.scootGl.runChain(px.slice(), w, h, job)
            const xs = []
            for (let i = 0; i < 5; i++) xs.push(window.scootGl.runChain(px.slice(), w, h, job).ms)
            xs.sort((a, b) => a - b)
            return { compile: first.compileMs, ms: xs[2], min: xs[0], max: xs[4] }
          },
          { job, w, h, bg: P8, rects: scene },
        )
        console.log(`  ${w}x${h}  ${name.padEnd(36)} runChain ${t.ms.toFixed(1)} ms (min ${t.min.toFixed(1)}, max ${t.max.toFixed(1)}; first compile ${t.compile.toFixed(0)} ms)`)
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
