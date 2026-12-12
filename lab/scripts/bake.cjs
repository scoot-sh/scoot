// Shared by the scripts that bake scenes in headless Chromium
// (wallpapers.cjs, gl-determinism.cjs, verify-bakes.cjs and style-check.cjs):
// launching the browser the way every baked WebP is made and fingerprinting
// it, drawing a scene's WebGL layers in the page (hashing each layer's raw
// RGBA), rasterizing the SVG, then its style chain, then its grain, and
// bounding each job: a wall clock (--max-ms) that kills the browser, and a
// buffer budget (--max-mb) checked before anything draws.

const crypto = require("node:crypto")
const fs = require("node:fs")
const path = require("node:path")
const { pathToFileURL } = require("node:url")

const QUALITY = 0.9
/** The size a shipped look's wallpaper.webp is baked at. */
const SHIP = [2560, 1440]
const LAB = path.join(__dirname, "..")

// WebGL on SwiftShader whatever the machine has, and the 2D canvas kept on
// the CPU rasterizer (the SwiftShader switch alone moves it to the GPU path,
// which changed every shipped WebP's bytes): the same bytes on every run in
// one Chromium build on one machine (SwiftShader's JIT may pick different
// instructions on a CPU with other features, so another machine can differ).
const ARGS = ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--disable-accelerated-2d-canvas"]

// The lockfile's playwright-core (a lab devDependency, no browsers of its
// own: CHROME names one), else a `playwright` on NODE_PATH.
function playwright() {
  try {
    return require("playwright-core")
  } catch {
    return require("playwright")
  }
}

const sha256 = (buf) => crypto.createHash("sha256").update(buf).digest("hex")

/** The bundle's default entry: the GL layers' renderer and the style chain's runner. */
const PAGE_ENTRY = path.join(LAB, "src", "wallpaper", "chain", "page.ts")

const bundled = new Map()

/**
 * The GL renderer and the style runner as one script for the page
 * (window.scootGl), built by vite in memory once per entry per run. `entry`
 * swaps the entry (the style checks bundle their fixture stages with it).
 */
function glBundle(entry = PAGE_ENTRY) {
  if (!bundled.has(entry)) bundled.set(entry, buildGlBundle(entry))
  return bundled.get(entry)
}

async function buildGlBundle(entry) {
  const { build } = await import("vite")
  const out = await build({
    configFile: false,
    logLevel: "silent",
    build: { write: false, minify: false, lib: { entry, formats: ["iife"], name: "scootGl", fileName: () => "gl.js" } },
  })
  const chunks = (Array.isArray(out) ? out : [out]).flatMap((o) => o.output)
  const code = chunks.find((c) => c.type === "chunk")?.code
  if (!code) throw new Error("vite produced no GL bundle")
  return code
}

// --- the toolchain fingerprint ---------------------------------------------------

// The CPU features SwiftShader's JIT (Subzero), Skia's CPU raster and libwebp
// pick code paths by: the SIMD families on x86 (sse*, ssse3, pni = SSE3,
// avx*, fma, f16c, bmi*) and on ARM (asimd, sve*). A machine that differs in
// one of these can draw other bytes; the rest of the flags cannot change a pixel.
const PIXEL_CPU_FLAGS = /^(sse|ssse3|pni|avx|fma|f16c|bmi|asimd|sve)/

/** This machine's CPU flags: the ones that can change a pixel, listed, and a hash of all of them (null where /proc/cpuinfo is not there). */
function cpuFlags(cpuinfo) {
  let text = cpuinfo
  if (text === undefined) {
    try {
      text = fs.readFileSync("/proc/cpuinfo", "utf8")
    } catch {
      return null
    }
  }
  const line = text.split("\n").find((l) => /^(flags|Features)\s*:/.test(l))
  if (!line) return null
  const all = [...new Set(line.slice(line.indexOf(":") + 1).trim().split(/\s+/).filter(Boolean))].sort()
  return { relevant: all.filter((f) => PIXEL_CPU_FLAGS.test(f)), all: sha256(all.join(" ")).slice(0, 16) }
}

/**
 * A hash of JavaScript as code: parsed and printed back without comments
 * (TypeScript's parser and printer), so a comment, a bundler's path
 * annotation or reformatting never changes it and any change to what runs
 * does.
 */
function codeHash(text) {
  const ts = require("typescript")
  const sf = ts.createSourceFile("code.js", text, ts.ScriptTarget.Latest, false, ts.ScriptKind.JS)
  const printed = ts.createPrinter({ removeComments: true }).printFile(sf)
  return sha256(printed).slice(0, 16)
}

/**
 * A hash of the GL renderer and the style chain's runner as the page runs
 * them: the vite bundle of src/wallpaper/chain/page.ts (gl/draw.ts and
 * chain/run.ts) with everything they import and three.js inlined, as code
 * (codeHash: comments, the bundler's path annotations and whitespace left
 * out). A GL layer's or a chain's pixels can change only if this does (or
 * the environment does).
 */
async function glSourceHash() {
  return codeHash(await glBundle())
}

/** The three.js version the GL layers draw with (also inside glSourceHash; recorded to say why it moved). */
function threeVersion() {
  return JSON.parse(fs.readFileSync(path.join(LAB, "node_modules", "three", "package.json"), "utf8")).version
}

/**
 * The page's WebGL as the bake sees it. Throws (before any GL job draws)
 * when it is not WebGL2 on SwiftShader: a browser without it would bake a
 * scene's GL layers as nothing, or on a GPU, and still write a WebP.
 */
async function probeGl(page) {
  const gl = await page.evaluate(() => {
    const c = document.createElement("canvas")
    const ctx = c.getContext("webgl2")
    if (!ctx) return null
    const ext = ctx.getExtension("WEBGL_debug_renderer_info")
    const info = {
      version: ctx.getParameter(ctx.VERSION),
      renderer: ext ? ctx.getParameter(ext.UNMASKED_RENDERER_WEBGL) : null,
      vendor: ext ? ctx.getParameter(ext.UNMASKED_VENDOR_WEBGL) : null,
      maxSamples: ctx.getParameter(ctx.MAX_SAMPLES),
    }
    ctx.getExtension("WEBGL_lose_context")?.loseContext()
    return info
  })
  return assertSwiftShader(gl)
}

/** `gl` (probeGl's reading of the page), or a throw unless it is WebGL2 on SwiftShader. */
function assertSwiftShader(gl) {
  if (!gl) throw new Error("no WebGL2 context in the bake's browser: refusing to bake (GL layers would be left out). Is CHROME a Chromium with SwiftShader?")
  if (!/^WebGL 2\./.test(gl.version ?? "")) throw new Error(`the bake's context is ${gl.version ?? "of no known version"}, not WebGL 2: refusing to bake`)
  if (!/SwiftShader/i.test(gl.renderer ?? ""))
    throw new Error(`the bake's WebGL is not SwiftShader (renderer: ${gl.renderer ?? "hidden"}): refusing to bake on a GPU or an unknown rasterizer (the flags are ${ARGS.join(" ")})`)
  return gl
}

/**
 * The environment a bake ran in: the browser build, its WebGL, the bake
 * flags and the CPU features that pick code paths. Two bakes of one source
 * in one environment give the same bytes; manifest.cjs says how a
 * difference here is judged.
 */
async function toolchain(browser, page) {
  const gl = await probeGl(page)
  return {
    chromium: browser.version(),
    webgl: gl.version,
    renderer: gl.renderer,
    vendor: gl.vendor,
    maxSamples: gl.maxSamples,
    args: ARGS,
    cpu: cpuFlags(),
  }
}

/** The browser every bake uses. */
function launch() {
  return playwright().chromium.launch({ executablePath: process.env.CHROME || undefined, args: ARGS })
}

/** Launch the bake's browser and a page, and fingerprint them; throws (and closes the browser) when WebGL2 on SwiftShader is missing. */
async function open() {
  const chrome = process.env.CHROME
  if (chrome) {
    try {
      fs.accessSync(chrome, fs.constants.X_OK)
    } catch {
      throw new Error(`CHROME=${chrome} is not an executable file (did \`nix build\` fail?)`)
    }
  }
  const browser = await launch()
  try {
    const page = await browser.newPage()
    return { browser, page, toolchain: await toolchain(browser, page) }
  } catch (e) {
    await browser.close()
    throw e
  }
}

/** Close the browser, giving up after 10 s (a renderer stuck in a draw can hold up a graceful close); the process exit kills what is left. */
async function closeBrowser(browser) {
  let timer
  await Promise.race([browser.close().catch(() => undefined), new Promise((r) => (timer = setTimeout(r, 10_000)))])
  clearTimeout(timer)
}

// --- bounds: a wall clock per job and a buffer budget ------------------------------

/**
 * The default wall clock for one job (a scene at one size: its GL draws, its
 * raster, its encode). Fixed rather than derived from the spec's raster
 * estimate: the estimate is calibrated against the lab's 2 s ceiling at
 * 1080p on a quiet machine, and a shared CI runner on SwiftShader is not
 * one, so a derived bound would flake. Every shipped look bakes at 2560x1440
 * in under 1 s and the heaviest 4K GL scene in a few: 60 s says only that a
 * job is stuck, which is what it is for.
 */
const MAX_MS = 60_000
/**
 * The default buffer budget per job, in MB (10^6 bytes). The largest a valid
 * spec can reach at 4K (three full-size GL layers, the LIMITS.gl cap, about
 * 796 MB, plus a style chain that reads the G-buffer and holds the most
 * targets, about 353 MB more: 1149 MB by estimateBytes) is under it, so
 * every scene passes at every size up to 4K and an 8K GL bake is refused.
 * The chain that holds the most is two lens-only films (film, the one
 * convolution stage, fills 6 of the 12 passes): 2 full-size, 2 half-size and
 * 2 quarter-size targets live at once; a point-wise chain holds one target.
 */
const MAX_MB = 1280
/** The samples of the GL canvas's multisampled buffer (antialias: true; Chromium takes 4). */
const MSAA_SAMPLES = 4
/** The output-size frames a style chain holds besides its targets (estimateBytes). */
const CHAIN_FRAMES = 4
/** The output-size frames reading the G-buffer adds (estimateBytes). */
const GBUFFER_FRAMES = 4

/** The longest timer setTimeout keeps (2^31 - 1 ms); a longer one fires at once. */
const TIMER_MAX_MS = 2 ** 31 - 1

/**
 * --max-ms and --max-mb from `args` (`--max-ms N` or `--max-ms=N`; defaults
 * MAX_MS, MAX_MB), and the args without them. Throws on a value that is not
 * a positive number, a --max-ms past TIMER_MAX_MS, and any other --max-* flag.
 */
function bakeLimits(args) {
  const rest = []
  const out = { maxMs: MAX_MS, maxMb: MAX_MB }
  for (let i = 0; i < args.length; i++) {
    if (!args[i].startsWith("--max-")) {
      rest.push(args[i])
      continue
    }
    const eq = args[i].indexOf("=")
    const flag = eq < 0 ? args[i] : args[i].slice(0, eq)
    const key = flag === "--max-ms" ? "maxMs" : flag === "--max-mb" ? "maxMb" : null
    if (!key) throw new Error(`${flag}: not a bake flag (--max-ms N, default ${MAX_MS}; --max-mb N, default ${MAX_MB})`)
    const raw = eq < 0 ? args[++i] : args[i].slice(eq + 1)
    const v = raw === undefined || raw === "" ? NaN : Number(raw)
    if (!Number.isFinite(v) || v <= 0) throw new Error(`${flag} takes a positive number, not ${raw || "nothing"}`)
    if (key === "maxMs" && v > TIMER_MAX_MS) throw new Error(`${flag} takes at most ${TIMER_MAX_MS} (about 24.8 days), not ${raw}`)
    out[key] = v
  }
  return { ...out, rest }
}

/**
 * A budget proxy for the page buffers a job holds at once, made before
 * anything draws, not a measurement: at the output size, the decoded SVG image, the 2D
 * canvas and the grain's getImageData copy; for each GL job at its size, the
 * multisampled buffer, the resolved (preserved) drawing buffer, the hash's
 * readPixels copy and its bitmap decoded into the SVG. Strings (the SVG, the
 * WebP data URLs) are left out: they are a fraction of a frame. Two
 * errors pull opposite ways: the renderer's multisampled depth buffer
 * (about 16 B/px) is left out, and the multisampled color buffer is
 * counted per GL job although the page reuses one renderer. So a one-layer
 * scene is estimated low (at 4K about 332 MB against about 465 MB) and a
 * two-layer one about even (the extra color buffer and the missing depth
 * buffer are the same size), and a three-layer one high by one color
 * buffer. MAX_MB leaves headroom over the three-layer 4K worst case either way.
 *
 * `chain` (chainBuffers, or null for a scene without a style chain) adds
 * what the chain holds while it runs: CHAIN_FRAMES output-size frames (its
 * getImageData copy, its input texture, and two more the browser holds for
 * the upload and the readback), every target the runner makes
 * (`targetPixels`); and, when it reads the G-buffer, GBUFFER_FRAMES more
 * (the decoded ID image, the canvas it is drawn into, that canvas's
 * getImageData copy and the G-buffer texture). This term errs low, by a
 * third to half a frame on one run: measured at 4K (scripts/style-check.cjs
 * and gbuffer-check.cjs, the browser's resident memory over one run) a
 * one-target chain adds 176 MB against 166 estimated, each further target
 * 32 MB against 33, and the G-buffer about 138 MB (105 measured with the ID
 * image already decoded, plus that image's frame) against 133. Repeated
 * runs in one page grow past it until the garbage collector catches up (ten
 * 4K runs: +264 MB plain, +457 MB with the G-buffer). Not counted either:
 * the targets an earlier job left in the runner's pool beyond what this job reuses (at another size, or extra at the same size),
 * freed when this job's run ends; that job passed this budget at its own
 * size, and its targets are at most this term's at that size.
 */
function estimateBytes(w, h, glJobs, samples = MSAA_SAMPLES, chain = null) {
  let bytes = w * h * 4 * 3
  for (const j of glJobs) bytes += j.w * j.h * 4 * (samples + 3)
  if (chain) bytes += (w * h * (CHAIN_FRAMES + (chain.gbuffer ? GBUFFER_FRAMES : 0)) + chain.targetPixels) * 4
  return bytes
}


/** What a render's style job (`r.style`, or null) holds at w x h, for estimateBytes: its targets' peak pixels and whether it reads the G-buffer. */
async function chainBuffers(job, w, h) {
  if (!job) return null
  const { planJob, peakTargetPixels } = await import(pathToFileURL(path.join(LAB, "src", "wallpaper", "chain", "plan.ts")).href)
  const plan = planJob(job, w / job.W)
  return { targetPixels: peakTargetPixels(plan, w, h), gbuffer: plan.gbuffer }
}

/** A job that passed its wall clock: the browser was killed. */
class BakeTimeout extends Error {}

/**
 * Run `fn` (one job in the browser's page) against a wall clock of `ms`.
 * Past it, the browser is closed (killing the page wherever it is stuck) and
 * this throws a BakeTimeout naming `label`; the browser is gone, so the run
 * ends there.
 */
async function withDeadline(browser, label, ms, fn) {
  let timer
  const job = fn()
  job.catch(() => undefined) // its failure after a kill is the kill's
  const expired = new Promise((_, reject) => {
    timer = setTimeout(() => reject(new BakeTimeout(`${label}: the bake passed --max-ms ${ms} ms; killed the browser`)), ms)
  })
  try {
    return await Promise.race([job, expired])
  } catch (e) {
    if (e instanceof BakeTimeout) await closeBrowser(browser)
    throw e
  } finally {
    clearTimeout(timer)
  }
}

/** The page's JS heap in use, in MB (CDP Performance.getMetrics JSHeapUsedSize); null where CDP cannot say. */
async function heapMb(ctx) {
  try {
    if (!ctx.cdp) {
      ctx.cdp = await ctx.page.context().newCDPSession(ctx.page)
      await ctx.cdp.send("Performance.enable")
    }
    const { metrics } = await ctx.cdp.send("Performance.getMetrics")
    const m = metrics.find((x) => x.name === "JSHeapUsedSize")
    return m ? m.value / 1e6 : null
  } catch {
    return null
  }
}

// --- drawing ---------------------------------------------------------------------

/**
 * Draw one GL job in the page: its bitmap's data URL, and a 64-bit hash of
 * its raw RGBA (two 32-bit FNV-1a passes over the pixel words from different
 * seeds; crypto.subtle needs a secure context, which about:blank is not).
 * One draw serves both: the pixels are read back from the canvas the bitmap
 * is encoded from (its drawing buffer is preserved). A terrain's G-buffer ID
 * job (a chain that reads the G-buffer) draws apart, without multisampling,
 * and encodes losslessly, as drawJob does.
 */
function drawHashed(page, job) {
  return page.evaluate(async (j) => {
    const hash = (bytes) => {
      const px = new Uint32Array(bytes.buffer, bytes.byteOffset, bytes.byteLength >> 2)
      let a = 0x811c9dc5
      let b = 0x01000193
      for (let i = 0; i < px.length; i++) {
        a = Math.imul(a ^ px[i], 0x01000193) >>> 0
        b = Math.imul(b ^ px[i] ^ i, 0x5bd1e995) >>> 0
      }
      return a.toString(16).padStart(8, "0") + b.toString(16).padStart(8, "0")
    }
    if ((j.kind === "terrain3d" || j.kind === "scene3d") && j.id) {
      const { pixels } = window.scootGl.drawIdJobSync(j)
      return { rgba: hash(pixels), url: await window.scootGl.encodePng(pixels, j.w, j.h) }
    }
    const { canvas } = window.scootGl.drawJobSync(j)
    const gl = canvas.getContext("webgl2")
    const bytes = new Uint8Array(canvas.width * canvas.height * 4)
    gl.readPixels(0, 0, canvas.width, canvas.height, gl.RGBA, gl.UNSIGNED_BYTE, bytes)
    const rgba = hash(bytes)
    const url = await window.scootGl.encodeCanvas(canvas)
    return { rgba, url }
  }, job)
}

/**
 * Render a validated spec with its GL layers drawn in `page`: every job's
 * bitmap first, then the SVG with them embedded. Throws on any render error
 * or a layer still pending. `r.glLayers` lists each GL job's kind, key, raw
 * RGBA hash and encoded bitmap's hash, in draw order.
 */
async function renderWithGl(ctx, spec, palette, size) {
  const { renderSpec, defaultGeometry, jobKey } = ctx
  const geo = defaultGeometry(1920, 1080)
  let r = renderSpec(spec, palette, geo, size)
  const estimateMb = estimateBytes(size.w, size.h, r.gl.jobs, MSAA_SAMPLES, await chainBuffers(r.style, size.w, size.h)) / 1e6
  const maxMb = ctx.maxMb ?? MAX_MB
  if (estimateMb > maxMb)
    throw new Error(`its buffers at ${size.w}x${size.h} come to about ${Math.round(estimateMb)} MB (${r.gl.jobs.length} GL layer(s)${r.style ? ", a style chain" : ""}), over --max-mb ${maxMb}: refusing to bake`)
  const glLayers = []
  if ((r.gl.jobs.length || r.style) && !ctx.glLoaded) {
    await ctx.page.addScriptTag({ content: await glBundle() })
    ctx.glLoaded = true
  }
  if (r.gl.jobs.length) {
    const bitmaps = new Map()
    for (const job of r.gl.jobs) {
      const { url, rgba } = await drawHashed(ctx.page, job)
      bitmaps.set(jobKey(job), url)
      glLayers.push({ kind: job.kind, key: jobKey(job), rgba, bitmap: sha256(url).slice(0, 16) })
    }
    r = renderSpec(spec, palette, geo, size, undefined, (job) => bitmaps.get(jobKey(job)) ?? null)
    if (r.gl.pending.length) throw new Error(`GL layers ${r.gl.pending.join(", ")} still pending`)
  }
  r.glLayers = glLayers
  r.estimateMb = estimateMb
  return r
}

/**
 * Bake one job, bounded: render `spec` at `size` with its GL layers and
 * rasterize it, within ctx.maxMs (killing the browser past it) and refusing
 * a spec over ctx.maxMb before anything draws. Every error names `label`.
 * Returns the render, the WebP bytes and `memory` for the manifest: the
 * buffer estimate and the page's JS heap sampled after the GL draws and
 * after the raster (the peak of the two; canvas and GL buffers live outside
 * the JS heap, which the estimate covers).
 */
async function bakeJob(ctx, label, spec, palette, size) {
  return withDeadline(ctx.browser, label, ctx.maxMs ?? MAX_MS, async () => {
    let r
    try {
      r = await renderWithGl(ctx, spec, palette, size)
    } catch (e) {
      throw new Error(`${label}: ${e.message}`)
    }
    if (r.errors.length) throw new Error(`${label}: ${r.errors.join("; ")}`)
    const drawn = await heapMb(ctx)
    const buf = await rasterize(ctx.page, r.svg, size.w, size.h, r.grain, undefined, r.style)
    const rastered = await heapMb(ctx)
    const peaks = [drawn, rastered].filter((v) => v !== null)
    const memory = { estimateMb: Math.round(r.estimateMb), jsHeapPeakMb: peaks.length ? Number(Math.max(...peaks).toFixed(1)) : null }
    return { r, buf, memory }
  })
}

/**
 * Rasterize an SVG in the page at w x h, run its style chain (a render's
 * `style`, or null; it needs the bundle in the page, which renderWithGl
 * loads), and bake the grain in: the WebP bytes.
 */
async function rasterize(page, svg, w, h, grain, quality = QUALITY, style = null) {
  const dataUrl = await page.evaluate(
    async ({ text, w, h, q, amp, style }) => {
      const img = new Image()
      img.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(text)
      await img.decode()
      const c = document.createElement("canvas")
      c.width = w
      c.height = h
      const ctx = c.getContext("2d")
      ctx.drawImage(img, 0, 0, w, h)
      if (style) window.scootGl.styleCanvas(c, style, await window.scootGl.idImage(style))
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
    { text: svg, w, h, q: quality, amp: grain * 100, style },
  )
  return Buffer.from(dataUrl.split(",")[1], "base64")
}

/** Decode an image file's bytes in the page: its size and RGBA, top row first, unconverted. */
async function decodeRgba(page, buf, mime = "image/webp") {
  const r = await page.evaluate(
    async ({ b64, mime }) => {
      const bin = atob(b64)
      const bytes = new Uint8Array(bin.length)
      for (let i = 0; i < bin.length; i++) bytes[i] = bin.charCodeAt(i)
      const bmp = await createImageBitmap(new Blob([bytes], { type: mime }), { colorSpaceConversion: "none", premultiplyAlpha: "none" })
      const c = document.createElement("canvas")
      c.width = bmp.width
      c.height = bmp.height
      const ctx = c.getContext("2d", { willReadFrequently: true })
      ctx.drawImage(bmp, 0, 0)
      bmp.close()
      const d = ctx.getImageData(0, 0, c.width, c.height).data
      // Back as base64, in slices (one String.fromCharCode call per 32 KiB).
      let s = ""
      for (let i = 0; i < d.length; i += 0x8000) s += String.fromCharCode.apply(null, d.subarray(i, i + 0x8000))
      return { w: c.width, h: c.height, b64: btoa(s) }
    },
    { b64: buf.toString("base64"), mime },
  )
  return { w: r.w, h: r.h, rgba: new Uint8Array(Buffer.from(r.b64, "base64")) }
}

// --- the source fingerprint --------------------------------------------------------

/**
 * A hash of what the bake rasterizes, computed in Node with no browser: the
 * scene's SVG at `size` (every GL layer stood in for by its job's key, so
 * the hash holds the job but not the browser's bitmap) and its grain. Any
 * change to the generator that changes a shipped picture changes this; an
 * edit that does not (a comment, a refactor) leaves it alone.
 */
function svgHash(ctx, spec, palette, size) {
  const { renderSpec, defaultGeometry, jobKey } = ctx
  const r = renderSpec(spec, palette, defaultGeometry(1920, 1080), size, undefined, (job) => `gl:${jobKey(job)}`)
  if (r.errors.length) throw new Error(`the scene failed to render: ${r.errors.join("; ")}`)
  // A styled scene's chain job (its stages, params, uniforms) joins the hash,
  // and its runner (inside the page bundle) is fingerprinted with `gl`; a
  // scene without a chain hashes as before.
  const chain = r.style ? `\n${JSON.stringify(r.style)}` : ""
  return { hash: sha256(`${r.grain}\n${r.svg}${chain}`).slice(0, 16), gl: r.gl.jobs.length > 0 || r.style != null }
}

/** A hash of the page code that turns the SVG into the WebP (rasterize and its grain loop, as code: codeHash) and the quality. */
function rasterHash(source = rasterize.toString()) {
  return codeHash(`${QUALITY};${source}`)
}

/**
 * The source fingerprint of a bake: what our code made of the scene. `gl`
 * and `three` are set only for a scene with a GL layer or a style chain (they
 * cannot change another scene's pixels).
 */
async function sourceOf(ctx, spec, palette, size) {
  const svg = svgHash(ctx, spec, palette, size)
  return { svg: svg.hash, raster: rasterHash(), gl: svg.gl ? await glSourceHash() : null, three: svg.gl ? threeVersion() : null }
}

function paletteOf(derivePalette, look) {
  return derivePalette({
    background: look.palette.background,
    foreground: look.palette.foreground,
    accent: look.palette.accent,
    polarity: look.polarity,
    terminal: look.terminal && look.terminal.colors,
  })
}

module.exports = {
  ARGS,
  BakeTimeout,
  MAX_MB,
  MAX_MS,
  MSAA_SAMPLES,
  QUALITY,
  SHIP,
  assertSwiftShader,
  bakeJob,
  bakeLimits,
  chainBuffers,
  closeBrowser,
  codeHash,
  cpuFlags,
  decodeRgba,
  drawHashed,
  estimateBytes,
  glBundle,
  glSourceHash,
  launch,
  open,
  paletteOf,
  playwright,
  probeGl,
  rasterHash,
  rasterize,
  renderWithGl,
  sha256,
  sourceOf,
  svgHash,
  threeVersion,
  toolchain,
  withDeadline,
}
