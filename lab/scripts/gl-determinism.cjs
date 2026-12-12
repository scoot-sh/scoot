#!/usr/bin/env node
// Check that scenes bake to the same bytes every time, those with WebGL
// layers (shader, terrain3d, scene3d), filter layers (duotone, pixelate,
// outline) or a style chain above all: each scene under each look is
// rendered twice in one browser and once more in a fresh one, the way the
// bake renders it (scripts/bake.cjs: GL layers composited straight onto the
// canvas, or embedded as data URLs where a scene draws one again inside
// other markup), and compared at three points: each GL layer's raw RGBA (a
// 64-bit hash), its encoded bitmap (SHA-256; only on the data-URL path and
// for a G-buffer ID bitmap), and the final WebP (SHA-256), which includes
// the style chain's output.
//
// In the fresh browser, each scene whose GL layers are composited is baked
// once more with each GL bitmap embedded in the SVG losslessly (PNG), the
// way the data-URL path composites, and the two pictures must pass the
// perceptual gates (src/wallpaper/perceptual.ts; on the bake's own
// toolchain they are the same pixels): premultiplied alpha, the add blend
// and a part-resolution layer's stretch composite as the SVG does.
// CI's GL determinism job (lab-gl) runs it with the pinned Chromium
// (nixpkgs', from the flake) whenever the wallpaper renderer, the scenes or
// the bake scripts change; run it yourself after touching src/wallpaper/gl/,
// src/wallpaper/chain/, src/wallpaper/filters.ts or the scenes, and before
// re-baking a shipped WebP.
//
//   CHROME=/path/to/chromium node scripts/gl-determinism.cjs [scene ...] [--looks afterglow,linen] [--size 1920x1080] [--max-ms N] [--max-mb N] [--styles]
//
// --max-ms and --max-mb bound each render as wallpapers.cjs does: one past N
// ms kills the browser and fails the run, naming it; one whose buffers are
// estimated over N MB is refused before it draws.
//
// --styles  also checks each scene with a style chain of the test-only
//           fixture stages (tests/chain/fixture-stages.ts: merged point-wise
//           stages, a two-pass box blur, a half-scale round trip, a region,
//           seeded noise) appended, as `<scene> +chain`, and with a chain
//           that reads the G-buffer (an outline from it and a layer scope),
//           as `<scene> +ids`, whose resolved ID raster is hashed too: the
//           runner itself. A scene's own chain (Stipple dusk's quantize) is
//           checked without the flag.
//
// Scenes default to every library scene (src/scenes/*.scene.json); a name
// that is a look (../looks/<name>) checks that look's own scene. The browser
// is the bake's (scripts/bake.cjs): WebGL on SwiftShader (refused otherwise,
// before any GL job), the 2D canvas on the CPU. CHROME names a Chromium
// binary if Playwright's own is not installed. Exits 1 on any difference.
//
// Before the scenes it checks what the shader programs share
// (src/wallpaper/gl/programs.ts), in the same browser:
//   - the prelude's gnoiseD returns gnoise's value and a gradient that
//     matches central differences, and fbmD does the same for fbm (rendered
//     to a float target over a grid of points, the worst errors printed);
//     and what gnoiseD costs next to gnoise (informational);
//   - a density program (tests/fixtures/gl-programs.ts) writes valid
//     premultiplied pixels (rgb <= alpha), with the blend `add` alpha at the
//     brightest channel, at resolution 1 and 0.5, the same bytes twice;
//   - the clouds program draws nothing at coverage 0, loses its rim at
//     lining 0, and still follows the sun with no lining;
//   - the mist program's bank follows its formula pixel for pixel with no
//     wisp, is clear above its reach, frays with wisp, and is lit on the
//     sun's side;
//   - the aurora program draws nothing below its hem or above its reach,
//     falls off by e every height, never adds more than its cap, and folds
//     and rays when asked;
//   - the nebula program draws its void with nothing in it, stops its glow
//     at its radius, stretches it along the angle, passes red through its
//     dust, keeps its stars' light at 4K and at resolution 0.5 (most faint,
//     a few bright), and lights its moon by its phase without drawing above
//     its top;
//   - the caustics program's plain net matches a search of every trough
//     around each pixel (its two windows miss no nearer border), changes
//     smoothly inside its cells, keeps its light at 4K and at resolution
//     0.5, and splits red from blue only with dispersion;
//   - the bake's rasterizer composites an embed with
//     mix-blend-mode:plus-lighter as dst + src (the `add` blend) and a
//     half-size bitmap stretched over the canvas;
//   - a G-buffer ID draw reuses its pooled render targets: a second draw at
//     one size makes none, and draws the same pixels;
//   - the bake's direct composite of an added half-resolution layer and a
//     quarter-resolution one over it, and of a terrain under a chain that
//     reads the G-buffer, repeats and looks like the lossless data-URL embed.

const crypto = require("node:crypto")
const fs = require("node:fs")
const path = require("node:path")
const { bakeLimits, closeBrowser, decodeRgba, glBundle, open, paletteOf, rasterWithGl, renderWithGl, withDeadline } = require("./bake.cjs")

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
  const { maxMs, maxMb, rest: args } = bakeLimits(process.argv.slice(2))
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
  const { comparePerceptual } = await import("../src/wallpaper/perceptual.ts")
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

  // One render of a scene under a look in `page`, bounded and drawn as the bake does (bake.cjs): its GL layers' hashes, its G-buffer's and its WebP's.
  // `as` swaps the bake's options ({ direct: false, png: true }: the lossless data-URL reference).
  const renderOne = async (page, scene, look, as = {}) => {
    const spec = specOf(scene)
    const palette = paletteFor(look)
    const ctx = { page, renderSpec, defaultGeometry, jobKey, maxMb, glLoaded: true, ...as }
    let r
    try {
      r = await renderWithGl(ctx, spec, palette, { w, h })
    } catch (e) {
      throw new Error(`${scene} under ${look}: ${e.message}`)
    }
    if (r.errors.length) throw new Error(`${scene} under ${look}: ${r.errors.join("; ")}`)
    const buf = await rasterWithGl(ctx, r, { w, h })
    const layers = r.glLayers.map((l, i) => ({ kind: r.gl.jobs[i].id ? `${l.kind} ID` : l.kind, pixels: l.rgba, bitmap: l.bitmap }))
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
    // The WebP itself rides along for the reference comparison (left out of the comparison of runs).
    const out = { layers, chain, ids, path: r.plan ? "direct" : r.gl.jobs.length ? "data-url" : "svg", webp: sha(buf) }
    Object.defineProperty(out, "buf", { value: buf, enumerable: false })
    return out
  }
  // Each directly composited result of a pass against the lossless data-URL reference, in `page`: the perceptual gates, and how many pixels differ.
  const references = async (browser, page, results) => {
    const bar = Math.round(defaultGeometry(w, h).barBottom)
    const out = new Map()
    for (const [key, res] of results) {
      if (res.path !== "direct") continue
      const [scene, look] = key.split(" @ ")
      const ref = await withDeadline(browser, `${scene} under ${look} at ${w}x${h} (reference)`, maxMs, () => renderOne(page, scene, look, { direct: false, png: true }))
      const [a, b] = [await decodeRgba(page, res.buf), await decodeRgba(page, ref.buf)]
      out.set(key, comparePerceptual(a.rgba, b.rgba, w, h, bar))
    }
    return out
  }
  // One pass: every scene under every look, in one browser.
  const pass = async (browser, page) => {
    const out = new Map()
    for (const scene of scenes)
      for (const look of looks) out.set(`${scene} @ ${look}`, await withDeadline(browser, `${scene} under ${look} at ${w}x${h}`, maxMs, () => renderOne(page, scene, look)))
    return out
  }
  let fingerprint = null
  let refs = null
  const run = async (times, withReferences = false) => {
    // Refuses a browser without WebGL2 on SwiftShader before any GL job draws.
    const { browser, page, toolchain } = await open()
    fingerprint ??= toolchain
    try {
      await page.addScriptTag({ content: bundle })
      const results = []
      for (let i = 0; i < times; i++) results.push(await pass(browser, page))
      if (withReferences) refs = await references(browser, page, results[0])
      return results
    } finally {
      await closeBrowser(browser)
    }
  }
  const t0 = Date.now()
  const checks = await sharedChecks(bundle, { renderSpec, defaultGeometry, validateSpec, derivePalette, comparePerceptual })
  const [a, b] = await run(2)
  const [c] = await run(1, true)
  const f = fingerprint
  console.log(`toolchain: Chromium ${f.chromium}, ${f.renderer}, CPU ${f.cpu ? f.cpu.relevant.join(" ") : "unknown"} (all flags ${f.cpu ? f.cpu.all : "unknown"})`)
  let bad = 0
  for (const [key, ra] of a) {
    const same = [b.get(key), c.get(key)].every((r) => JSON.stringify(r) === JSON.stringify(ra))
    if (!same) bad++
    const gl = (ra.layers.map((l) => `${l.kind} rgba ${l.pixels}${l.bitmap ? ` bitmap ${l.bitmap}` : ""}`).join(", ") || "no GL layers") + (ra.chain ? `; chain ${ra.chain}` : "") + (ra.ids ? `; ids ${ra.ids}` : "")
    console.log(`${same ? "same" : "DIFFERENT"}  ${key} (${w}x${h}, ${ra.path}): ${gl}; webp ${ra.webp}`)
    if (!same) console.log(`  same browser: ${JSON.stringify(b.get(key))}\n  fresh browser: ${JSON.stringify(c.get(key))}`)
  }
  let unlike = 0
  for (const [key, p] of refs) {
    if (!p.pass) unlike++
    console.log(`${p.pass ? "alike" : "UNLIKE"}  ${key}: direct composite against the lossless data-URL embed: ${p.differing} px differ, max ΔE00 ${p.maxDeltaE.toFixed(3)}${p.pass ? "" : ` (${p.failures.join("; ")})`}`)
  }
  console.log(bad ? `\nFAIL: ${bad} of ${a.size} differ` : `\nok: ${a.size} scene/look pairs, byte-identical across 3 renders (2 in one browser, 1 in a fresh one), ${((Date.now() - t0) / 1000).toFixed(1)} s`)
  if (unlike) console.log(`FAIL: ${unlike} of ${refs.size} direct composites do not look like the data-URL embed`)
  else console.log(`ok: ${refs.size} direct composites look like the lossless data-URL embed`)
  if (checks) console.log(`FAIL: ${checks} shared check(s) above`)
  process.exit(bad || unlike || checks ? 1 : 0)
}

// --- what the programs share -------------------------------------------------------

// The prelude's noise against itself: every pixel of a 512x512 float target
// is a point (spread over many cells, negative ones too), and writes the
// worst-case errors as its four channels.
const NOISE_MAIN = `
const float H = 1e-3;
const float HF = 5e-4;
vec2 fd(vec2 x, float h, bool octaves) {
  vec2 xp = x + vec2(h, 0.0), xm = x - vec2(h, 0.0), yp = x + vec2(0.0, h), ym = x - vec2(0.0, h);
  if (octaves) return vec2((fbm(xp) - fbm(xm)) / (xp.x - xm.x), (fbm(yp) - fbm(ym)) / (yp.y - ym.y));
  return vec2((gnoise(xp) - gnoise(xm)) / (xp.x - xm.x), (gnoise(yp) - gnoise(ym)) / (yp.y - ym.y));
}
void main() {
  vec2 x = (gl_FragCoord.xy - 256.0) * 0.0573 + vec2(0.31, -0.17);
  vec3 n = gnoiseD(x);
  vec2 dn = fd(x, H, false);
  vec3 m = fbmD(x * 0.25);
  vec2 dm = fd(x * 0.25, HF, true);
  outColor = vec4(abs(n.x - gnoise(x)), length(n.yz - dn) / (1.0 + length(dn)), abs(m.x - fbm(x * 0.25)), length(m.yz - dm) / (1.0 + length(dm)));
}`

// The same loop over gnoise or gnoiseD, for their relative cost.
const COST_MAIN = (fn) => `
void main() {
  vec2 x = gl_FragCoord.xy * 0.0137;
  float s = 0.0;
  for (int i = 0; i < 24; i++) {
    ${fn === "gnoise" ? "s += gnoise(x);" : "vec3 d = gnoiseD(x); s += d.x + 1e-3 * d.y;"}
    x = x * 1.31 + vec2(0.7, 1.9);
  }
  outColor = vec4(s * 0.01 + 0.5);
}`

async function sharedChecks(bundle, { renderSpec, defaultGeometry, validateSpec, derivePalette, comparePerceptual }) {
  const P = await import("../src/wallpaper/gl/programs.ts")
  const { FOG_FIXTURE } = await import("../tests/fixtures/gl-programs.ts")
  // PRELUDE + SHADER_HEAD, without SHADER_MAIN (which needs shade()).
  const whole = P.programSource({ body: "", output: "color" })
  const prelude = whole.slice(0, whole.indexOf("\nvoid main()"))
  let failed = 0
  // The bake's browser: refused without WebGL2 on SwiftShader.
  const { browser, page } = await open()
  try {
    await page.addScriptTag({ content: bundle })
    // 1. gnoiseD and fbmD.
    const noise = await page.evaluate(
      ({ src, costG, costD }) => {
        const c = document.createElement("canvas")
        const gl = c.getContext("webgl2")
        if (!gl) return { error: "no WebGL2" }
        if (!gl.getExtension("EXT_color_buffer_float")) return { error: "no EXT_color_buffer_float" }
        const compile = (frag) => {
          const prog = gl.createProgram()
          for (const [type, text] of [
            [gl.VERTEX_SHADER, "#version 300 es\nin vec2 pos; void main() { gl_Position = vec4(pos, 0.0, 1.0); }"],
            [gl.FRAGMENT_SHADER, "#version 300 es\n" + frag],
          ]) {
            const sh = gl.createShader(type)
            gl.shaderSource(sh, text)
            gl.compileShader(sh)
            if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(sh))
            gl.attachShader(prog, sh)
          }
          gl.bindAttribLocation(prog, 0, "pos")
          gl.linkProgram(prog)
          if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(prog))
          gl.useProgram(prog)
          gl.uniform1ui(gl.getUniformLocation(prog, "uSeed"), 12345)
          gl.uniform1i(gl.getUniformLocation(prog, "uOctaves"), 6)
          return prog
        }
        const buf = gl.createBuffer()
        gl.bindBuffer(gl.ARRAY_BUFFER, buf)
        gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW)
        gl.enableVertexAttribArray(0)
        gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0)
        const target = (format, w, h) => {
          const rb = gl.createRenderbuffer()
          gl.bindRenderbuffer(gl.RENDERBUFFER, rb)
          gl.renderbufferStorage(gl.RENDERBUFFER, format, w, h)
          const fb = gl.createFramebuffer()
          gl.bindFramebuffer(gl.FRAMEBUFFER, fb)
          gl.framebufferRenderbuffer(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.RENDERBUFFER, rb)
          gl.viewport(0, 0, w, h)
        }
        try {
          target(gl.RGBA32F, 512, 512)
          compile(src)
          gl.drawArrays(gl.TRIANGLES, 0, 3)
          const px = new Float32Array(512 * 512 * 4)
          gl.readPixels(0, 0, 512, 512, gl.RGBA, gl.FLOAT, px)
          const worst = [0, 0, 0, 0]
          let nan = 0
          for (let i = 0; i < px.length; i++) {
            if (!Number.isFinite(px[i])) nan++
            else worst[i & 3] = Math.max(worst[i & 3], px[i])
          }
          // Cost: 24 calls a pixel over 1920x1080, median of 5 after a warm-up.
          target(gl.RGBA8, 1920, 1080)
          const one = new Uint8Array(4)
          const time = (frag) => {
            compile(frag)
            const ms = []
            for (let k = 0; k < 6; k++) {
              const t = performance.now()
              gl.drawArrays(gl.TRIANGLES, 0, 3)
              gl.readPixels(0, 0, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, one)
              ms.push(performance.now() - t)
            }
            return ms.slice(1).sort((a, b) => a - b)[2]
          }
          return { worst, nan, gnoiseMs: time(costG), gnoiseDMs: time(costD) }
        } catch (e) {
          return { error: String(e.message ?? e) }
        } finally {
          gl.getExtension("WEBGL_lose_context")?.loseContext()
        }
      },
      { src: prelude + NOISE_MAIN, costG: prelude + COST_MAIN("gnoise"), costD: prelude + COST_MAIN("gnoiseD") },
    )
    if (noise.error) {
      console.log(`FAIL  noise check: ${noise.error}`)
      failed++
    } else {
      const [v, g, fv, fg] = noise.worst
      // Values: the same expression, so equal but for the compiler's
      // freedom (fused multiply-adds). Gradients, relative to 1 + |gradient|:
      // float32 differences bound how close they can get (measured on
      // SwiftShader: gnoiseD 5.1e-4; fbmD 3.5e-3 at HF 5e-4, its best step,
      // the sixth octave's argument rounding below it, curvature above),
      // while a wrong term (a swapped fade derivative, an untransposed
      // octave matrix) measured 2.8 to 3.6.
      const ok = v <= 1e-6 && g <= 2e-3 && fv <= 1e-6 && fg <= 1e-2 && noise.nan === 0
      if (!ok) failed++
      console.log(
        `${ok ? "ok  " : "FAIL"}  gnoiseD over 262144 points: |value - gnoise| <= ${v.toExponential(2)}, gradient vs central differences <= ${g.toExponential(2)} (relative); fbmD (6 octaves): |value - fbm| <= ${fv.toExponential(2)}, gradient <= ${fg.toExponential(2)}; non-finite ${noise.nan}`,
      )
      console.log(`      cost at 1920x1080, 24 calls a pixel: gnoise ${noise.gnoiseMs.toFixed(1)} ms, gnoiseD ${noise.gnoiseDMs.toFixed(1)} ms (${(noise.gnoiseDMs / noise.gnoiseMs).toFixed(2)}x)`)
    }

    // 2. A density program's pixels, normal and add, full and half resolution.
    const pal = derivePalette({ background: "#14161c", foreground: "#e6e1d6", accent: "#e0a458", polarity: "dark" })
    for (const blend of ["normal", "add"])
      for (const resolution of [1, 0.5]) {
        const v = validateSpec({ version: 1, seed: 5, layers: [{ type: "sun" }, { type: "shader", program: "warp", colors: ["far", "horizon", "glow"], scale: 3, octaves: 5, blend, resolution, top: "bar", feather: 120 }] })
        if (!v.spec) throw new Error(v.errors.join("; "))
        const job = renderSpec(v.spec, pal, defaultGeometry(1920, 1080), { w: 1920, h: 1080 }).gl.jobs[0]
        const r = await page.evaluate(
          ({ job, fixture, add }) => {
            const stats = () => {
              const px = window.scootGl.jobPixels(job, fixture)
              let h = 0x811c9dc5
              let over = 0
              let notMax = 0
              let lit = 0
              for (let i = 0; i < px.length; i += 4) {
                const m = Math.max(px[i], px[i + 1], px[i + 2])
                if (m > px[i + 3]) over++
                if (add && px[i + 3] !== m) notMax++
                if (px[i + 3] > 0) lit++
                h = Math.imul(h ^ (px[i] | (px[i + 1] << 8) | (px[i + 2] << 16) | (px[i + 3] << 24)), 0x01000193) >>> 0
              }
              return { hash: h.toString(16), over, notMax, lit, n: px.length / 4 }
            }
            return [stats(), stats()]
          },
          { job, fixture: FOG_FIXTURE, add: blend === "add" },
        )
        const [x, y] = r
        const ok = x.hash === y.hash && x.over === 0 && x.notMax === 0 && x.lit > 0 && x.lit < x.n && x.n === job.w * job.h
        if (!ok) failed++
        console.log(
          `${ok ? "ok  " : "FAIL"}  density fixture, ${blend}, resolution ${resolution} (${job.w}x${job.h}): ${x.over} px with rgb above alpha${blend === "add" ? `, ${x.notMax} px with alpha not the brightest channel` : ""}, ${((100 * x.lit) / x.n).toFixed(1)}% covered, rgba ${x.hash} ${x.hash === y.hash ? "twice" : `then ${y.hash}`}`,
        )
      }

    // 2b. The clouds program's own switches, on its real pixels: coverage 0
    // draws nothing, lining 0 takes the rim away, and the sun moves the light
    // even with no lining (the lit sides follow it), all valid premultiplied.
    {
      const cloudsJob = (extra, sunX = 0.8) => {
        const v = validateSpec({ version: 1, seed: 11, horizon: 0.7, layers: [{ type: "sun", x: sunX, r: 60, y: { at: "horizon", d: -0.08 } }, { type: "shader", program: "clouds", colors: ["black", { mix: ["black", "white"], t: 0.3 }, { mix: ["black", "white"], t: 0.5 }, "white"], top: "bar", feather: 120, octaves: 5, scale: 2.6, ...extra }] })
        if (!v.spec) throw new Error(v.errors.join("; "))
        return renderSpec(v.spec, pal, defaultGeometry(1920, 1080), { w: 960, h: 540 }).gl.jobs[0]
      }
      const jobs = { none: cloudsJob({ coverage: 0 }), rim: cloudsJob({ lining: 1 }), flat: cloudsJob({ lining: 0 }), flatLeft: cloudsJob({ lining: 0 }, 0.2) }
      const c = await page.evaluate((jobs) => {
        const out = {}
        for (const [k, job] of Object.entries(jobs)) {
          const px = window.scootGl.jobPixels(job)
          let h = 0x811c9dc5
          let over = 0
          let lit = 0
          let white = 0
          for (let i = 0; i < px.length; i += 4) {
            if (Math.max(px[i], px[i + 1], px[i + 2]) > px[i + 3]) over++
            if (px[i + 3] > 0) lit++
            // Near the rim's white: every channel above 0.85 of the alpha.
            if (px[i + 3] > 32 && Math.min(px[i], px[i + 1], px[i + 2]) > 0.85 * px[i + 3]) white++
            h = Math.imul(h ^ (px[i] | (px[i + 1] << 8) | (px[i + 2] << 16) | (px[i + 3] << 24)), 0x01000193) >>> 0
          }
          out[k] = { hash: h.toString(16), over, lit, white }
        }
        return out
      }, jobs)
      // `over` guards the pipeline, not the program: SHADER_MAIN clamps rgb
      // to the density (clamp(c, 0.0, d)) before it writes, so no body can
      // fail it; the other conditions are the clouds' own.
      const ok = c.none.lit === 0 && Object.values(c).every((x) => x.over === 0) && c.rim.white > 1000 && c.flat.white * 10 < c.rim.white && c.flat.hash !== c.flatLeft.hash && c.flat.lit > 0
      if (!ok) failed++
      console.log(
        `${ok ? "ok  " : "FAIL"}  clouds: coverage 0 covers ${c.none.lit} px; rim-white px ${c.rim.white} at lining 1, ${c.flat.white} at lining 0; lining 0 with the sun moved ${c.flat.hash !== c.flatLeft.hash ? "redraws" : "draws the same"}; px with rgb above alpha ${Object.values(c).reduce((a, x) => a + x.over, 0)}`,
      )
    }

    // 2c. The mist program on its real pixels (half size, 960x540, so a
    // bitmap row is two design px). With no wisp every column is the formula
    // 1 - exp(-fog e^-h), h the height above the floor in rises; with the
    // thickest, most ragged bank nothing shows above its reach (where even
    // four deviations of wisp leave under half a level); wisp frays the top
    // (columns differ); and the lit color gathers on the sun's side.
    {
      const mistJob = (extra, sunX = 0.85) => {
        const v = validateSpec({ version: 1, seed: 7, horizon: 0.6, keepClear: { bar: false }, layers: [{ type: "sun", x: sunX, r: 60, y: { at: "horizon", d: -0.1 } }, { type: "shader", program: "mist", colors: [{ mix: ["black", "white"], t: 0.2 }, { mix: ["black", "white"], t: 0.5 }, "accent"], top: 0, bottom: 1, octaves: 5, scale: 3, stretch: 3, ...extra }] })
        if (!v.spec) throw new Error(v.errors.join("; "))
        return renderSpec(v.spec, pal, defaultGeometry(1920, 1080), { w: 960, h: 540 }).gl.jobs[0]
      }
      const FLAT = { floor: 0.8, rise: 100, fog: 4, wisp: 0 }
      const jobs = { flat: mistJob(FLAT), flat2: mistJob(FLAT), thick: mistJob({ floor: 1, rise: 20, fog: 12, wisp: 2 }), wispy: mistJob({ floor: 0.8, rise: 60, fog: 4, wisp: 1.4 }), right: mistJob({ wisp: 0.8 }, 0.85), left: mistJob({ wisp: 0.8 }, 0.15) }
      const m = await page.evaluate(({ jobs, FLAT }) => {
        const out = {}
        for (const [k, job] of Object.entries(jobs)) {
          const px = window.scootGl.jobPixels(job)
          const W = job.w
          const H = job.h
          let h = 0x811c9dc5
          let err = 0
          let reach = 0
          let below = 0
          let sideR = 0
          let sideL = 0
          let wR = 0
          let wL = 0
          for (let i = 0; i < px.length; i += 4) {
            h = Math.imul(h ^ (px[i] | (px[i + 1] << 8) | (px[i + 2] << 16) | (px[i + 3] << 24)), 0x01000193) >>> 0
            const x = (i / 4) % W
            // jobPixels reads GL's rows bottom up: y down is the last row first.
            const y = H - 1 - Math.floor(i / 4 / W)
            // The pixel's center in design px (1080 tall): two per bitmap px.
            const dy = ((y + 0.5) * job.H) / H
            const a = px[i + 3]
            if (k === "flat") {
              const hh = Math.max(FLAT.floor * job.H - dy, 0) / FLAT.rise
              err = Math.max(err, Math.abs(a / 255 - (1 - Math.exp(-FLAT.fog * Math.exp(-hh)))))
            }
            if (k === "thick") {
              const hh = Math.max(job.H - dy, 0) / 20
              if (hh > Math.log(12 * 512) + 8) reach += a > 0 ? 1 : 0
              else below += a > 0 ? 1 : 0
            }
            // The lit color's share: red over blue, per unit of alpha, by half.
            if (a > 16) {
              const lean = (px[i] - px[i + 2]) / a
              if (x >= W / 2) (sideR += lean), wR++
              else (sideL += lean), wL++
            }
          }
          // How much the columns differ: the deviation of alpha across a row near the bank's top.
          const row = Math.round((((job.floor ?? 0) - 2 * (job.rise ?? 90)) * H) / job.H)
          let s1 = 0
          let s2 = 0
          for (let x = 0; x < W; x++) {
            const a = px[((H - 1 - row) * W + x) * 4 + 3]
            s1 += a
            s2 += a * a
          }
          out[k] = { hash: h.toString(16), err, reach, below, right: wR ? sideR / wR : 0, left: wL ? sideL / wL : 0, rowSd: Math.sqrt(Math.max(s2 / W - (s1 / W) ** 2, 0)) }
        }
        return out
      }, { jobs, FLAT })
      const ok =
        m.flat.err <= 1.5 / 255 &&
        m.flat.hash === m.flat2.hash &&
        m.flat.rowSd === 0 &&
        m.thick.reach === 0 &&
        m.thick.below > 0 &&
        m.wispy.rowSd > 8 &&
        m.right.right > m.right.left + 0.02 &&
        m.left.left > m.left.right + 0.02
      if (!ok) failed++
      console.log(
        `${ok ? "ok  " : "FAIL"}  mist: no wisp, worst alpha off the formula ${(m.flat.err * 255).toFixed(2)} levels, columns ${m.flat.rowSd === 0 ? "identical" : `differ (${m.flat.rowSd.toFixed(1)})`}, rgba ${m.flat.hash === m.flat2.hash ? "the same twice" : "differs"}; thickest bank: ${m.thick.reach} px above its reach (${m.thick.below} below); wisp 1.4 varies its top by ${m.wispy.rowSd.toFixed(1)} levels across a row; lit lean sun right ${m.right.right.toFixed(3)} right / ${m.right.left.toFixed(3)} left, sun left ${m.left.right.toFixed(3)} right / ${m.left.left.toFixed(3)} left`,
      )
    }

    // 2d. The aurora program on its real pixels (full size, blend add, its
    // alpha the brightest channel). One flat curtain (no fold, no rays,
    // white) is dark below its hem, its hem level, and falls by e from 100 to
    // 200 px above it column by column; no hem rises past the validator's
    // bound (auroraHighestHem) and the tallest folded stack is dark above
    // its reach; the light never passes the cap; fold bends the hem
    // and rays comb the light into fine columns.
    {
      const W3 = ["white", "white", "white"]
      const auroraJob = (extra) => {
        const v = validateSpec({ version: 1, seed: 9, horizon: 0.9, keepClear: { bar: false }, layers: [{ type: "shader", program: "aurora", colors: W3, blend: "add", top: 0, bottom: 1, scale: 2, ...extra }] })
        if (!v.spec) throw new Error(v.errors.join("; "))
        return renderSpec(v.spec, pal, defaultGeometry(1920, 1080), { w: 1920, h: 1080 }).gl.jobs[0]
      }
      const FLAT = { hem: 0.8, curtains: 1, fold: 0, rays: 0, height: 100 }
      const jobs = {
        flat: auroraJob(FLAT),
        flat2: auroraJob(FLAT),
        stack: auroraJob({ hem: 0.8, curtains: 3, fold: 1, rays: 0.6, height: 20 }),
        bright: auroraJob({ hem: 0.8, curtains: 3, fold: 1, rays: 1, height: 300 }),
        folded: auroraJob({ hem: 0.8, curtains: 1, fold: 1, rays: 0, height: 100 }),
        rayed: auroraJob({ hem: 0.8, curtains: 1, fold: 0, rays: 1, height: 100 }),
      }
      const A = await page.evaluate((jobs) => {
        const out = {}
        for (const [k, job] of Object.entries(jobs)) {
          const px = window.scootGl.jobPixels(job)
          const W = job.w
          const H = job.h
          // jobPixels reads GL's rows bottom up: row y (down) is GL row H - 1 - y.
          const at = (x, y) => px[((H - 1 - y) * W + x) * 4 + 3]
          let h = 0x811c9dc5
          for (let i = 0; i < px.length; i += 4) h = Math.imul(h ^ (px[i] | (px[i + 1] << 8) | (px[i + 2] << 16) | (px[i + 3] << 24)), 0x01000193) >>> 0
          const k1080 = H / job.H
          const hemY = job.hem
          const lift = ((job.curtains - 1) * 70 + job.fold * 120) * (job.H / 1080)
          const reach = hemY - lift - Math.log(2821) * job.height * (job.H / 1080)
          let below = 0
          let above = 0
          let lit = 0
          let max = 0
          for (let y = 0; y < H; y++) {
            const dy = (y + 0.5) / k1080
            for (let x = 0; x < W; x++) {
              const a = at(x, y)
              if (a > max) max = a
              if (a > 0) lit++
              if (dy > hemY + 3 && a > 0) below++
              if (dy < reach && a > 0) above++
            }
          }
          // The hem per column: the lowest lit row; its spread across the columns.
          let lo = Infinity
          let hi = -Infinity
          for (let x = 0; x < W; x += 4) {
            let y = H - 1
            while (y > 0 && at(x, y) === 0) y--
            lo = Math.min(lo, y)
            hi = Math.max(hi, y)
          }
          // The falloff: a at 100 px over the hem against 200 px, column by column (median).
          const r1 = Math.round((hemY - 100) * k1080 - 0.5)
          const r2 = Math.round((hemY - 200) * k1080 - 0.5)
          const ratios = []
          for (let x = 0; x < W; x++) if (at(x, r2) >= 20) ratios.push(at(x, r1) / at(x, r2))
          ratios.sort((p, q) => p - q)
          // Rays: how much the light changes from one column to the next, 50 px over the hem.
          const r3 = Math.round((hemY - 50) * k1080 - 0.5)
          let step = 0
          for (let x = 1; x < W; x++) step += Math.abs(at(x, r3) - at(x - 1, r3))
          out[k] = { hash: h.toString(16), below, above, lit, max, hemSpread: hi - lo, hemHigh: lo / k1080 - (hemY - lift), ratio: ratios.length ? ratios[ratios.length >> 1] : 0, step: step / (W - 1) }
        }
        return out
      }, jobs)
      const capMax = Math.ceil(255 * 0.8 + 1)
      const ok =
        A.flat.hash === A.flat2.hash &&
        Object.values(A).every((x) => x.below === 0 && x.above === 0 && x.lit > 0) &&
        Math.abs(A.flat.ratio / Math.E - 1) < 0.03 &&
        A.flat.hemSpread === 0 &&
        A.bright.max <= capMax &&
        A.bright.max >= capMax - 12 &&
        A.folded.hemSpread > 20 &&
        Object.values(A).every((x) => x.hemHigh >= -1) &&
        A.rayed.step > 3 * A.flat.step
      if (!ok) failed++
      console.log(
        `${ok ? "ok  " : "FAIL"}  aurora: lit px below the hem ${Object.values(A).reduce((a, x) => a + x.below, 0)}, above the reach ${Object.values(A).reduce((a, x) => a + x.above, 0)}; flat curtain falls ${A.flat.ratio.toFixed(3)}x from 100 to 200 px over its hem (e is 2.718), its hem ${A.flat.hemSpread === 0 ? "level" : `off by ${A.flat.hemSpread} rows`}, rgba ${A.flat.hash === A.flat2.hash ? "the same twice" : "differs"}; brightest stack ${A.bright.max} (cap ${capMax}); fold 1 moves the hem ${A.folded.hemSpread} rows, the highest hem ${Math.min(...Object.values(A).map((x) => x.hemHigh)).toFixed(1)} px under its bound; column-to-column change ${A.rayed.step.toFixed(2)} with rays 1 against ${A.flat.step.toFixed(2)} with none`,
      )
    }

    // 2e. The nebula program on its real pixels. With nothing in it, every
    // pixel is its void color. Its glow stops where nebulaRadius says (the
    // cost model's box) and fades out before it (no unlit px beside one 2 levels up), lies along the angle with stretch, and its dust
    // passes red more than blue. Its stars keep their light at every
    // output size and resolution (the pixel's footprint is added to their
    // width), most of them faint and a few bright. Its moon is lit on the
    // side its phase says, shows earthshine at new moon, keeps its halo
    // inside twice its radius (so the validator's bound, moonY less twice
    // its radius, holds its light), and its disc never draws above its top
    // (moonY less its radius) by more than a pixel (checked at new moon,
    // where it has no halo).
    {
      const { nebulaRadius } = await import("../src/wallpaper/gl/programs.ts")
      const nebulaJob = (extra, colors, out = { w: 1920, h: 1080 }) => {
        const v = validateSpec({ version: 1, seed: 13, horizon: 0.9, keepClear: { bar: false }, layers: [{ type: "shader", program: "nebula", colors: ["black", "black", "white", "white", "white"], top: 0, bottom: 1, x: 0.5, y: 0.5, reach: 0, stars: 0, moon: 0, scale: 2.5, octaves: 4, warp: 1, ...extra }] })
        if (!v.spec) throw new Error(v.errors.join("; "))
        const job = renderSpec(v.spec, pal, defaultGeometry(1920, 1080), out).gl.jobs[0]
        return colors ? { ...job, colors } : job
      }
      const K = "#000000"
      const Wh = "#ffffff"
      const glow = { reach: 200, warp: 1, dust: 0 }
      const jobs = {
        empty: nebulaJob({}, ["#203040", "#203040", "#203040", "#203040", "#203040"]),
        glow: nebulaJob(glow, [K, K, Wh, Wh, Wh]),
        long: nebulaJob({ ...glow, stretch: 4, angle: 0 }, [K, K, Wh, Wh, Wh]),
        dust: nebulaJob({ ...glow, dust: 1 }, [K, K, Wh, Wh, Wh]),
        calm: nebulaJob({ ...glow, warp: 0 }, [K, K, Wh, Wh, Wh]),
        stars: nebulaJob({ stars: 1, bright: 0 }, [K, K, Wh, Wh, Wh]),
        stars2: nebulaJob({ stars: 1, bright: 0 }, [K, K, Wh, Wh, Wh]),
        // The smallest stars, well under a pixel at a quarter of the resolution.
        tiny: nebulaJob({ stars: 1, bright: 0, starSize: 0.3 }, [K, K, Wh, Wh, Wh]),
        tiny4k: nebulaJob({ stars: 1, bright: 0, starSize: 0.3 }, [K, K, Wh, Wh, Wh], { w: 3840, h: 2160 }),
        tinyHalf: nebulaJob({ stars: 1, bright: 0, starSize: 0.3, resolution: 0.5 }, [K, K, Wh, Wh, Wh]),
        tinyQuarter: nebulaJob({ stars: 1, bright: 0, starSize: 0.3, resolution: 0.25 }, [K, K, Wh, Wh, Wh]),
        crosses: nebulaJob({ stars: 1, bright: 0.5 }, [K, K, Wh, Wh, Wh]),
        new: nebulaJob({ moon: 60, moonX: 0.5, moonY: 0.5, phase: 0, maria: 0 }, [K, K, Wh, Wh, Wh]),
        right: nebulaJob({ moon: 60, moonX: 0.5, moonY: 0.5, phase: 0.25, maria: 0 }, [K, K, Wh, Wh, Wh]),
        left: nebulaJob({ moon: 60, moonX: 0.5, moonY: 0.5, phase: 0.75, maria: 0 }, [K, K, Wh, Wh, Wh]),
        full: nebulaJob({ moon: 60, moonX: 0.5, moonY: 0.5, phase: 0.5, maria: 0 }, [K, K, Wh, Wh, Wh]),
      }
      const radius = { glow: nebulaRadius(200, 1, 1, 1080), long: nebulaRadius(200, 1, 4, 1080), dust: nebulaRadius(200, 1, 1, 1080), calm: nebulaRadius(200, 0, 1, 1080) }
      // Star cells over the canvas, each holding a star at stars 1 with its grid's keep.
      const { NEBULA_SHAPE } = await import("../src/wallpaper/gl/programs.ts")
      const candidates = NEBULA_SHAPE.cells.reduce((a, c, g) => a + NEBULA_SHAPE.keep[g] * ((1920 * 1080) / (c * c)), 0)
      const N = await page.evaluate(({ jobs, radius }) => {
        const out = {}
        for (const [k, job] of Object.entries(jobs)) {
          const px = window.scootGl.jobPixels(job)
          const W = job.w
          const H = job.h
          const kx = W / job.W
          // jobPixels reads GL's rows bottom up: row y (down) is GL row H - 1 - y.
          const i = (x, y) => ((H - 1 - y) * W + x) * 4
          let h = 0x811c9dc5
          for (let j = 0; j < px.length; j += 4) h = Math.imul(h ^ (px[j] | (px[j + 1] << 8) | (px[j + 2] << 16) | (px[j + 3] << 24)), 0x01000193) >>> 0
          const r = { hash: h.toString(16) }
          // Off the void color, anywhere (empty).
          let off = 0
          for (let j = 0; j < px.length; j += 4) off = Math.max(off, Math.abs(px[j] - 32), Math.abs(px[j + 1] - 48), Math.abs(px[j + 2] - 64))
          r.off = off
          // The glow: lit px past its radius, its brightest, its lit box, red over blue.
          const cx = job.W / 2
          const cy = job.H / 2
          const R = radius[k] ?? Infinity
          let past = 0
          let max = 0
          let x0 = Infinity
          let x1 = -Infinity
          let y0 = Infinity
          let y1 = -Infinity
          let redder = 0
          let bluer = 0
          let flux = 0
          for (let y = 0; y < H; y++) {
            for (let x = 0; x < W; x++) {
              const j = i(x, y)
              const v = px[j]
              const dx = (x + 0.5) / kx - cx
              const dy = (y + 0.5) / kx - cy
              if (v > 1 && dx * dx + dy * dy > R * R) past++
              if (v > max) max = v
              if (v > 8) {
                x0 = Math.min(x0, x)
                x1 = Math.max(x1, x)
                y0 = Math.min(y0, y)
                y1 = Math.max(y1, y)
              }
              if (px[j] - px[j + 2] >= 4) redder++
              if (px[j + 2] - px[j] >= 2) bluer++
              flux += px[j]
            }
          }
          // A hard edge in the glow's outer ring (past 0.6 of its radius,
          // where the shader stops; inside, the wisps' noise can fall to 0
          // within a pixel): next to an unlit px (0), across or down, one 2
          // or more levels up. The glow is under half a level where the
          // shader stops, so it fades to 0 through 1 there; an early stop
          // leaves a seam of 2 or more (at far 2.0 with warp 0, up to 4.7 levels).
          const ring = (x, y) => Math.hypot((x + 0.5) / kx - job.W / 2, (y + 0.5) / kx - job.H / 2) > 0.6 * R
          let edges = 0
          for (let y = 0; y < H; y++) {
            for (let x = 0; x < W; x++) {
              const a = px[i(x, y)]
              for (const b of [x > 0 ? px[i(x - 1, y)] : -1, y > 0 ? px[i(x, y - 1)] : -1]) if (b >= 0 && Math.min(a, b) === 0 && Math.abs(a - b) >= 2 && ring(x, y)) edges++
            }
          }
          r.edges = edges
          Object.assign(r, { past, max, long: (x1 - x0) / Math.max(1, y1 - y0), redder, bluer, flux: flux / (kx * kx) })
          // Stars: local peaks by height (brighter than their 8 neighbours).
          let p3 = 0
          let p16 = 0
          let p128 = 0
          for (let y = 1; y < H - 1; y += 1) {
            for (let x = 1; x < W - 1; x++) {
              const v = px[i(x, y)]
              if (v < 3) continue
              let peak = true
              for (let b = -1; b <= 1 && peak; b++) for (let a = -1; a <= 1; a++) if ((a || b) && px[i(x + a, y + b)] >= v) peak = false
              if (!peak) continue
              p3++
              if (v >= 16) p16++
              if (v >= 128) p128++
            }
          }
          Object.assign(r, { p3, p16, p128 })
          // The moon (r 60 at the center): halves of the disc, its halo, its top.
          if (job.moon) {
            let lsum = 0
            let rsum = 0
            let n = 0
            let discMax = 0
            let ring = 0
            let beyond = 0
            let top = H
            for (let y = 0; y < H; y++) {
              for (let x = 0; x < W; x++) {
                const v = px[i(x, y)]
                const dx = x + 0.5 - cx
                const dy = y + 0.5 - cy
                const d = Math.hypot(dx, dy) / 60
                if (v > 0) top = Math.min(top, y)
                if (d < 0.9) {
                  if (dx < 0) lsum += v
                  else rsum += v
                  n++
                  discMax = Math.max(discMax, v)
                } else if (d > 1.25 && d < 1.35) ring = Math.max(ring, v)
                else if (d > 2.05 && v > 0) beyond++
              }
            }
            Object.assign(r, { lr: rsum / Math.max(lsum, 1), rl: lsum / Math.max(rsum, 1), discMax, ring, beyond, moonHigh: top + 0.5 - (cy - 60) })
          }
          out[k] = r
        }
        return out
      }, { jobs, radius })
      const ok =
        N.empty.off <= 1 &&
        N.glow.past === 0 && N.long.past === 0 && N.dust.past === 0 &&
        N.glow.edges === 0 && N.long.edges === 0 && N.calm.edges === 0 && N.calm.past === 0 &&
        N.glow.max >= 60 &&
        N.long.long > 1.6 && N.glow.long < 1.3 &&
        N.glow.redder === 0 && N.dust.redder > 500 && N.dust.bluer === 0 &&
        N.stars.hash === N.stars2.hash &&
        [N.tiny4k, N.tinyHalf, N.tinyQuarter].every((t) => Math.abs(t.flux / N.tiny.flux - 1) < 0.05) &&
        N.stars.p3 > 0.25 * candidates && N.stars.p3 < 0.6 * candidates && N.stars.p128 >= 1 &&
        N.crosses.flux > 1.03 * N.stars.flux &&
        N.right.lr > 4 && N.left.rl > 4 && Math.abs(N.full.lr - 1) < 0.05 &&
        N.new.discMax >= 5 && N.new.discMax <= 20 && N.new.ring === 0 && N.full.ring > 0 &&
        [N.new, N.right, N.left, N.full].every((m) => m.beyond === 0) &&
        N.new.moonHigh >= -1
      if (!ok) failed++
      console.log(
        `${ok ? "ok  " : "FAIL"}  nebula: empty off its void by ${N.empty.off}; glow lit px past its radius ${N.glow.past + N.long.past + N.dust.past}, hard edges ${N.glow.edges + N.long.edges + N.calm.edges}, brightest ${N.glow.max}, box ${N.glow.long.toFixed(2)}:1 (stretch 4: ${N.long.long.toFixed(2)}:1); dust: ${N.dust.redder} px redder than blue (${N.dust.bluer} bluer, ${N.glow.redder} with none); stars ${N.stars.hash === N.stars2.hash ? "the same twice" : "differ"}, the smallest stars' light at 4K ${(N.tiny4k.flux / N.tiny.flux).toFixed(3)}x, at resolution 0.5 ${(N.tinyHalf.flux / N.tiny.flux).toFixed(3)}x and 0.25 ${(N.tinyQuarter.flux / N.tiny.flux).toFixed(3)}x the 1080p's, ${N.stars.p3} of ${Math.round(candidates)} stars show (${N.stars.p16} at 16 or more, ${N.stars.p128} at 128 or more), crosses add ${((N.crosses.flux / N.stars.flux - 1) * 100).toFixed(1)}%; moon lit right ${N.right.lr.toFixed(1)}x, left ${N.left.rl.toFixed(1)}x, full ${N.full.lr.toFixed(3)}, new ${N.new.discMax} (earthshine), halo ${N.full.ring} at 1.3r and ${[N.new, N.right, N.left, N.full].reduce((a, m) => a + m.beyond, 0)} px past 2r, its top (new, no halo) ${N.new.moonHigh.toFixed(1)} px from its bound`,
      )
    }

    // 2f. The caustics program on its real pixels. Every pixel of a plain
    // net (one net, no warp, no dispersion, a black-to-white ramp) is the
    // value a search of every trough in the 7x7 cells around it gives (its
    // cell's border distance, the spans of the borders near it, the fold and
    // the eye's response), within the dither: so the shader's two windows
    // never miss a nearer border, and its light is the formula's. Inside a
    // cell, away from the lines, the light changes smoothly (no step where
    // one border hands over to the next). Its light holds at 4K and, within
    // 5% (half a bitmap px widens its lines), at resolution 0.5 (lineWidth
    // is px at 1080p). Dispersion splits red from
    // blue on the lines and leaves gray gray without it; a second net adds
    // light; the same job gives the same bytes twice.
    {
      const causticsJob = (extra, out = { w: 1920, h: 1080 }) => {
        const v = validateSpec({ version: 1, seed: 29, keepClear: { bar: false }, layers: [{ type: "shader", program: "caustics", colors: ["black", "white"], cells: 10, nets: 1, warp: 0, dispersion: 0, lineWidth: 1.6, ...extra }] })
        if (!v.spec) throw new Error(v.errors.join("; "))
        return renderSpec(v.spec, pal, defaultGeometry(1920, 1080), out).gl.jobs[0]
      }
      const jobs = {
        plain: causticsJob({}),
        plain2: causticsJob({}),
        k4: causticsJob({}, { w: 3840, h: 2160 }),
        half: causticsJob({ resolution: 0.5 }),
        // The plain job with a second net: over the whole canvas at full
        // resolution two nets are past a scene's budget, but this checks the
        // shader, not the budget.
        two: { ...causticsJob({}), nets: 2 },
        disp: causticsJob({ dispersion: 1, warp: 0.8 }),
        nodisp: causticsJob({ warp: 0.8 }),
      }
      const C = await page.evaluate(({ jobs }) => {
        // The program's own math, in doubles: PCG, the troughs, every bisector.
        const pcg = (v) => {
          const st = (Math.imul(v, 747796405) + 2891336453) >>> 0
          const w = Math.imul(((st >>> ((st >>> 28) + 4)) ^ st) >>> 0, 277803737) >>> 0
          return ((w >>> 22) ^ w) >>> 0
        }
        const out = {}
        for (const [k, job] of Object.entries(jobs)) {
          const px = window.scootGl.jobPixels(job)
          const W = job.w
          const H = job.h
          const i = (x, y) => ((H - 1 - y) * W + x) * 4
          let h = 0x811c9dc5
          for (let j = 0; j < px.length; j += 4) h = Math.imul(h ^ (px[j] | (px[j + 1] << 8) | (px[j + 2] << 16) | (px[j + 3] << 24)), 0x01000193) >>> 0
          const r = { hash: h.toString(16) }
          let flux = 0
          let split = 0
          let grayOff = 0
          let max = 0
          for (let j = 0; j < px.length; j += 4) {
            flux += px[j + 1]
            max = Math.max(max, px[j + 1])
            if (Math.abs(px[j] - px[j + 2]) >= 12) split++
            grayOff = Math.max(grayOff, Math.abs(px[j] - px[j + 1]), Math.abs(px[j + 2] - px[j + 1]))
          }
          Object.assign(r, { flux: flux / (W * H), split, grayOff, max })
          // A step inside a cell: two neighbours, both dim (under 60), more than 10 levels apart.
          let steps = 0
          for (let y = 0; y < H; y++)
            for (let x = 1; x < W; x++) {
              const a = px[i(x, y) + 1]
              const b = px[i(x - 1, y) + 1]
              if (a < 60 && b < 60 && Math.abs(a - b) > 10) steps++
            }
          r.steps = steps
          if (k === "plain") {
            const seed = job.seed >>> 0
            const hash2 = (x, y) => pcg((Math.imul(x, 1597334677) ^ Math.imul(y, 3812015801) ^ seed) >>> 0)
            const CJ = 0.6
            const trough = (cx, cy) => {
              const hh = hash2(cx + 9973, cy - 7919)
              return [cx + 0.5 + CJ * ((hh & 65535) / 65535 - 0.5), cy + 0.5 + CJ * ((hh >>> 16) / 65535 - 0.5)]
            }
            const kx = W / job.W
            const ky = H / job.H
            const cells = job.cells
            const lw = job.lineWidth / kx
            const hp = 0.5 / kx
            const w = (Math.sqrt(lw * lw + hp * hp) * cells) / job.W
            const f0 = Math.sqrt(w / (0.5 + w))
            const fold = (d) => Math.max(Math.sqrt(w / (Math.abs(d) + w)) - f0, 0) / (1 - f0)
            const smooth = (e0, e1, x) => {
              const t = Math.min(Math.max((x - e0) / (e1 - e0), 0), 1)
              return t * t * (3 - 2 * t)
            }
            let worst = 0
            let off = 0
            for (let y = 0; y < H; y += 3)
              for (let x = 0; x < W; x += 3) {
                const qx = (((x + 0.5) / kx - job.W / 2) * cells) / job.W
                const qy = (((y + 0.5) / ky - job.H / 2) * cells) / job.W
                const cx = Math.floor(qx)
                const cy = Math.floor(qy)
                let a = null
                let best = Infinity
                const all = []
                for (let b = -3; b <= 3; b++)
                  for (let c = -3; c <= 3; c++) {
                    const t = trough(cx + c, cy + b)
                    all.push(t)
                    const d = (t[0] - qx) ** 2 + (t[1] - qy) ** 2
                    if (d < best) {
                      best = d
                      a = t
                    }
                  }
                const ds = []
                for (const t of all) {
                  if (t === a) continue
                  const ex = t[0] - a[0]
                  const ey = t[1] - a[1]
                  const L = Math.hypot(ex, ey)
                  ds.push([((0.5 * ex + a[0] - qx) * ex + (0.5 * ey + a[1] - qy) * ey) / L, L])
                }
                const d1 = Math.min(...ds.map((u) => u[0]))
                let sw = 0
                let sl = 0
                for (const [d, Ld] of ds) {
                  const wt = Math.max(1 - (d - d1) / 0.08, 0)
                  sw += wt
                  sl += wt * Ld
                }
                const span = sl / sw
                const L = fold(d1) * (0.35 + 0.65 * smooth(0.3, 1.3, span))
                const want = Math.min((1 - Math.exp(-1.6 * L)) / (1 - Math.exp(-1.6)), 1) * 255
                const e = Math.abs(px[i(x, y) + 1] - want)
                worst = Math.max(worst, e)
                if (e > 1.5) off++
              }
            Object.assign(r, { worst, off })
          }
          out[k] = r
        }
        return out
      }, { jobs })
      const ok =
        C.plain.hash === C.plain2.hash &&
        C.plain.off === 0 &&
        C.plain.steps === 0 && C.two.steps === 0 &&
        Math.abs(C.k4.flux / C.plain.flux - 1) < 0.03 && Math.abs(C.half.flux / C.plain.flux - 1) < 0.05 &&
        C.two.flux > 1.15 * C.plain.flux && C.two.max <= 255 &&
        C.plain.grayOff <= 1 && C.nodisp.grayOff <= 1 && C.disp.split > 2000 && C.nodisp.split === 0
      if (!ok) failed++
      console.log(
        `${ok ? "ok  " : "FAIL"}  caustics: plain net off the full search by ${C.plain.worst.toFixed(2)} levels at worst (${C.plain.off} px over 1.5), rgba ${C.plain.hash === C.plain2.hash ? "the same twice" : "differs"}; steps inside cells ${C.plain.steps + C.two.steps}; light at 4K ${(C.k4.flux / C.plain.flux).toFixed(3)}x and at resolution 0.5 ${(C.half.flux / C.plain.flux).toFixed(3)}x the 1080p's; a second net ${(C.two.flux / C.plain.flux).toFixed(2)}x the light; dispersion 1 splits red from blue at ${C.disp.split} px (${C.nodisp.split} without, gray off by ${Math.max(C.plain.grayOff, C.nodisp.grayOff)})`,
      )
    }

    // 3. The bake's composite: plus-lighter adds, a half-size bitmap stretches.
    const comp = await page.evaluate(async () => {
      // A 2x2 bitmap of premultiplied (64, 64, 64, 64): white at a quarter.
      const src = document.createElement("canvas")
      src.width = 2
      src.height = 2
      const sx = src.getContext("2d")
      sx.fillStyle = "rgba(255,255,255,0.25)"
      sx.fillRect(0, 0, 2, 2)
      const url = src.toDataURL("image/png")
      const raster = async (style) => {
        const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8" viewBox="0 0 8 8"><defs><image id="b" href="${url}" x="0" y="0" width="8" height="8" preserveAspectRatio="none"/></defs><rect width="8" height="8" fill="#404040"/><use href="#b"${style}/></svg>`
        const img = new Image()
        img.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(svg)
        await img.decode()
        const c = document.createElement("canvas")
        c.width = 8
        c.height = 8
        const ctx = c.getContext("2d")
        ctx.drawImage(img, 0, 0)
        return [...ctx.getImageData(4, 4, 1, 1).data]
      }
      return { add: await raster(' style="mix-blend-mode:plus-lighter"'), normal: await raster("") }
    })
    // add: 0x40 + 0x40 = 0x80; normal: 0x40 + 0x40 * 0.75 = 0x70 (a level either way for the PNG's rounding).
    const near = (px, v) => px.slice(0, 3).every((c) => Math.abs(c - v) <= 1) && px[3] === 255
    const okComp = near(comp.add, 0x80) && near(comp.normal, 0x70)
    if (!okComp) failed++
    console.log(`${okComp ? "ok  " : "FAIL"}  composite in the bake's rasterizer: add ${JSON.stringify(comp.add)} (want 128), normal ${JSON.stringify(comp.normal)} (want 112)`)

    // 4. The G-buffer ID draws' pooled targets: the second draw at one size makes none and draws the same pixels.
    {
      const v = validateSpec({ version: 1, seed: 7, grain: 0, layers: [{ type: "sky" }, { type: "terrain3d", detail: 32 }], style: [{ type: "quantize", roles: ["ink", "paper"], dither: "none", layers: [1] }] })
      if (!v.spec) throw new Error(v.errors.join("; "))
      const idJob = renderSpec(v.spec, pal, defaultGeometry(1920, 1080), { w: 960, h: 540 }).gl.jobs.find((j) => j.id)
      const pool = await page.evaluate((job) => {
        const hash = (px) => {
          let h = 0x811c9dc5
          for (let i = 0; i < px.length; i++) h = Math.imul(h ^ px[i], 0x01000193) >>> 0
          return h.toString(16)
        }
        const before = window.scootGl.glCache().idTargetsMade
        const first = hash(window.scootGl.drawIdJobSync(job).pixels)
        const made = window.scootGl.glCache().idTargetsMade - before
        const second = hash(window.scootGl.drawIdJobSync(job).pixels)
        const cache = window.scootGl.glCache()
        return { made, again: cache.idTargetsMade - before - made, kept: cache.idTargets, first, second }
      }, idJob)
      const okPool = pool.made >= 1 && pool.again === 0 && pool.kept <= 2 && pool.first === pool.second
      if (!okPool) failed++
      console.log(`${okPool ? "ok  " : "FAIL"}  ID targets pooled: the first draw made ${pool.made}, the second ${pool.again} (${pool.kept} kept), pixels ${pool.first === pool.second ? "the same" : `${pool.first} then ${pool.second}`}`)
    }

    // 5. The direct composite of what no library scene has, against the lossless data-URL embed: an added layer at
    // half resolution and a quarter-resolution one over it (the SVG stretches a blended image in a layer of its own);
    // and a terrain whose style chain reads the G-buffer (its ID bitmap drawn first, the color layer composited).
    {
      const { jobKey } = await import("../src/wallpaper/gl/jobs.ts")
      const fixtures = {
        "an added half-resolution layer and a quarter-resolution one over it": { version: 1, seed: 5, grain: 0.04, layers: [{ type: "sky" }, { type: "sun" }, { type: "shader", program: "clouds", colors: ["black", "sky-mid", "horizon", "white"], top: "bar", feather: 60, bottom: 0.6, octaves: 3, blend: "add", resolution: 0.5 }, { type: "ridges" }, { type: "shader", program: "warp", colors: ["far", "horizon"], top: 0.8, octaves: 2, resolution: 0.25 }] },
        "a terrain under a chain that reads the G-buffer": { version: 1, seed: 7, grain: 0, layers: [{ type: "sky" }, { type: "terrain3d", detail: 32 }, { type: "sun" }], style: [{ type: "quantize", roles: ["ink", "paper"], dither: "none", layers: [1] }] },
      }
      // 16:9 (the design's aspect), and 16:10 and 9:16, where the SVG's slice crops the GL image like every layer;
      // 1680x1050 scales the design down, so it must keep the data-URL path (bake.cjs upscaled).
      for (const size of [{ w: 1920, h: 1080 }, { w: 2560, h: 1600 }, { w: 1080, h: 1920 }, { w: 1680, h: 1050, fallback: true }])
      for (const [name, raw] of Object.entries(fixtures)) {
        const v = validateSpec(raw)
        if (!v.spec) throw new Error(`${name}: ${v.errors.join("; ")}`)
        const bakeOf = async (as) => {
          const ctx = { page, renderSpec, defaultGeometry, jobKey, glLoaded: true, ...as }
          const r = await renderWithGl(ctx, v.spec, pal, size)
          if (r.errors.length) throw new Error(`${name}: ${r.errors.join("; ")}`)
          const buf = await rasterWithGl(ctx, r, size)
          return { direct: !!r.plan, layers: r.glLayers.map((l) => l.rgba), img: await decodeRgba(page, buf) }
        }
        // A fallback bake is the data-URL path itself (lossy WebP bitmaps): held to it exactly, not to the lossless embed.
        const [direct, again, ref] = [await bakeOf({}), await bakeOf({}), await bakeOf({ direct: false, png: !size.fallback })]
        const p = comparePerceptual(direct.img.rgba, ref.img.rgba, size.w, size.h, Math.round(defaultGeometry(size.w, size.h).barBottom))
        const same = JSON.stringify(direct.layers) === JSON.stringify(ref.layers) && JSON.stringify(direct.layers) === JSON.stringify(again.layers) && Buffer.compare(Buffer.from(direct.img.rgba), Buffer.from(again.img.rgba)) === 0
        const exact = !size.fallback || Buffer.compare(Buffer.from(direct.img.rgba), Buffer.from(ref.img.rgba)) === 0
        const okRef = direct.direct === !size.fallback && p.pass && exact && same && direct.layers.every(Boolean)
        if (!okRef) failed++
        const how = size.fallback ? (direct.direct ? ", composited directly though DOWNSCALED" : ", downscaled: the data-URL path") : direct.direct ? "" : ", NOT composited directly"
        console.log(`${okRef ? "ok  " : "FAIL"}  ${size.fallback ? "bake" : "direct composite"} of ${name} at ${size.w}x${size.h} (${direct.layers.length} GL job(s)${how}): twice ${same ? "the same" : "DIFFERENT"}; against the ${size.fallback ? "WebP" : "lossless"} embed ${p.differing} px differ, max ΔE00 ${p.maxDeltaE.toFixed(3)}${p.pass ? "" : ` (${p.failures.join("; ")})`}`)
      }
    }
  } finally {
    await closeBrowser(browser)
  }
  return failed
}

main().catch((e) => {
  console.error(e)
  process.exit(1)
})
