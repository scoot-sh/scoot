// The bake's direct GL compositing, as far as it needs no browser
// (scripts/bake.cjs): how a render is split into SVG segments and GL
// layers in z-order, when a scene falls back to the data-URL path, what
// the buffer estimate counts on each path, which source fingerprint a
// scene gets, and how the renderer's and GPU process's peak memory is read
// from /proc. The pixels themselves (that the composite matches the
// data-URL path, and repeats byte for byte) are checked in the browser by
// scripts/gl-determinism.cjs.
import { createRequire } from "node:module"
import { readFileSync } from "node:fs"
import { join, resolve } from "node:path"
import { parse } from "smol-toml"
import { describe, expect, it } from "vitest"
import { derivePalette } from "../src/wallpaper/palette"
import { defaultGeometry, renderSpec, type Rendered } from "../src/wallpaper/render"
import { LIMITS, validateSpec } from "../src/wallpaper/spec"
import type { GlJob, GlSource } from "../src/wallpaper/gl/jobs"

type Step = { svg: string } | { job: GlJob; blend: "normal" | "add" }
type Json = Record<string, unknown>
const require = createRequire(import.meta.url)
const bake = require("../scripts/bake.cjs") as {
  GL_HREF: string
  placeholders: (ids?: Map<string, string>, key?: (job: GlJob) => string) => GlSource
  compositePlan: (r: Rendered) => Step[] | null
  estimateBytes: (w: number, h: number, jobs: { w: number; h: number; W?: number; H?: number; id?: unknown; blend?: string }[], samples?: number, chain?: { targetPixels: number; gbuffer: boolean } | null, opts?: { direct?: boolean }) => number
  MSAA_SAMPLES: number
  MAX_MB: number
  SHIP: [number, number]
  rasterHash: (source?: string) => string
  sourceOf: (ctx: Json, spec: unknown, palette: unknown, size: { w: number; h: number }) => Promise<Json>
  glPlacement: (W: number, H: number, w: number, h: number) => { x: number; y: number; w: number; h: number }
  processTree: (procs: { pid: number; ppid: number; cmdline: string }[], root: number) => { pid: number; type: string }[]
  peakRssMb: (status: string) => number | null
  upscaled: (jobs: { W: number; H: number }[], size: { w: number; h: number }) => boolean
}
const jobsTs = (await import("../src/wallpaper/gl/jobs")) as { jobKey: (j: GlJob) => string }
const LOOKS = resolve(__dirname, "../../looks")
const SCENES = resolve(__dirname, "../src/scenes")
const palette = derivePalette({ background: "#101418", foreground: "#e8e4dc", accent: "#d08040", polarity: "dark" } as never)
const geo = defaultGeometry(1920, 1080)
const size = { w: 1920, h: 1080 }

const specOf = (raw: unknown) => {
  const v = validateSpec(typeof raw === "string" ? raw : JSON.stringify(raw))
  expect(v.errors).toEqual([])
  return v.spec!
}
const library = (name: string) => specOf(readFileSync(join(SCENES, `${name}.scene.json`), "utf8"))
/** A render as the bake makes it before anything draws: a placeholder for each GL color job. */
const placed = (spec: ReturnType<typeof specOf>, s = size) => renderSpec(spec, palette, geo, s, undefined, bake.placeholders())
const shader = (extra: Json = {}) => ({ type: "shader", program: "warp", colors: ["sky-top", "glow"], top: 0.1, bottom: 0.4, octaves: 1, ...extra })
const body = (steps: Step[], head: string) => steps.map((s) => ("svg" in s ? s.svg.slice(head.length, -"</svg>".length) : `[${s.job.kind}${s.blend === "add" ? "+add" : ""}]`)).join("")

describe("the bake's direct GL composite", () => {
  it("splits a scene into SVG segments and its GL layers, in z-order, with no layer lost", () => {
    const r = placed(library("night-desk"))
    expect(r.errors).toEqual([])
    const steps = bake.compositePlan(r)!
    expect(steps).not.toBeNull()
    // Night desk: sky, stars, glow and the city, the rain shader, then the scene3d room, then what paints over it.
    expect(steps.map((s) => ("svg" in s ? "svg" : s.job.kind))).toEqual(["svg", "shader", "scene3d", "svg"])
    const jobs = steps.filter((s): s is Extract<Step, { job: GlJob }> => "job" in s).map((s) => s.job)
    expect(jobs).toEqual(r.gl.jobs.filter((j) => !("id" in j && j.id)))
    // Every segment is a whole SVG with the scene's defs, less the GL images; between them, every layer once.
    const head = (steps[0] as { svg: string }).svg.slice(0, (steps[0] as { svg: string }).svg.indexOf("</defs>") + "</defs>".length)
    for (const s of steps) if ("svg" in s) expect(s.svg.startsWith(head) && s.svg.endsWith("</svg>")).toBe(true)
    expect(head).not.toContain(bake.GL_HREF)
    const glUse = /<use href="#gl\d+"(?: style="mix-blend-mode:plus-lighter")?\/>/g
    let k = 0
    const kinds = jobs.map((j) => j.kind)
    expect(body(steps, head)).toBe(r.parts.join("").replace(glUse, () => `[${kinds[k++]}]`))
  })

  it("composites an add-blend layer as add, and stretches a part-resolution one (its job keeps the bitmap size)", () => {
    const spec = specOf({ version: 1, seed: 3, layers: [{ type: "sky" }, shader({ blend: "add", resolution: 0.5 }), { type: "sun" }] })
    const steps = bake.compositePlan(placed(spec))!
    const gl = steps.filter((s): s is Extract<Step, { job: GlJob }> => "job" in s)
    expect(gl.map((s) => s.blend)).toEqual(["add"])
    expect([gl[0]!.job.w, gl[0]!.job.h]).toEqual([960, 540])
    expect(steps.map((s) => ("svg" in s ? "svg" : "gl"))).toEqual(["svg", "gl", "svg"])
  })

  it("leaves out an empty segment: a GL layer first, or two in a row", () => {
    const spec = specOf({ version: 1, seed: 3, layers: [shader(), shader({ program: "contours", top: 0.5, bottom: 0.8 }), { type: "sun" }] })
    expect(bake.compositePlan(placed(spec))!.map((s) => ("svg" in s ? "svg" : "gl"))).toEqual(["gl", "gl", "svg"])
  })

  it("falls back to the data-URL path when a GL layer's bitmap is drawn again inside other markup", () => {
    const after = (layer: Json) => specOf({ version: 1, seed: 3, layers: [{ type: "sky" }, shader(), layer] })
    // A water mirror reflects it, a filter layer wraps it, a shadow is cast from it.
    for (const layer of [{ type: "water", y: 0.7, mirror: 0.45 }, { type: "duotone", colors: ["ground", "glow"] }, { type: "shadowed", blur: 8 }]) {
      const r = placed(after(layer))
      expect(r.errors, layer.type).toEqual([])
      expect(r.gl.jobs.length, layer.type).toBe(1)
      expect(bake.compositePlan(r), layer.type).toBeNull()
    }
    // A water layer before the GL layer reflects only what was drawn before it: still direct.
    const before = specOf({ version: 1, seed: 3, layers: [{ type: "sky" }, { type: "water", y: 0.7, mirror: 0.45 }, shader()] })
    expect(bake.compositePlan(placed(before))).not.toBeNull()
  })

  it("has no plan for a scene without GL color layers (it bakes as one SVG, as before)", () => {
    expect(bake.compositePlan(placed(specOf({ version: 1, seed: 3, layers: [{ type: "sky" }, { type: "sun" }] })))).toBeNull()
    // afterglow and linen wear photos now; their old generated scenes stay as fixtures.
    const looks = [join(__dirname, "fixtures/scenes/afterglow-generated.scene.json"), join(__dirname, "fixtures/scenes/linen-generated.scene.json"), join(LOOKS, "nocturne", "wallpaper.scene.json")].map((f) => specOf(readFileSync(f, "utf8")))
    for (const s of looks) expect(bake.compositePlan(placed(s))).toBeNull()
  })

  it("keeps the G-buffer's ID bitmaps out of the composite: they stay lossless images in the ID map", () => {
    const spec = specOf({ version: 1, seed: 3, grain: 0, layers: [{ type: "sky" }, { type: "terrain3d", detail: 32 }], style: [{ type: "quantize", roles: ["ink", "paper"], dither: "none", layers: [0] }] })
    const ids = new Map<string, string>()
    // The first render asks for the ID job (pending); the bake draws it and renders again.
    const first = placed(spec)
    const idJobs = first.gl.jobs.filter((j) => "id" in j && j.id)
    expect(idJobs.length).toBe(1)
    for (const j of idJobs) ids.set(jobsTs.jobKey(j), "data:image/png;base64,AAAA")
    const r = renderSpec(spec, palette, geo, size, undefined, bake.placeholders(ids, jobsTs.jobKey))
    expect(r.gl.pending).toEqual([])
    const steps = bake.compositePlan(r)!
    expect(steps.filter((s) => "job" in s).map((s) => (s as { job: GlJob }).job.kind)).toEqual(["terrain3d"])
    expect(r.ids!.svg).toContain("data:image/png;base64,AAAA")
    expect(r.ids!.svg).not.toContain(bake.GL_HREF)
  })
})

describe("where the bake draws a GL layer", () => {
  it("covers the output at the design's aspect", () => {
    expect(bake.glPlacement(1920, 1080, 1920, 1080)).toEqual({ x: 0, y: 0, w: 1920, h: 1080 })
    expect(bake.glPlacement(1920, 1080, 2560, 1440)).toEqual({ x: 0, y: 0, w: 2560, h: 1440 })
    expect(bake.glPlacement(1920, 1080, 3840, 2160)).toEqual({ x: 0, y: 0, w: 3840, h: 2160 })
  })

  it("follows the SVG's xMidYMid slice at another aspect: scaled to cover, centred, cropped on one axis", () => {
    // 16:10: the height decides; the 16:9 image overflows left and right.
    const tall = bake.glPlacement(1920, 1080, 2560, 1600)
    expect(tall.h).toBe(1600)
    expect(tall.w).toBeCloseTo((1920 * 1600) / 1080, 9)
    expect(tall.x).toBeCloseTo((2560 - tall.w) / 2, 9)
    expect(tall.y).toBe(0)
    // 21:9: the width decides; it overflows top and bottom.
    const wide = bake.glPlacement(1920, 1080, 2560, 1080)
    expect(wide).toEqual({ x: 0, y: (1080 - 1440) / 2, w: 2560, h: 1440 })
    // 9:16: the height decides, a wide overflow.
    const portrait = bake.glPlacement(1920, 1080, 1440, 2560)
    expect(portrait.h).toBe(2560)
    expect(portrait.x).toBeCloseTo((1440 - (1920 * 2560) / 1080) / 2, 9)
  })

  it("composites directly only where the design scales up or not at all, else keeps the data-URL path", () => {
    const job = { W: 1920, H: 1080 }
    for (const [w, h] of ([[1920, 1080], [3840, 2160], [2560, 1600], [1080, 1920], [1920, 1200], [1440, 1080]] as [number, number][])) expect(bake.upscaled([job], { w, h })).toBe(true)
    for (const [w, h] of ([[1680, 1050], [1366, 768], [1280, 720], [800, 600]] as [number, number][])) expect(bake.upscaled([job], { w, h })).toBe(false)
    expect(bake.upscaled([], { w: 800, h: 600 })).toBe(true)
  })

  it("is where the render's own GL image lands (its viewBox and the job's design size agree)", () => {
    const r = placed(library("silk"), { w: 2560, h: 1600 })
    const vb = /viewBox="0 0 ([\d.]+) ([\d.]+)" preserveAspectRatio="xMidYMid slice"/.exec(r.svg)!
    const job = r.gl.jobs[0]!
    expect([job.W, job.H]).toEqual([Number(vb[1]), Number(vb[2])])
    expect(new RegExp(`<image id="gl\\d+" href="${bake.GL_HREF}0" x="0" y="0" width="${job.W}" height="${job.H}" preserveAspectRatio="none"/>`).test(r.svg)).toBe(true)
  })
})

describe("the bake's buffer estimate on the direct path", () => {
  const frame = (w: number, h: number) => w * h * 4
  const gl = (n: number, w: number, h: number) => Array.from({ length: n }, () => ({ w, h }))

  it("counts the renderer once, at its largest GL job, with its multisampled depth buffer, the readback and the bitmap it is drawn from", () => {
    const [w, h] = bake.SHIP
    const s = bake.MSAA_SAMPLES
    // Three output frames (the canvas, one segment's decoded image, the grain's copy) and, per pixel of the largest job,
    // the multisampled color and depth (4 B each a sample), the resolved buffer, the readback, its ImageData and its 2D canvas (4 B each).
    expect(bake.estimateBytes(w, h, gl(1, w, h), s, null, { direct: true })).toBe(3 * frame(w, h) + w * h * (8 * s + 16))
    expect(bake.estimateBytes(w, h, [{ w: w / 2, h: h / 2 }, { w, h }], s, null, { direct: true })).toBe(3 * frame(w, h) + w * h * (8 * s + 16))
    // More GL layers cost nothing more: one is on the canvas at a time.
    expect(bake.estimateBytes(w, h, gl(LIMITS.gl, w, h), s, null, { direct: true })).toBe(bake.estimateBytes(w, h, gl(1, w, h), s, null, { direct: true }))
    // An added layer drawn at part resolution is stretched on an output-size canvas of its own first.
    expect(bake.estimateBytes(w, h, [{ w: w / 2, h: h / 2, blend: "add" }], s, null, { direct: true })).toBe(3 * frame(w, h) + (w / 2) * (h / 2) * (8 * s + 16) + frame(w, h))
    expect(bake.estimateBytes(w, h, [{ w, h, blend: "add" }], s, null, { direct: true })).toBe(bake.estimateBytes(w, h, [{ w, h }], s, null, { direct: true }))
    // At another aspect than the design's, an added layer is scaled too (glPlacement): the same frame.
    expect(bake.estimateBytes(2560, 1600, [{ w: 2560, h: 1600, W: 1920, H: 1080, blend: "add" }], s, null, { direct: true }) - bake.estimateBytes(2560, 1600, [{ w: 2560, h: 1600, W: 1920, H: 1080 }], s, null, { direct: true })).toBe(frame(2560, 1600))
    // No GL layer: as before.
    expect(bake.estimateBytes(w, h, [], s, null, { direct: true })).toBe(bake.estimateBytes(w, h, []))
    // The data-URL path keeps its count, per job.
    expect(bake.estimateBytes(w, h, gl(2, w, h))).toBe(3 * frame(w, h) + 2 * (s + 3) * frame(w, h))
  })

  it("counts a G-buffer ID job as before, on top of the renderer", () => {
    const [w, h] = bake.SHIP
    const s = bake.MSAA_SAMPLES
    const id = { w, h, id: { r: 1, g0: 0, g1: 255 } }
    expect(bake.estimateBytes(w, h, [{ w, h }, id], s, null, { direct: true }) - bake.estimateBytes(w, h, [{ w, h }], s, null, { direct: true })).toBe((s + 3) * frame(w, h))
  })

  it("still passes the most GL layers up to 4K and refuses an 8K GL bake under the default budget", () => {
    expect(bake.estimateBytes(3840, 2160, gl(LIMITS.gl, 3840, 2160), bake.MSAA_SAMPLES, null, { direct: true }) / 1e6).toBeLessThan(bake.MAX_MB)
    expect(bake.estimateBytes(7680, 4320, gl(1, 7680, 4320), bake.MSAA_SAMPLES, null, { direct: true }) / 1e6).toBeGreaterThan(bake.MAX_MB)
  })
})

describe("the bake's source fingerprint", () => {
  const ctx = { renderSpec, defaultGeometry, jobKey: jobsTs.jobKey }
  const afterglow = () => {
    const look = parse(readFileSync(join(LOOKS, "afterglow", "look.toml"), "utf8"))
    return derivePalette({ background: (look as never as { palette: Json }).palette.background, foreground: (look as never as { palette: Json }).palette.foreground, accent: (look as never as { palette: Json }).palette.accent, polarity: (look as never as Json).polarity } as never)
  }

  it("keeps the raster hash of a scene without GL layers (every shipped look's), and moves it for a GL scene", async () => {
    const plain = await bake.sourceOf(ctx, specOf(readFileSync(join(LOOKS, "hearth", "wallpaper.scene.json"), "utf8")), afterglow(), { w: 2560, h: 1440 })
    expect(plain.raster).toBe(bake.rasterHash())
    const glScene = await bake.sourceOf(ctx, library("silk"), afterglow(), { w: 2560, h: 1440 })
    expect(glScene.raster).not.toBe(bake.rasterHash())
  }, 60_000)
})

describe("the bake's process memory reading", () => {
  it("finds the browser's renderer and GPU processes under the bake, by their --type", () => {
    const procs = [
      { pid: 10, ppid: 1, cmdline: "node\0bake.cjs" },
      { pid: 11, ppid: 10, cmdline: "/usr/bin/chrome\0--headless" },
      { pid: 12, ppid: 11, cmdline: "/usr/bin/chrome\0--type=gpu-process\0--use-angle=swiftshader" },
      { pid: 13, ppid: 11, cmdline: "/usr/bin/chrome\0--type=zygote" },
      { pid: 14, ppid: 13, cmdline: "/usr/bin/chrome\0--type=renderer\0--lang=en" },
      // Chromium rewrites a child's command line as one string, args separated by spaces.
      { pid: 16, ppid: 13, cmdline: "/usr/bin/chrome --type=renderer --enable-unsafe-swiftshader\0" },
      { pid: 15, ppid: 1, cmdline: "/usr/bin/chrome\0--type=renderer" },
    ]
    expect(bake.processTree(procs, 10)).toEqual([
      { pid: 11, type: "browser" },
      { pid: 12, type: "gpu-process" },
      { pid: 13, type: "zygote" },
      { pid: 14, type: "renderer" },
      { pid: 16, type: "renderer" },
    ])
    expect(bake.processTree(procs, 99)).toEqual([])
  })

  it("reads the peak resident set from /proc/<pid>/status, or null", () => {
    expect(bake.peakRssMb("Name:\tchrome\nVmPeak:\t 9000 kB\nVmHWM:\t  204800 kB\nVmRSS:\t 1000 kB\n")).toBe(209.7152)
    expect(bake.peakRssMb("Name:\tchrome\n")).toBeNull()
    expect(bake.peakRssMb("")).toBeNull()
  })
})
