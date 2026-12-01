#!/usr/bin/env node
// Check the style chain's runner (src/wallpaper/chain/run.ts) in the bake's
// browser (headless Chromium, WebGL on SwiftShader): its passes against
// exact CPU expectations, its determinism, its speed and its memory.
// Not run in CI (it needs a browser); run it after touching
// src/wallpaper/chain/.
//
//   NODE_PATH=/path/to/node_modules node scripts/style-check.cjs [--no-bench]
//
// It bundles the fixture stages (tests/chain/fixture-stages.ts: invert,
// tint, speckle, posterize, boxblur, halfsoft) into the page and checks:
//
// - exactness: a chain at mix 0 or an invert by 0 returns the input's bytes;
//   invert by 1 returns 255 - x; tint, a merged tint + invert, a box blur
//   (with its stored intermediate) and a region match a CPU model within one
//   level; the alpha channel passes through; the bar band's quiet leaves the
//   band untouched at quiet 1;
// - seeding: a stage's noise follows its seed;
// - refusals: a uniform a stage declares but is not given, and a stage that
//   reads the G-buffer run without one, throw a sentence (the G-buffer
//   itself is scripts/gbuffer-check.cjs's);
// - a pass that does not compile (the `broken` fixture) throws a sentence
//   naming its stages, twice in a row (its material is not kept), leaves the
//   pixels as they were, and a bake's rasterize encodes nothing; every
//   registered stage, twice in one chain (two point-wise ones in one merged
//   pass), compiles;
// - a new pass's 4 x 4 warm-up makes no kept target or input texture (it
//   leaves the full-size ones it would otherwise have evicted);
// - determinism: every check's output hashed twice in one browser and once
//   in a fresh one;
// - speed (unless --no-bench): each fixture chain's ms at 1920x1080 and
//   3840x2160 (median of 5, after a warm-up), and the fixed part (reading
//   the canvas and writing it back);
// - memory: the browser's resident memory (every process under this script)
//   sampled every 10 ms while a chain runs at 3840x2160 once and then nine
//   more times, against the same page idle, beside the same page only
//   reading its canvas and writing it back.
//
// CHROME names a Chromium binary if Playwright's own is not installed.
// Exits 1 on any failure.

const fs = require("node:fs")
const path = require("node:path")
const { glBundle, launch, rasterize } = require("./bake.cjs")

const FIXTURE_PAGE = path.join(__dirname, "..", "tests", "chain", "fixture-page.ts")

async function main() {
  const bench = !process.argv.includes("--no-bench")
  const { broken, registerFixtureStages } = await import("../tests/chain/fixture-stages.ts")
  const { styleJob } = await import("../src/wallpaper/chain/job.ts")
  const { allStages, registerStage } = await import("../src/wallpaper/chain/registry.ts")
  const { validateSpec } = await import("../src/wallpaper/spec.ts")
  registerFixtureStages()
  registerStage(broken)
  const bundle = await glBundle(FIXTURE_PAGE)

  /** A job for a chain at w x h, as the renderer would build it (y anchors: bar = `bar` design px). */
  const jobFor = (style, w, h, opts = {}) => {
    const v = validateSpec({ version: 1, seed: opts.seed ?? 7, grain: 0, layers: [{ type: "sky" }], style })
    if (!v.spec) throw new Error(v.errors.join("; "))
    return jobOf(v.spec.style, w, h, opts)
  }
  /** A job for normalized stages, unvalidated (a chain the validator would refuse, to test the runner alone). */
  const jobOf = (stages, w, h, { bar = 0, seed = 7 } = {}) => {
    const W = 1920
    const H = Math.round((h * W) / w)
    const roles = { accent: "#e0a458", ink: "#101418", paper: "#f2ede4" }
    return styleJob(stages, {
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
  await page.evaluate(() => {
    // A deterministic test image: gradients, a hash, and a few alpha values.
    window.testImage = (w, h, opaque = true) => {
      const px = new Uint8Array(w * h * 4)
      let s = 12345
      for (let y = 0; y < h; y++)
        for (let x = 0; x < w; x++) {
          s = (Math.imul(s, 1664525) + 1013904223) >>> 0
          const i = (y * w + x) * 4
          px[i] = (x * 255) / Math.max(1, w - 1)
          px[i + 1] = (y * 255) / Math.max(1, h - 1)
          px[i + 2] = s >>> 24
          px[i + 3] = opaque ? 255 : 128 + ((s >>> 16) & 127)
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
  })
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

  // --- exactness, on a 385 x 217 image (odd sizes: half scale rounds up) -----------------
  const W = 385
  const H = 217
  /** Run a chain in the page over the test image; returns the input, output, and the output's hash. */
  const run = (job, opaque = true) =>
    page.evaluate(
      ({ job, w, h, opaque }) => {
        const input = window.testImage(w, h, opaque)
        const out = input.slice()
        window.scootGl.runChain(out, w, h, job)
        return { input: Array.from(input), out: Array.from(out), hash: window.hash(out) }
      },
      { job, w: W, h: H, opaque },
    )
  const maxDiff = (a, b, channels = [0, 1, 2, 3]) => {
    let m = 0
    for (let i = 0; i < a.length; i++) if (channels.includes(i % 4)) m = Math.max(m, Math.abs(a[i] - b[i]))
    return m
  }
  const map = (px, f) => {
    const o = px.slice()
    for (let i = 0; i < px.length; i += 4) {
      const [r, g, b] = f(px[i], px[i + 1], px[i + 2], (i >> 2) % W, Math.floor((i >> 2) / W))
      o[i] = r
      o[i + 1] = g
      o[i + 2] = b
    }
    return o
  }
  const hashes = {}

  let r = await run(jobFor([{ type: "invert", amount: 0 }], W, H))
  check("invert by 0 is the input's bytes", maxDiff(r.input, r.out) === 0)
  hashes.invert0 = r.hash
  r = await run(jobFor([{ type: "invert", mix: 0 }], W, H))
  check("mix 0 is the input's bytes", maxDiff(r.input, r.out) === 0)
  r = await run(jobFor([{ type: "invert" }], W, H))
  check("invert by 1 is 255 - x", maxDiff(map(r.input, (a, b, c) => [255 - a, 255 - b, 255 - c]), r.out) === 0)
  hashes.invert = r.hash
  r = await run(jobFor([{ type: "invert" }], W, H), false)
  check("alpha passes through", r.input.every((v, i) => i % 4 !== 3 || r.out[i] === v))
  const accent = [0xe0, 0xa4, 0x58]
  r = await run(jobFor([{ type: "tint", color: "accent", strength: 0.3 }], W, H))
  const tintCpu = (a, b, c) => [a, b, c].map((v, k) => Math.round(v + (accent[k] - v) * 0.3))
  check("tint matches the CPU within 1", maxDiff(map(r.input, tintCpu), r.out) <= 1, `max ${maxDiff(map(r.input, tintCpu), r.out)}`)
  r = await run(jobFor([{ type: "tint", color: "accent", strength: 0.3 }, { type: "invert", mix: 0.5 }], W, H))
  const mergedCpu = (a, b, c) => tintCpu(a, b, c).map((v) => Math.round(v + (255 - 2 * v) * 0.5))
  check("a merged tint + invert matches the CPU within 1", maxDiff(map(r.input, mergedCpu), r.out) <= 1, `max ${maxDiff(map(r.input, mergedCpu), r.out)}`)
  hashes.merged = r.hash

  // Region: rows whose design-px center lies in [top, bottom] are inverted, the rest untouched.
  r = await run(jobFor([{ type: "invert", region: { top: 0.25, bottom: 0.75 } }], W, H))
  {
    const k = W / 1920
    const Hd = Math.round((H * 1920) / W)
    const inside = (y) => (y + 0.5) / k >= 0.25 * Hd && (y + 0.5) / k <= 0.75 * Hd
    check("a region inverts its rows exactly and leaves the rest", maxDiff(map(r.input, (a, b, c, x, y) => (inside(y) ? [255 - a, 255 - b, 255 - c] : [a, b, c])), r.out) === 0)
    hashes.region = r.hash
  }
  // Quiet: speckle at quiet 1 leaves the bar band (above `bar`) untouched.
  {
    const bar = 400 // design px: rows 0..80 at this width
    const job = jobFor([{ type: "speckle", amount: 0.5, quiet: 1 }], W, H, { bar })
    r = await run(job)
    const k = W / 1920
    let bandSame = true
    let below = 0
    for (let i = 0; i < r.out.length; i += 4) {
      const y = Math.floor((i >> 2) / W)
      const py = (y + 0.5) / k
      const same = r.out[i] === r.input[i] && r.out[i + 1] === r.input[i + 1] && r.out[i + 2] === r.input[i + 2]
      if (py <= bar && !same) bandSame = false
      if (py > bar + 24 && !same) below++
    }
    check("quiet 1 leaves the bar band untouched, the rest speckled", bandSame && below > W * 10, `${below} speckled px below the band`)
    hashes.quiet = r.hash
    const again = await run(jobFor([{ type: "speckle", amount: 0.5, quiet: 1 }], W, H, { bar, seed: 8 }))
    check("the noise follows the stage's seed", again.hash !== r.hash)
    const same = await run(job)
    check("the same seed gives the same noise", same.hash === r.hash)
  }
  // Box blur: separable, the intermediate stored in RGBA8 (rounded), the edge clamped.
  {
    r = await run(jobFor([{ type: "boxblur", radius: 16 }], W, H))
    const R = Math.round(16 * (W / 1920))
    const at = (px, x, y, c) => px[(Math.min(H - 1, Math.max(0, y)) * W + Math.min(W - 1, Math.max(0, x))) * 4 + c]
    const pass = (px, dx, dy) => {
      const o = px.slice()
      for (let y = 0; y < H; y++)
        for (let x = 0; x < W; x++)
          for (let c = 0; c < 4; c++) {
            let s = 0
            for (let i = -R; i <= R; i++) s += at(px, x + i * dx, y + i * dy, c)
            o[(y * W + x) * 4 + c] = Math.round(s / (2 * R + 1))
          }
      return o
    }
    const cpu = pass(pass(r.input, 1, 0), 0, 1)
    check(`a box blur (radius ${R} px) matches the CPU within 1`, maxDiff(cpu, r.out, [0, 1, 2]) <= 1, `max ${maxDiff(cpu, r.out, [0, 1, 2])}`)
    hashes.blur = r.hash
  }
  r = await run(jobFor([{ type: "halfsoft" }], W, H))
  check("a half-scale round trip runs and changes the image", maxDiff(r.input, r.out) > 0 && maxDiff(r.input, r.out, [3]) === 0)
  hashes.halfsoft = r.hash
  r = await run(jobFor([{ type: "invert", amount: 0.4 }, { type: "boxblur", radius: 3 }, { type: "posterize", levels: 5 }, { type: "speckle", amount: 0.1 }], W, H, { bar: 120 }))
  hashes.chain = r.hash

  // Refusals.
  const refusal = async (job) =>
    page.evaluate(
      ({ job }) => {
        try {
          window.scootGl.runChain(new Uint8Array(16), 2, 2, job)
          return "no error"
        } catch (e) {
          return String(e.message)
        }
      },
      { job },
    )
  {
    const job = jobFor([{ type: "invert" }], 2, 2)
    job.stages[0].uniforms = {}
    const e = await refusal(job)
    check("a declared uniform left without a value is refused", /s0_amount is declared but not given/.test(e), e)
    const job2 = jobFor([{ type: "invert" }], 2, 2)
    job2.stages[0].uniforms = { amount: 1, typo: 2 }
    const e2 = await refusal(job2)
    check("a uniform no pass declares is refused", /uniform typo is not declared/.test(e2), e2)
    // jobFor gives no ID map: a stage that reads one is refused without it (scripts/gbuffer-check.cjs runs one).
    const e3 = await page.evaluate(() => {
      try {
        window.scootGl.runChain(new Uint8Array(16), 2, 2, { w: 2, h: 2, W: 1920, H: 1920, bar: 0, gbuffer: null, stages: [{ type: "idprobe", params: { amount: 1 }, seed: 1, mix: 1, quiet: 0.6, region: null, scope: null, uniforms: { amount: 1 } }] })
        return "no error"
      } catch (e) {
        return String(e.message)
      }
    })
    check("a stage that reads the G-buffer is refused without one", /G-buffer, and it was not drawn/.test(e3), e3)
    const e4 = await page.evaluate(() => {
      try {
        window.scootGl.runChain(new Uint8Array(12), 2, 2, { w: 2, h: 2, W: 1920, H: 1920, bar: 0, stages: [] })
        return "no error"
      } catch (e) {
        return String(e.message)
      }
    })
    check("a buffer of the wrong size is refused", /got 12 bytes for 2x2/.test(e4), e4)
    const e5 = await page.evaluate(() => {
      try {
        window.scootGl.runChain(new Uint8Array(0), 0, 4, { w: 0, h: 4, W: 1920, H: 1920, bar: 0, stages: [] })
        return "no error"
      } catch (e) {
        return String(e.message)
      }
    })
    check("a zero-sized canvas is refused", /cannot run at 0x4/.test(e5), e5)
  }

  // A pass that does not compile.
  {
    const res = await page.evaluate(
      ({ job, merged, w, h }) => {
        const px = window.testImage(w, h)
        const before = window.hash(px)
        const cache = [window.scootGl.chainCache().passes]
        const tries = []
        for (const j of [job, job, merged]) {
          try {
            window.scootGl.runChain(px, w, h, j)
            tries.push("no error")
          } catch (e) {
            tries.push(String(e.message))
          }
          cache.push(window.scootGl.chainCache().passes)
        }
        return { tries, same: window.hash(px) === before, cache }
      },
      { job: jobFor([{ type: "broken" }], W, H), merged: jobFor([{ type: "invert" }, { type: "broken" }], W, H), w: W, h: H },
    )
    const [first, again, merged] = res.tries
    check("a pass that does not compile throws a sentence naming its stage", /^the style pass for style\[0\] `broken` did not compile: \S/.test(first), first)
    check("a retry compiles it again and throws the same (its material was not kept)", again === first && res.cache.every((n) => n === res.cache[0]), `passes cached ${res.cache.join(" -> ")}`)
    check("a merged pass that does not compile names every stage in it", /^the style pass for style\[0\] `invert`, style\[1\] `broken` did not compile: /.test(merged), merged)
    check("a pass that does not compile leaves the pixels as they were", res.same)
    r = await run(jobFor([{ type: "invert" }], W, H))
    check("the next chain after it is exact", maxDiff(map(r.input, (a, b, c) => [255 - a, 255 - b, 255 - c]), r.out) === 0)
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}"><rect width="${W}" height="${H}" fill="#345"/></svg>`
    const baked = await rasterize(page, svg, W, H, 0, 0.9, jobFor([{ type: "broken" }], W, H)).then(
      (b) => `encoded ${b.length} bytes`,
      (e) => String(e.message),
    )
    check("a bake's rasterize encodes nothing for it", /did not compile/.test(baked), baked.split("\n")[0])
  }
  // Every registered stage twice in one chain (point-wise ones merged into one pass), at its defaults: it compiles.
  {
    const failed = []
    const defs = allStages().filter((d) => !d.gbuffer && d.type !== "broken")
    for (const def of defs) {
      const stage = { type: def.type, ...Object.fromEntries(Object.entries(def.params).map(([k, d]) => [k, d.default])), mix: 1, quiet: 0.6 }
      const e = await page.evaluate(
        ({ job, w, h }) => {
          try {
            window.scootGl.runChain(window.testImage(w, h), w, h, job)
            return null
          } catch (e) {
            return String(e.message)
          }
        },
        { job: jobOf([stage, stage], W, H), w: W, h: H },
      )
      if (e) failed.push(`${def.type}: ${e}`)
    }
    check(`every registered stage twice in one chain compiles (${defs.map((d) => d.type).join(", ")})`, failed.length === 0, failed.join("; "))
  }
  // A new pass's warm-up leaves the kept full-size target and input alone.
  {
    const res = await page.evaluate(
      ({ a, b, w, h }) => {
        const px = window.testImage(w, h)
        window.scootGl.runChain(px, w, h, a)
        window.scootGl.runChain(px, w, h, a)
        const s0 = window.scootGl.chainCache()
        window.scootGl.runChain(px, w, h, b)
        return { s0, s1: window.scootGl.chainCache() }
      },
      { a: jobFor([{ type: "invert" }], W, H), b: jobFor([{ type: "invert", amount: 0.3 }, { type: "posterize", levels: 3 }], W, H), w: W, h: H },
    )
    const { s0, s1 } = res
    check(
      "a new pass's warm-up makes no kept target or input",
      s1.passes > s0.passes && s1.targetsMade === s0.targetsMade && s1.inputsMade === s0.inputsMade,
      `passes ${s0.passes} -> ${s1.passes}, targets made ${s0.targetsMade} -> ${s1.targetsMade}, inputs made ${s0.inputsMade} -> ${s1.inputsMade}`,
    )
  }

  // Determinism: the same checks in a fresh browser.
  {
    const fresh = await launch()
    const p2 = await fresh.newPage()
    await p2.addScriptTag({ content: bundle })
    const again = {}
    const jobs = {
      invert0: jobFor([{ type: "invert", amount: 0 }], W, H),
      invert: jobFor([{ type: "invert" }], W, H),
      merged: jobFor([{ type: "tint", color: "accent", strength: 0.3 }, { type: "invert", mix: 0.5 }], W, H),
      region: jobFor([{ type: "invert", region: { top: 0.25, bottom: 0.75 } }], W, H),
      quiet: jobFor([{ type: "speckle", amount: 0.5, quiet: 1 }], W, H, { bar: 400 }),
      blur: jobFor([{ type: "boxblur", radius: 16 }], W, H),
      halfsoft: jobFor([{ type: "halfsoft" }], W, H),
      chain: jobFor([{ type: "invert", amount: 0.4 }, { type: "boxblur", radius: 3 }, { type: "posterize", levels: 5 }, { type: "speckle", amount: 0.1 }], W, H, { bar: 120 }),
    }
    for (const [k, job] of Object.entries(jobs))
      again[k] = await p2.evaluate(
        ({ job, w, h }) => {
          // The test image, built the same way.
          const px = new Uint8Array(w * h * 4)
          let s = 12345
          for (let y = 0; y < h; y++)
            for (let x = 0; x < w; x++) {
              s = (Math.imul(s, 1664525) + 1013904223) >>> 0
              const i = (y * w + x) * 4
              px[i] = (x * 255) / Math.max(1, w - 1)
              px[i + 1] = (y * 255) / Math.max(1, h - 1)
              px[i + 2] = s >>> 24
              px[i + 3] = 255
            }
          window.scootGl.runChain(px, w, h, job)
          const u = new Uint32Array(px.buffer)
          let a = 0x811c9dc5
          let b = 0x01000193
          for (let i = 0; i < u.length; i++) {
            a = Math.imul(a ^ u[i], 0x01000193) >>> 0
            b = Math.imul(b ^ u[i] ^ i, 0x5bd1e995) >>> 0
          }
          return a.toString(16).padStart(8, "0") + b.toString(16).padStart(8, "0")
        },
        { job, w: W, h: H },
      )
    await fresh.close()
    const same = Object.keys(hashes).every((k) => hashes[k] === again[k])
    check("every output is byte-identical in a fresh browser", same, Object.entries(hashes).map(([k, v]) => `${k} ${v}${again[k] === v ? "" : ` vs ${again[k]}`}`).join(", "))
  }

  if (bench) {
    const chains = {
      "invert (1 point pass)": [{ type: "invert" }],
      "tint + invert + speckle (merged: 1 pass)": [{ type: "tint" }, { type: "invert", mix: 0.5 }, { type: "speckle", amount: 0.1 }],
      "boxblur r3 (2 passes, 7 taps each)": [{ type: "boxblur", radius: 3 }],
      "boxblur r16 (2 passes, 33 taps each)": [{ type: "boxblur", radius: 16 }],
      "halfsoft (1/2 + 1)": [{ type: "halfsoft" }],
      "invert + boxblur r3 + posterize + speckle (3 passes)": [{ type: "invert", amount: 0.4 }, { type: "boxblur", radius: 3 }, { type: "posterize" }, { type: "speckle", amount: 0.1 }],
    }
    console.log("\nspeed (median of 5 after a warm-up; runChain is the GPU part, styleCanvas adds reading and writing the 2D canvas):")
    for (const [w, h] of [
      [1920, 1080],
      [3840, 2160],
    ]) {
      for (const [name, style] of Object.entries(chains)) {
        const job = jobFor(style, w, h, { bar: 52 })
        const t = await page.evaluate(
          ({ job, w, h }) => {
            const c = document.createElement("canvas")
            c.width = w
            c.height = h
            const ctx = c.getContext("2d")
            const g = ctx.createLinearGradient(0, 0, w, h)
            g.addColorStop(0, "#203040")
            g.addColorStop(1, "#e0a458")
            ctx.fillStyle = g
            ctx.fillRect(0, 0, w, h)
            const px = new Uint8Array(w * h * 4)
            const first = window.scootGl.runChain(px, w, h, job)
            const chain = []
            const canvas = []
            for (let i = 0; i < 5; i++) {
              chain.push(window.scootGl.runChain(px, w, h, job).ms)
              canvas.push(window.scootGl.styleCanvas(c, job).ms)
            }
            const med = (xs) => xs.sort((a, b) => a - b)[2]
            return { compile: first.compileMs, chain: med(chain), canvas: med(canvas) }
          },
          { job, w, h },
        )
        console.log(`  ${w}x${h}  ${name.padEnd(56)} runChain ${t.chain.toFixed(1)} ms, styleCanvas ${t.canvas.toFixed(1)} ms (first compile ${t.compile.toFixed(0)} ms)`)
      }
    }

    // Memory at 4K: the browser's processes' resident memory, sampled while chains run.
    // The browsers this script launched: every process under this one (itself left out).
    const pids = () => {
      const root = process.pid
      const all = fs.readdirSync("/proc").filter((d) => /^\d+$/.test(d))
      const parent = new Map()
      for (const p of all) {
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
    // Each case in a browser of its own (the bench's browser closed first), so
    // nothing else it holds is counted: an idle baseline with the 4K canvas
    // drawn, then the case run once, then nine more times.
    await browser.close()
    for (const [name, style] of [
      ["no chain: reading the canvas and writing it back", null],
      ["invert (1 target)", [{ type: "invert" }]],
      ["boxblur r3 (2 targets)", [{ type: "boxblur", radius: 3 }]],
      ["invert + boxblur r3 + posterize + speckle", [{ type: "invert", amount: 0.4 }, { type: "boxblur", radius: 3 }, { type: "posterize" }, { type: "speckle", amount: 0.1 }]],
    ]) {
      const job = style && jobFor(style, 3840, 2160, { bar: 52 })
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
        // The shared renderer made (as a GL layer or an earlier chain would have).
        window.scootGl.glAvailable()
      })
      await new Promise((res) => setTimeout(res, 500))
      const idle = rss()
      let peak = idle
      const timer = setInterval(() => (peak = Math.max(peak, rss())), 10)
      const once = () =>
        p.evaluate(
          ({ job }) => {
            const c = window.c4k
            if (job) window.scootGl.styleCanvas(c, job)
            else {
              const ctx = c.getContext("2d")
              ctx.putImageData(ctx.getImageData(0, 0, c.width, c.height), 0, 0)
            }
          },
          { job },
        )
      await once()
      const first = Math.max(peak, rss())
      // Nine more, one task each (as a bake runs them): the peak must not keep growing.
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
