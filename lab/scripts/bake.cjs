// Shared by the scripts that bake scenes in headless Chromium
// (wallpapers.cjs, gl-determinism.cjs and verify-bakes.cjs): launching the
// browser the way every baked WebP is made and fingerprinting it, drawing a
// scene's WebGL layers in the page (hashing each layer's raw RGBA), and
// rasterizing the SVG with its grain.

const crypto = require("node:crypto")
const fs = require("node:fs")
const path = require("node:path")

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

let bundled = null

/** The GL renderer as one script for the page (window.scootGl), built by vite in memory once per run. */
function glBundle() {
  bundled ??= buildGlBundle()
  return bundled
}

async function buildGlBundle() {
  const { build } = await import("vite")
  const out = await build({
    configFile: false,
    logLevel: "silent",
    build: { write: false, minify: false, lib: { entry: path.join(LAB, "src", "wallpaper", "gl", "draw.ts"), formats: ["iife"], name: "scootGl", fileName: () => "gl.js" } },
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
 * A hash of the GL renderer as the page runs it: the vite bundle of
 * src/wallpaper/gl/draw.ts with everything it imports (inside gl/ or not)
 * and three.js inlined, as code (codeHash: comments, the bundler's path
 * annotations and whitespace left out). A GL layer's pixels can change only
 * if this does (or the environment does).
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

// --- drawing ---------------------------------------------------------------------

/**
 * Draw one GL job in the page: its bitmap's data URL, and a 64-bit hash of
 * its raw RGBA (two 32-bit FNV-1a passes over the pixel words from different
 * seeds; crypto.subtle needs a secure context, which about:blank is not).
 * One draw serves both: the pixels are read back from the canvas the bitmap
 * is encoded from (its drawing buffer is preserved).
 */
function drawHashed(page, job) {
  return page.evaluate(async (j) => {
    const { canvas } = window.scootGl.drawJobSync(j)
    const gl = canvas.getContext("webgl2")
    const bytes = new Uint8Array(canvas.width * canvas.height * 4)
    gl.readPixels(0, 0, canvas.width, canvas.height, gl.RGBA, gl.UNSIGNED_BYTE, bytes)
    const px = new Uint32Array(bytes.buffer)
    let a = 0x811c9dc5
    let b = 0x01000193
    for (let i = 0; i < px.length; i++) {
      a = Math.imul(a ^ px[i], 0x01000193) >>> 0
      b = Math.imul(b ^ px[i] ^ i, 0x5bd1e995) >>> 0
    }
    const url = await window.scootGl.encodeCanvas(canvas)
    return { rgba: a.toString(16).padStart(8, "0") + b.toString(16).padStart(8, "0"), url }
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
  const glLayers = []
  if (r.gl.jobs.length) {
    if (!ctx.glLoaded) {
      await ctx.page.addScriptTag({ content: await glBundle() })
      ctx.glLoaded = true
    }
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
  return r
}

/** Rasterize an SVG in the page at w x h with the grain baked in: the WebP bytes. */
async function rasterize(page, svg, w, h, grain, quality = QUALITY) {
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
    { text: svg, w, h, q: quality, amp: grain * 100 },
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
  return { hash: sha256(`${r.grain}\n${r.svg}`).slice(0, 16), gl: r.gl.jobs.length > 0 }
}

/** A hash of the page code that turns the SVG into the WebP (rasterize and its grain loop, as code: codeHash) and the quality. */
function rasterHash(source = rasterize.toString()) {
  return codeHash(`${QUALITY};${source}`)
}

/**
 * The source fingerprint of a bake: what our code made of the scene. `gl`
 * and `three` are set only for a scene with a GL layer (they cannot change
 * another scene's pixels).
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

module.exports = { ARGS, QUALITY, SHIP, assertSwiftShader, codeHash, cpuFlags, decodeRgba, drawHashed, glBundle, glSourceHash, launch, open, paletteOf, playwright, probeGl, rasterHash, rasterize, renderWithGl, sha256, sourceOf, svgHash, threeVersion, toolchain }
