#!/usr/bin/env node
// Check the quantize style stage (src/wallpaper/chain/stages/quantize.ts) in
// the bake's browser (headless Chromium, WebGL on SwiftShader) against its
// CPU model (tests/chain/quantize-model.ts). Not run in CI (it needs a
// browser); run it after touching the stage.
//
//   NODE_PATH=/path/to/node_modules node scripts/quantize-check.cjs [--no-bench]
//
// It checks:
//
// - every mode (roles at 2, 4 and 8 colors; a ramp at 2 and 16 steps; a
//   ramp running dark to light and light to dark; a 3-role ramp in 5 steps;
//   a ramp that turns back) under every dither (none,
//   bayer4, bayer8, ign, blue) at cells 1 and 3, against the model: every
//   output pixel is one of the stage's colors, and a pixel differs only where
//   its fraction lies within float error of its threshold (none has, on
//   SwiftShader);
// - linear light: a flat sRGB 128 grey between black and white turns white
//   on the linear share (21.6%) of a 64 x 64 tile, not on half of it; and
//   flat greys along a 3-role ramp (steps unevenly spaced in lightness, run
//   both ways) keep their mean luminance;
// - spread 0 equals dither none; quiet 1 keeps the bar band undithered;
//   a cell of 4 design px is constant over 4 x 4 px blocks at k = 1;
// - the seed moves the pattern; the same seed gives the same bytes, also in
//   a fresh browser;
// - speed (unless --no-bench): runChain ms at 1920x1080 and 3840x2160 for
//   each mode (median of 5 after a warm-up), beside a 3-tap fixture stage
//   (invert: a point-wise pass with no taps of its own) for scale; and the
//   browser's resident memory while a 4K run repeats ten times.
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
  const { quantizeModel } = await import("../tests/chain/quantize-model.ts")
  const { hexToOklab } = await import("../src/tokens/color.ts")
  const lin = (v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)
  const { styleJob } = await import("../src/wallpaper/chain/job.ts")
  const { validateSpec } = await import("../src/wallpaper/spec.ts")
  registerFixtureStages()
  const bundle = await glBundle(FIXTURE_PAGE)

  const roles = { ink: "#101418", paper: "#f2ede4", accent: "#e0a458", ground: "#1a2030", near: "#3a4a60", horizon: "#c08060", glow: "#ff7a3d", "sky-top": "#203a5c", black: "#000000", white: "#ffffff" }
  const jobFor = (style, w, h, { bar = 0, seed = 7 } = {}) => {
    const v = validateSpec({ version: 1, seed, grain: 0, layers: [{ type: "sky" }], style })
    if (!v.spec) throw new Error(v.errors.join("; "))
    const W = 1920
    const H = Math.round((h * W) / w)
    return styleJob(v.spec.style, {
      color: (c) => roles[c] ?? "#808080",
      x: (p) => (typeof p === "number" ? p * W : W / 2),
      y: (p) => (typeof p === "number" ? p * H : p === "bar" ? bar : H / 2),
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
    // Every 8-bit level of a smooth field, plus a hash: gradients in x and y, blue by a ramp of both.
    window.testImage = (w, h) => {
      const px = new Uint8Array(w * h * 4)
      for (let y = 0; y < h; y++)
        for (let x = 0; x < w; x++) {
          const i = (y * w + x) * 4
          px[i] = Math.round((x * 255) / Math.max(1, w - 1))
          px[i + 1] = Math.round((y * 255) / Math.max(1, h - 1))
          px[i + 2] = (x + 2 * y) & 255
          px[i + 3] = 255
        }
      return px
    }
    window.flat = (w, h, r, g, b) => {
      const px = new Uint8Array(w * h * 4)
      for (let i = 0; i < px.length; i += 4) (px[i] = r), (px[i + 1] = g), (px[i + 2] = b), (px[i + 3] = 255)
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
  /** Run a job over an image the page builds (`image`: "test" or [r, g, b] flat); returns input, output and hash. */
  const run = (pg, job, w, h, image = "test") =>
    pg.evaluate(
      ({ job, w, h, image }) => {
        const input = image === "test" ? window.testImage(w, h) : window.flat(w, h, ...image)
        const out = input.slice()
        window.scootGl.runChain(out, w, h, job)
        return { input: Array.from(input), out: Array.from(out), hash: window.hash(out) }
      },
      { job, w, h, image },
    )

  // --- the model, every mode and dither ------------------------------------------
  const W = 257
  const H = 129
  const modes = {
    roles2: { roles: ["ink", "paper"] },
    roles4: { roles: ["ground", "near", "horizon", "paper"] },
    roles8: { roles: ["ink", "paper", "accent", "ground", "near", "horizon", "glow", "sky-top"] },
    ramp2: { ramp: ["ink", "paper"], steps: 2 },
    ramp16: { ramp: ["ink", "accent", "paper"], steps: 16 },
    rampDown: { ramp: ["paper", "glow", "ink"], steps: 5 },
    ramp3: { ramp: ["ink", "accent", "paper"], steps: 5 },
    rampBack: { ramp: ["ink", "paper", "ink"], steps: 5 },
  }
  const hashes = {}
  const jobs = {}
  for (const [mname, m] of Object.entries(modes))
    for (const dither of ["none", "bayer4", "bayer8", "ign", "blue"])
      for (const cell of [1, 3]) {
        if (dither === "none" && cell === 3) continue
        const key = `${mname}/${dither}/cell${cell}`
        const job = jobFor([{ type: "quantize", ...m, dither, cell, spread: 1 }], W, H)
        jobs[key] = job
        const r = await run(page, job, W, H)
        hashes[key] = r.hash
        const st = job.stages[0]
        const colors = new Set()
        const col = st.uniforms.col
        for (let i = 0; i < (st.uniforms.mode === 1 ? st.uniforms.n : st.uniforms.n); i++) colors.add([0, 1, 2].map((k) => Math.round(col[i * 3 + k] * 255)).join(","))
        let foreign = 0
        let differ = 0
        let real = 0
        for (let y = 0; y < H; y++)
          for (let x = 0; x < W; x++) {
            const i = (y * W + x) * 4
            const got = [r.out[i], r.out[i + 1], r.out[i + 2]]
            if (!colors.has(got.join(","))) foreign++
            const want = quantizeModel(st.uniforms, st.seed, [r.input[i] / 255, r.input[i + 1] / 255, r.input[i + 2] / 255], x, y).out.map((v) => Math.round(v * 255))
            if (want.join(",") !== got.join(",")) {
              differ++
              const md = quantizeModel(st.uniforms, st.seed, [r.input[i] / 255, r.input[i + 1] / 255, r.input[i + 2] / 255], x, y)
              // A flip is float error when the fraction sits on its threshold (or, for roles, two colors are near-equidistant).
              if (Math.abs(md.t - md.thr) > 2e-3 && dither !== "none") real++
            }
          }
        const share = differ / (W * H)
        check(`${key}: only the stage's colors, ${differ} px off the model (${(share * 100).toFixed(3)}%)`, foreign === 0 && share <= 0.002 && real === 0, `${foreign} foreign, ${real} off by more than float error`)
      }

  // --- linear light ---------------------------------------------------------------
  for (const dither of ["bayer8", "ign", "blue"]) {
    const job = jobFor([{ type: "quantize", roles: ["black", "white"], dither }], 64, 64)
    const r = await run(page, job, 64, 64, [128, 128, 128])
    let white = 0
    for (let i = 0; i < r.out.length; i += 4) if (r.out[i] === 255) white++
    const share = white / 4096
    const lin = ((128 / 255 + 0.055) / 1.055) ** 2.4
    const tol = dither === "ign" ? 0.02 : 1 / 64
    check(`linear light, ${dither}: sRGB 128 between black and white is ${(share * 100).toFixed(2)}% white (linear ${(lin * 100).toFixed(2)}%)`, Math.abs(share - lin) <= tol)
  }

  // A ramp of 3 roles, whose 5 steps are not evenly spaced in lightness (0.19,
  // 0.47, 0.76, 0.85, 0.95): a flat grey's dithered mean luminance is its two
  // steps mixed to the grey's linear share between their real lightness.
  {
    const lum = (c) => 0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
    for (const ramp of [modes.ramp3.ramp, [...modes.ramp3.ramp].reverse()]) {
      const job = jobFor([{ type: "quantize", ramp, steps: 5, dither: "blue" }], 64, 64)
      const col = job.stages[0].uniforms.col
      const steps = [0, 1, 2, 3, 4].map((j) => {
        const c = [0, 1, 2].map((k) => col[j * 3 + k])
        return { L: hexToOklab("#" + c.map((v) => Math.round(v * 255).toString(16).padStart(2, "0")).join("")).L, y: lum(c) }
      })
      const worst = []
      for (const v of [51, 89, 128, 166, 204]) {
        const r = await run(page, job, 64, 64, [v, v, v])
        let sum = 0
        for (let i = 0; i < r.out.length; i += 4) sum += lum([r.out[i] / 255, r.out[i + 1] / 255, r.out[i + 2] / 255])
        const L = hexToOklab("#" + v.toString(16).padStart(2, "0").repeat(3)).L
        const lo = steps.filter((p) => p.L <= L).sort((a, b) => b.L - a.L)[0]
        const hi = steps.filter((p) => p.L > L).sort((a, b) => a.L - b.L)[0]
        const t = (L ** 3 - lo.L ** 3) / (hi.L ** 3 - lo.L ** 3)
        worst.push(Math.abs(sum / 4096 - (lo.y + t * (hi.y - lo.y))))
      }
      const max = Math.max(...worst)
      check(`linear light, a 3-role ramp ${ramp.join(" > ")} in 5 steps: grey 51..204 keeps its mean luminance (worst off by ${max.toFixed(5)})`, max < 0.002)
    }
  }

  // --- spread, quiet, cell, seed ---------------------------------------------------
  {
    const a = await run(page, jobFor([{ type: "quantize", ...modes.roles4, dither: "blue", spread: 0 }], W, H), W, H)
    const b = await run(page, jobFor([{ type: "quantize", ...modes.roles4, dither: "none" }], W, H), W, H)
    let diff = 0
    for (let i = 0; i < a.out.length; i += 4) if (a.out[i] !== b.out[i] || a.out[i + 1] !== b.out[i + 1] || a.out[i + 2] !== b.out[i + 2]) diff++
    check(`roles at spread 0 equal dither none (${diff} px of ${W * H} differ)`, diff === 0)
    const c = await run(page, jobFor([{ type: "quantize", ...modes.ramp16, dither: "blue", spread: 0 }], W, H), W, H)
    const d = await run(page, jobFor([{ type: "quantize", ...modes.ramp16, dither: "none" }], W, H), W, H)
    let diff2 = 0
    for (let i = 0; i < c.out.length; i++) if (c.out[i] !== d.out[i]) diff2++
    check(`a ramp at spread 0 equals dither none (${diff2} bytes differ)`, diff2 === 0)
  }
  {
    const bar = 400 // design px: rows 0..53 at this width
    const job = jobFor([{ type: "quantize", ...modes.ramp16, dither: "blue", quiet: 1 }], W, H, { bar })
    const r = await run(page, job, W, H)
    const hard = await run(page, jobFor([{ type: "quantize", ...modes.ramp16, dither: "none" }], W, H), W, H)
    const k = W / 1920
    let bandOff = 0
    let below = 0
    for (let i = 0; i < r.out.length; i += 4) {
      const y = Math.floor((i >> 2) / W)
      const py = (y + 0.5) / k
      const same = r.out[i] === hard.out[i] && r.out[i + 1] === hard.out[i + 1] && r.out[i + 2] === hard.out[i + 2]
      if (py <= bar && !same) bandOff++
      if (py > bar + 24 && !same) below++
    }
    check(`quiet 1 keeps the bar band undithered (${bandOff} px dithered there), the rest dithered (${below} px)`, bandOff === 0 && below > W * 10)
  }
  {
    const w = 1920
    const h = 64
    const job = jobFor([{ type: "quantize", roles: ["black", "white"], dither: "blue", cell: 4 }], w, h)
    const r = await run(page, job, w, h, [128, 128, 128])
    let broken = 0
    for (let y = 0; y < h; y++)
      for (let x = 0; x < w; x++) if (r.out[(y * w + x) * 4] !== r.out[((y - (y % 4)) * w + (x - (x % 4))) * 4]) broken++
    check(`cell 4 at k = 1 is constant over 4 x 4 blocks (${broken} px break it)`, broken === 0)
    const job3 = jobFor([{ type: "quantize", roles: ["black", "white"], dither: "blue", cell: 3 }], 2560, 64)
    check(`cell 3 design px at 2560 wide is ${job3.stages[0].uniforms.cell} output px`, job3.stages[0].uniforms.cell === 4)
  }
  {
    const a = await run(page, jobFor([{ type: "quantize", ...modes.roles4, dither: "blue" }], W, H, { seed: 7 }), W, H)
    const b = await run(page, jobFor([{ type: "quantize", ...modes.roles4, dither: "blue" }], W, H, { seed: 8 }), W, H)
    const c = await run(page, jobFor([{ type: "quantize", ...modes.roles4, dither: "blue" }], W, H, { seed: 7 }), W, H)
    check("the seed moves the pattern; the same seed repeats it", a.hash !== b.hash && a.hash === c.hash)
  }

  // --- determinism in a fresh browser -----------------------------------------------
  {
    const fresh = await launch()
    const p2 = await fresh.newPage()
    await p2.addScriptTag({ content: bundle })
    await p2.evaluate(PAGE_HELPERS)
    const off = []
    for (const [key, job] of Object.entries(jobs)) {
      const r = await run(p2, job, W, H)
      if (r.hash !== hashes[key]) off.push(`${key} ${hashes[key]} vs ${r.hash}`)
    }
    await fresh.close()
    check(`all ${Object.keys(jobs).length} outputs byte-identical in a fresh browser`, off.length === 0, off.join(", ") || `e.g. roles4/blue/cell1 ${hashes["roles4/blue/cell1"]}`)
  }

  if (bench) {
    const chains = {
      "invert (fixture, 1 point pass, 3 taps)": [{ type: "invert" }],
      "quantize roles 2, none": [{ type: "quantize", ...modes.roles2, dither: "none" }],
      "quantize roles 2, blue": [{ type: "quantize", ...modes.roles2, dither: "blue" }],
      "quantize roles 4, blue": [{ type: "quantize", ...modes.roles4, dither: "blue" }],
      "quantize roles 4, bayer8": [{ type: "quantize", ...modes.roles4, dither: "bayer8" }],
      "quantize roles 8, blue": [{ type: "quantize", ...modes.roles8, dither: "blue" }],
      "quantize ramp 16, none": [{ type: "quantize", ...modes.ramp16, dither: "none" }],
      "quantize ramp 16, blue": [{ type: "quantize", ...modes.ramp16, dither: "blue" }],
      "quantize ramp 16, ign": [{ type: "quantize", ...modes.ramp16, dither: "ign" }],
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
            const px = window.testImage(w, h)
            const first = window.scootGl.runChain(px.slice(), w, h, job)
            const xs = []
            for (let i = 0; i < 5; i++) xs.push(window.scootGl.runChain(px.slice(), w, h, job).ms)
            xs.sort((a, b) => a - b)
            return { compile: first.compileMs, ms: xs[2], min: xs[0], max: xs[4] }
          },
          { job, w, h },
        )
        console.log(`  ${w}x${h}  ${name.padEnd(34)} runChain ${t.ms.toFixed(1)} ms (min ${t.min.toFixed(1)}, max ${t.max.toFixed(1)}; first compile ${t.compile.toFixed(0)} ms)`)
      }
    }
    await browser.close()
    // Memory at 4K, as style-check.cjs measures it: the browser's processes' resident memory.
    const pids = () => {
      const root = process.pid
      const parent = new Map()
      for (const p of fs.readdirSync("/proc").filter((d) => /^\d+$/.test(d))) {
        try {
          const stat = fs.readFileSync(`/proc/${p}/stat`, "utf8")
          parent.set(Number(p), Number(stat.slice(stat.lastIndexOf(")") + 2).split(" ")[1]))
        } catch {
          /* gone */
        }
      }
      const out = new Set([root])
      let grew = true
      while (grew) {
        grew = false
        for (const [p, pp] of parent) if (out.has(pp) && !out.has(p)) (out.add(p), (grew = true))
      }
      out.delete(root)
      return [...out]
    }
    const rss = () => {
      let kb = 0
      for (const p of pids()) {
        try {
          const m = /VmRSS:\s+(\d+)/.exec(fs.readFileSync(`/proc/${p}/status`, "utf8"))
          if (m) kb += Number(m[1])
        } catch {
          /* gone */
        }
      }
      return kb / 1024
    }
    for (const [name, style] of [
      ["invert (fixture)", [{ type: "invert" }]],
      ["quantize roles 8, blue", chains["quantize roles 8, blue"]],
    ]) {
      const job = jobFor(style, 3840, 2160, { bar: 52 })
      const b = await launch()
      const p = await b.newPage()
      await p.addScriptTag({ content: bundle })
      await p.evaluate(() => {
        const c = document.createElement("canvas")
        c.width = 3840
        c.height = 2160
        const ctx = c.getContext("2d")
        ctx.fillStyle = "#304050"
        ctx.fillRect(0, 0, 3840, 2160)
        ctx.getImageData(0, 0, 1, 1)
        window.c4k = c
        window.scootGl.glAvailable()
      })
      await new Promise((res) => setTimeout(res, 500))
      const idle = rss()
      let peak = idle
      const timer = setInterval(() => (peak = Math.max(peak, rss())), 10)
      const once = () => p.evaluate(({ job }) => window.scootGl.styleCanvas(window.c4k, job), { job })
      await once()
      const first = Math.max(peak, rss())
      for (let i = 0; i < 9; i++) await once()
      clearInterval(timer)
      peak = Math.max(peak, rss())
      console.log(`  memory at 3840x2160, ${name}: idle ${idle.toFixed(0)} MB, peak after 1 run +${(first - idle).toFixed(0)} MB, after 10 runs +${(peak - idle).toFixed(0)} MB`)
      await b.close()
    }
  } else await browser.close()

  console.log(failures ? `\nFAIL: ${failures} check(s)` : "\nok: every check passed")
  process.exit(failures ? 1 : 0)
}

main().catch((e) => {
  console.error(e)
  process.exit(1)
})
