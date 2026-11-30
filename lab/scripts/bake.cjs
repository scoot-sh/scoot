// Shared by the scripts that bake scenes in headless Chromium
// (wallpapers.cjs and gl-determinism.cjs): launching the browser
// the way every baked WebP is made, drawing a scene's WebGL layers in the
// page, and rasterizing the SVG with its grain.

const path = require("node:path")

const QUALITY = 0.9

// WebGL on SwiftShader whatever the machine has, and the 2D canvas kept on
// the CPU rasterizer (the SwiftShader switch alone moves it to the GPU path,
// which changed every shipped WebP's bytes): the same bytes on every run in
// one Chromium build on one machine (SwiftShader's JIT may pick different
// instructions on a CPU with other features, so another machine can differ).
const ARGS = ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--disable-accelerated-2d-canvas"]

function playwright() {
  try {
    return require("playwright")
  } catch {
    return require("playwright-core")
  }
}

/** The GL renderer as one script for the page (window.scootGl), built by vite in memory. */
async function glBundle() {
  const { build } = await import("vite")
  const out = await build({
    configFile: false,
    logLevel: "silent",
    build: { write: false, minify: false, lib: { entry: path.join(__dirname, "..", "src", "wallpaper", "gl", "draw.ts"), formats: ["iife"], name: "scootGl", fileName: () => "gl.js" } },
  })
  const chunks = (Array.isArray(out) ? out : [out]).flatMap((o) => o.output)
  const code = chunks.find((c) => c.type === "chunk")?.code
  if (!code) throw new Error("vite produced no GL bundle")
  return code
}

/**
 * Render a validated spec with its GL layers drawn in `page`: every job's
 * bitmap first, then the SVG with them embedded. Throws on any render error
 * or a layer still pending.
 */
async function renderWithGl(ctx, spec, palette, size) {
  const { renderSpec, defaultGeometry, jobKey } = ctx
  const geo = defaultGeometry(1920, 1080)
  let r = renderSpec(spec, palette, geo, size)
  if (r.gl.jobs.length) {
    if (!ctx.glLoaded) {
      await ctx.page.addScriptTag({ content: await glBundle() })
      ctx.glLoaded = true
    }
    const bitmaps = new Map()
    for (const job of r.gl.jobs) bitmaps.set(jobKey(job), await ctx.page.evaluate(async (j) => (await window.scootGl.drawJob(j)).url, job))
    r = renderSpec(spec, palette, geo, size, undefined, (job) => bitmaps.get(jobKey(job)) ?? null)
    if (r.gl.pending.length) throw new Error(`GL layers ${r.gl.pending.join(", ")} still pending`)
  }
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

function paletteOf(derivePalette, look) {
  return derivePalette({
    background: look.palette.background,
    foreground: look.palette.foreground,
    accent: look.palette.accent,
    polarity: look.polarity,
    terminal: look.terminal && look.terminal.colors,
  })
}


/** The browser every bake uses. */
function launch() {
  return playwright().chromium.launch({ executablePath: process.env.CHROME || undefined, args: ARGS })
}

module.exports = { ARGS, QUALITY, glBundle, launch, paletteOf, playwright, rasterize, renderWithGl }
