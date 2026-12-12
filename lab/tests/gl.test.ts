// The WebGL layers (shader, terrain3d): their params, validation and cost,
// the jobs the renderer hands the GL drawer, how a bitmap is embedded among
// the SVG layers, the deterministic terrain mesh, the shader programs'
// determinism rules, and the page's bitmap cache. Drawing itself needs a
// browser: scripts/gl-determinism.cjs and scripts/raster-fuzz.cjs cover it.
import { afterEach, describe, expect, it } from "vitest"
import { CATALOG, PRIMITIVE_BY_TYPE } from "../src/wallpaper/catalog"
import { COST } from "../src/wallpaper/cost"
import { derivePalette } from "../src/wallpaper/palette"
import { defaultGeometry, RENDER_LIMITS, renderSpec } from "../src/wallpaper/render"
import { describeCatalog, LIMITS, rasterCost, usesGl, validateSpec } from "../src/wallpaper/spec"
import { jobKey, type GlJob, type ShaderJob, type TerrainJob } from "../src/wallpaper/gl/jobs"
import { fragmentSource, PRELUDE, PROGRAM_EVALS, PROGRAMS } from "../src/wallpaper/gl/programs"
import { gradientNoise, pitchFor, terrainMesh } from "../src/wallpaper/gl/terrain"
import { bitmapError, bitmapFor, ensureBitmaps, glSupport, NO_WEBGL, onBitmaps, setGlDrawer } from "../src/wallpaper/gl/bitmaps"
import { SCENES } from "../src/wallpaper/library"

const dark = derivePalette({ background: "#141615", foreground: "#f1efea", accent: "#fd8c60", polarity: "dark" })
const minimal = (layers: unknown[]) => ({ version: 1, seed: 1, layers })
const spec = (layers: unknown[]) => validateSpec(minimal(layers)).spec!
const fakeUrl = (job: GlJob) => `data:image/webp;base64,${jobKey(job)}`

afterEach(() => setGlDrawer(null))

describe("GL layer params", () => {
  it("are catalog primitives marked gl, with examples that validate", () => {
    const gl = CATALOG.filter((p) => p.gl).map((p) => p.type)
    expect(gl).toEqual(["shader", "terrain3d", "scene3d"])
    for (const t of gl) expect(validateSpec(minimal([PRIMITIVE_BY_TYPE.get(t)!.example])).errors, t).toEqual([])
    expect(describeCatalog().primitives.filter((p) => p.gl).map((p) => p.type)).toEqual(gl)
  })
  it("refuse raw GLSL, unknown programs and hex colors with the reason", () => {
    const bad: [unknown, string][] = [
      [{ type: "shader", glsl: "void main(){}" }, "layers[0].glsl: unknown param for shader"],
      [{ type: "shader", program: "plasma" }, "layers[0].program: must be one of warp, contours, mesh"],
      [{ type: "shader", colors: ["#ff0000", "accent"] }, "layers[0].colors: must be a role"],
      [{ type: "shader", colors: ["accent"] }, "layers[0].colors: must be 2 to 5 colors"],
      [{ type: "shader", octaves: 7 }, "layers[0].octaves: must be 1 to 6"],
      [{ type: "terrain3d", detail: 401 }, "layers[0].detail: must be 32 to 400"],
      [{ type: "terrain3d", style: "voxels" }, "layers[0].style: must be one of solid, wireframe, contour"],
      [{ type: "terrain3d", snow: "#ffffff" }, "layers[0].snow: must be a role"],
    ]
    for (const [layer, msg] of bad) {
      const r = validateSpec(minimal([layer]))
      expect(r.spec, msg).toBeNull()
      expect(r.errors.join("\n"), msg).toContain(msg)
    }
  })
  it("cap a scene at LIMITS.gl GL layers", () => {
    const s = { type: "shader", program: "mesh", octaves: 1, resolution: 0.25 }
    expect(LIMITS.gl).toBe(3)
    expect(validateSpec(minimal(Array(LIMITS.gl).fill(s))).spec).not.toBeNull()
    const r = validateSpec(minimal(Array(LIMITS.gl + 1).fill(s)))
    expect(r.spec).toBeNull()
    expect(r.errors.join()).toContain(`at most ${LIMITS.gl} shader, terrain3d or scene3d layers`)
  })
  it("usesGl tells a GL scene from an SVG one", () => {
    expect(usesGl(spec([{ type: "sky" }]))).toBe(false)
    expect(usesGl(spec([{ type: "sky" }, { type: "terrain3d" }]))).toBe(true)
  })
})

const NEBULA5 = ["black", "ground", "magenta", "blue", "white"]

describe("GL layer cost", () => {
  const cost = (l: object) => rasterCost(spec([l]).layers) - COST.base
  it("grows with octaves and shrinks with the band, never below the fixed part", () => {
    expect(cost({ type: "shader", octaves: 6 })).toBeGreaterThan(cost({ type: "shader", octaves: 1 }))
    expect(cost({ type: "shader", octaves: 6, top: 0.5, bottom: 1 })).toBeLessThan(cost({ type: "shader", octaves: 6 }))
    const fixed = COST.gl + COST.shaderEval * PROGRAM_EVALS.warp.fixed
    // Its two elements are costed on top, like every layer's.
    expect(cost({ type: "shader", octaves: 6, top: 0.5, bottom: 0.5 })).toBeCloseTo(fixed + 2 * COST.element, 9)
  })
  it("grows a terrain with its vertices and octaves, twice for ridged noise", () => {
    expect(cost({ type: "terrain3d", detail: 300 })).toBeGreaterThan(cost({ type: "terrain3d", detail: 32 }))
    expect(cost({ type: "terrain3d", octaves: 8, ridged: 1 })).toBeGreaterThan(cost({ type: "terrain3d", octaves: 8, ridged: 0 }))
  })
  it("charges steep land for its overdraw: amp 40 over scale 2 is refused at full detail", () => {
    expect(cost({ type: "terrain3d", detail: 100, amp: 20, scale: 6 })).toBeGreaterThan(cost({ type: "terrain3d", detail: 100, amp: 9, scale: 14 }))
    expect(cost({ type: "terrain3d", amp: 9, scale: 14 })).toBeCloseTo(cost({ type: "terrain3d", amp: 0, scale: 14 }), 9)
    const r = validateSpec(minimal([{ type: "terrain3d", amp: 40, scale: 2, detail: 400 }]))
    expect(r.spec).toBeNull()
    expect(r.errors.join()).toContain("too slow to rasterize")
  })
  it("prices every framing at the costliest: no discount for the camera, horizon, depth, fov or plains", () => {
    const far = { type: "terrain3d", detail: 300, octaves: 8, ridged: 1, height: 2, fov: 20, horizon: 0.3, depth: 200, plains: 0 }
    for (const other of [{ plains: 1 }, { fov: 100 }, { height: 20 }, { height: 0.1 }, { horizon: 1.5 }, { horizon: "horizon" }, { depth: 10 }]) expect(cost({ ...far, ...other }), JSON.stringify(other)).toBeCloseTo(cost(far), 9)
    expect(cost({ ...far, style: "wireframe" })).toBeGreaterThan(cost(far))
    // The reviews' measured cases are over the budget.
    expect(validateSpec(minimal([{ ...far, detail: 400, amp: 9.8, scale: 14, valley: 0 }])).spec).toBeNull()
    expect(validateSpec(minimal([{ type: "terrain3d", detail: 400, octaves: 8, ridged: 1, valley: 0, height: 0.1, depth: 25, fov: 20, horizon: 1.5, plains: 1, scale: 2, amp: 7.3 }])).spec).toBeNull()
  })
  it("lets each GL layer at its most expensive stand alone (a nebula part by part: its glow and moon, then its stars; caustics its two nets at half resolution, then one net under a 4-octave swell at full resolution), refuses two of them, and refuses a nebula with every part at its worst or two caustics nets at full resolution", () => {
    const worst = [
      // Clouds, mist, aurora, nebula and caustics must leave the bar band clear (aurora adds light), as must a nebula's moon and its halo; an anchored top is still priced as the whole axis.
      ...PROGRAMS.map((program) => ({ type: "shader", program, octaves: 6, ...(program === "clouds" ? { top: "bar", feather: 120 } : {}), ...(program === "mist" ? { top: "bar", feather: 120, colors: ["far", "haze", "glow"] } : {}), ...(program === "aurora" ? { top: "bar", feather: 120, colors: ["green", "cyan", "magenta"], blend: "add", curtains: 3 } : {}) })).filter((l) => l.program !== "nebula" && l.program !== "caustics"),
      // A nebula is three things at once, and no single layer can hold all three at their worst: the glow over the whole canvas with the moon stands alone, and so do the stars at their largest with the moon.
      { type: "shader", program: "nebula", top: "bar", feather: 120, octaves: 6, colors: NEBULA5, reach: 900, warp: 2, stars: 0, moon: 160, moonY: 0.6 },
      { type: "shader", program: "nebula", top: "bar", feather: 120, colors: NEBULA5, reach: 0, stars: 1, starSize: 1.5, bright: 0.5, moon: 160, moonY: 0.6 },
      // Caustics too: two nets under the swell at 6 octaves stand alone at half resolution (their glow is soft), and at full resolution so does one net under a 4-octave swell.
      { type: "shader", program: "caustics", top: "bar", feather: 120, nets: 2, warp: 2, octaves: 6, dispersion: 1, cells: 40, resolution: 0.5 },
      { type: "shader", program: "caustics", top: "bar", feather: 120, nets: 1, warp: 2, octaves: 4, dispersion: 1 },
      { type: "terrain3d", detail: 330, octaves: 8, ridged: 1 },
    ]
    for (const l of worst) expect(validateSpec(minimal([{ type: "sky" }, l])).errors, JSON.stringify(l)).toEqual([])
    const r = validateSpec(minimal([worst[0], worst[worst.length - 1]]))
    expect(r.spec).toBeNull()
    expect(r.errors.join()).toContain("too slow to rasterize")
    // All three at their worst together are refused by the budget, with its own message.
    const all = validateSpec(minimal([{ type: "sky" }, { type: "shader", program: "nebula", top: "bar", feather: 120, octaves: 6, colors: NEBULA5, reach: 900, warp: 2, stars: 1, starSize: 1.5, moon: 160, moonY: 0.6 }]))
    expect(all.spec).toBeNull()
    expect(all.errors.join()).toContain("too slow to rasterize")
    const pool = validateSpec(minimal([{ type: "sky" }, { type: "shader", program: "caustics", top: "bar", feather: 120, nets: 2, warp: 0, dispersion: 1 }]))
    expect(pool.spec).toBeNull()
    expect(pool.errors.join()).toContain("too slow to rasterize")
  })
  it("lets every program's catalog example sit under a subject: example plus a peak validates", () => {
    const peak = { type: "peak", x: "focus", top: 0.56, base: "horizon", width: 620 }
    for (const program of PROGRAMS) {
      const r = validateSpec(minimal([{ type: "sky" }, describeCatalog().programs[program]!.example, peak]))
      expect(r.errors, program).toEqual([])
      expect(r.raster, program).toBeLessThanOrEqual(LIMITS.raster)
    }
  })
  it("doubles under a mirror like any layer", () => {
    const one = validateSpec(minimal([{ type: "shader", program: "mesh", octaves: 1 }])).raster
    const mirrored = validateSpec(minimal([{ type: "shader", program: "mesh", octaves: 1 }, { type: "water", mirror: 0.5 }])).raster
    expect(mirrored).toBeGreaterThan(2 * (one - COST.base))
  })
})

describe("rendering a GL layer", () => {
  const geo = defaultGeometry()
  const scene = () => spec([{ type: "sky" }, { type: "terrain3d", snow: "paper" }, { type: "sun" }])
  it("lists its job, and without a bitmap draws nothing and reports it pending, never an error", () => {
    const r = renderSpec(scene(), dark, geo)
    expect(r.errors).toEqual([])
    expect(r.gl.pending).toEqual([1])
    expect(r.gl.jobs).toHaveLength(1)
    expect(r.svg).not.toContain("<image")
    const job = r.gl.jobs[0] as TerrainJob
    expect(job).toMatchObject({ kind: "terrain3d", w: 1920, h: 1080, W: 1920, seed: 1 + 7919 })
    // Every color resolved to hex, every anchor to design px.
    for (const k of ["low", "high", "snow", "line", "lit", "fogColor"] as const) expect(job[k]).toMatch(/^#[0-9a-f]{6}$/)
    expect(job.horizon).toBeCloseTo(r.comp.horizon, 6)
    expect(job.valleyAt).toBeCloseTo(r.comp.focus.x, 6)
  })
  it("draws its job at the output size, the same job for the same scene", () => {
    const a = renderSpec(scene(), dark, geo, { w: 2560, h: 1440 }).gl.jobs[0]!
    const b = renderSpec(scene(), dark, geo, { w: 2560, h: 1440 }).gl.jobs[0]!
    expect(a).toMatchObject({ w: 2560, h: 1440 })
    expect(jobKey(a)).toBe(jobKey(b))
    expect(jobKey(renderSpec({ ...scene(), seed: 2 }, dark, geo).gl.jobs[0]!)).not.toBe(jobKey(a))
    expect(jobKey(renderSpec(scene(), derivePalette({ background: "#f7f2ea", foreground: "#1d2433", accent: "#2f5596", polarity: "light" }), geo).gl.jobs[0]!)).not.toBe(jobKey(a))
  })
  it("embeds the bitmap once in the defs and uses it in the layer's place, between the layers around it", () => {
    const r = renderSpec(scene(), dark, geo, undefined, undefined, fakeUrl)
    expect(r.gl.pending).toEqual([])
    expect(r.svg.match(/<image /g)).toHaveLength(1)
    const defs = r.svg.slice(0, r.svg.indexOf("</defs>"))
    expect(defs).toContain(`href="${fakeUrl(r.gl.jobs[0]!)}"`)
    const body = r.svg.slice(r.svg.indexOf("</defs>"))
    const use = body.indexOf('<use href="#gl')
    expect(use).toBeGreaterThan(0)
    // The sky's gradient fill before it, the sun's disc after it.
    expect(body.indexOf("<rect")).toBeLessThan(use)
    expect(body.lastIndexOf("<circle")).toBeGreaterThan(use)
  })
  it("is mirrored by water as a second <use>, never a second copy of the pixels", () => {
    const s = spec([{ type: "sky" }, { type: "shader", program: "mesh", octaves: 1, bottom: "horizon" }, { type: "water", mirror: 0.5 }])
    const r = renderSpec(s, dark, geo, undefined, undefined, fakeUrl)
    expect(r.errors).toEqual([])
    expect(r.svg.match(/data:image\/webp/g)).toHaveLength(1)
    expect(r.svg.match(/<use href="#gl/g)!.length).toBeGreaterThanOrEqual(2)
  })
  it("keeps a bitmap's bytes out of the markup limit", () => {
    const huge = "data:image/webp;base64," + "A".repeat(RENDER_LIMITS.chars + 10)
    const r = renderSpec(scene(), dark, geo, undefined, undefined, () => huge)
    expect(r.errors).toEqual([])
    expect(r.gl.pending).toEqual([])
  })
  it("treats a source that throws as a missing bitmap", () => {
    const r = renderSpec(scene(), dark, geo, undefined, undefined, () => {
      throw new Error("no")
    })
    expect(r.errors).toEqual([])
    expect(r.gl.pending).toEqual([1])
  })
  it("scales line widths with the output: px at 1080p", () => {
    const s = spec([{ type: "shader", program: "contours", lineWidth: 2 }])
    expect((renderSpec(s, dark, geo, { w: 3840, h: 2160 }).gl.jobs[0] as ShaderJob).lineWidth).toBeCloseTo(4, 6)
    expect((renderSpec(s, dark, geo).gl.jobs[0] as ShaderJob).lineWidth).toBeCloseTo(2, 6)
  })
})

describe("the terrain mesh", () => {
  const job = (o: Partial<TerrainJob> = {}): TerrainJob => ({
    ...(renderSpec(spec([{ type: "terrain3d" }]), dark, defaultGeometry()).gl.jobs[0] as TerrainJob),
    ...o,
  })
  it("is deterministic: the same job gives the same bytes", () => {
    const a = terrainMesh(job())
    const b = terrainMesh(job())
    expect(Buffer.from(a.positions.buffer).equals(Buffer.from(b.positions.buffer))).toBe(true)
    expect(Buffer.from(terrainMesh(job({ seed: 99 })).positions.buffer).equals(Buffer.from(a.positions.buffer))).toBe(false)
  })
  it("has (detail + 1)^2 vertices, 2 detail^2 triangles in range, no height below the ground", () => {
    for (const detail of [32, 57, 400]) {
      const m = terrainMesh(job({ detail }))
      expect(m.positions.length).toBe((detail + 1) ** 2 * 3)
      expect(m.indices.length).toBe(detail * detail * 6)
      expect(m.indices.reduce((a, b) => Math.max(a, b), 0)).toBe((detail + 1) ** 2 - 1)
      let lowest = Infinity
      for (let i = 1; i < m.positions.length; i += 3) lowest = Math.min(lowest, m.positions[i]!)
      expect(lowest).toBeGreaterThanOrEqual(0)
      expect(m.positions.every(Number.isFinite)).toBe(true)
    }
  })
  it("is flat with no amplitude, and flatter near the camera with plains", () => {
    expect(terrainMesh(job({ amp: 0 })).top).toBe(0)
    const near = (plains: number) => {
      const m = terrainMesh(job({ plains, detail: 64 }))
      let s = 0
      for (let i = 0; i < 65 * 8; i++) s += m.positions[i * 3 + 1]!
      return s
    }
    expect(near(1)).toBeLessThan(near(0))
  })
  it("winds its triangles counter-clockwise seen from above (front faces, normals up)", () => {
    const m = terrainMesh(job({ amp: 0, detail: 4 }))
    const p = (i: number) => [m.positions[i * 3]!, m.positions[i * 3 + 2]!] as const
    const [a, b, c] = [p(m.indices[0]!), p(m.indices[1]!), p(m.indices[2]!)]
    // Cross product's y of (b - a) x (c - a) in x/z: positive is up.
    expect((b[1] - a[1]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[1] - a[1])).toBeGreaterThan(0)
  })
  it("puts the horizon where asked: level at the middle, up when it is lower on the screen", () => {
    expect(pitchFor(0.5, 55)).toBeCloseTo(0, 9)
    expect(pitchFor(0.72, 55)).toBeGreaterThan(0)
    expect(pitchFor(0.2, 55)).toBeLessThan(0)
    expect(pitchFor(5, 55)).toBe(pitchFor(0.98, 55))
  })
  it("noise stays bounded", () => {
    const n = gradientNoise(3)
    for (let i = 0; i < 5000; i++) expect(Math.abs(n(i * 0.173, i * -0.091))).toBeLessThanOrEqual(1.5)
  })
})

describe("the shader programs", () => {
  it("take nothing but the job: no time, no random uniforms, constant loop bounds, highp", () => {
    for (const program of PROGRAMS) {
      const src = fragmentSource(program)
      expect(src, program).toContain(PRELUDE)
      expect(src, program).toMatch(/precision highp float;/)
      expect(src, program).not.toMatch(/uTime|iTime|random\(/)
      for (const loop of src.match(/for \(int [a-z] = 0; [a-z] < [^;]+;/g) ?? []) expect(loop, program).toMatch(/< \d+;$/)
      // Every program costs something per pixel inside what it covers: per octave, per curtain (aurora), or a fixed area (rain's drop cells).
      // grooves draws no noise and is priced by its disc's box (fixed), so its octaves cost nothing.
      const e = PROGRAM_EVALS[program]
      if (program === "grooves") expect(e.perOctave).toBe(0)
      else expect(e.perOctave + (e.area ?? 0) + (e.perCurtain ?? 0), program).toBeGreaterThan(0)
    }
  })
})

describe("the page's bitmaps", () => {
  const job = renderSpec(spec([{ type: "shader", program: "mesh" }]), dark, defaultGeometry()).gl.jobs[0]!
  it("draw each job once, then serve it from memory", async () => {
    let draws = 0
    setGlDrawer(async (j) => (draws++, { url: fakeUrl(j), ms: 5 }))
    let landed = 0
    const off = onBitmaps(() => landed++)
    expect(bitmapFor(job)).toBeNull()
    expect(await ensureBitmaps([job, job])).toEqual({ ok: true, ms: 5 })
    expect(await ensureBitmaps([job])).toEqual({ ok: true, ms: 0 })
    expect(draws).toBe(1)
    expect(landed).toBe(1)
    expect(bitmapFor(job)).toBe(fakeUrl(job))
    off()
  })
  it("answer a browser without WebGL2 with one sentence, drawing nothing", async () => {
    let draws = 0
    setGlDrawer(async (j) => (draws++, { url: fakeUrl(j), ms: 0 }), false)
    expect(glSupport()).toBe(false)
    expect(await ensureBitmaps([job])).toEqual({ ok: false, ms: 0, error: NO_WEBGL })
    expect(draws).toBe(0)
  })
  it("remember a failed draw for the session, and keep drawing others after it", async () => {
    const other = { ...job, seed: job.seed + 1 }
    setGlDrawer(async (j) => {
      if (j.seed === job.seed) throw new Error("context lost")
      return { url: fakeUrl(j), ms: 1 }
    })
    let told = 0
    const off = onBitmaps(() => told++)
    const r = await ensureBitmaps([job])
    off()
    expect(told).toBe(1)
    expect(r.ok).toBe(false)
    expect(r.error).toContain("context lost")
    expect(bitmapError(job)).toContain("context lost")
    expect((await ensureBitmaps([other])).ok).toBe(true)
    expect((await ensureBitmaps([job])).error).toContain("context lost")
  })
  it("fail a draw that never settles after the timeout, and draw the next one", async () => {
    const other = { ...job, seed: job.seed + 1 }
    const drawn: number[] = []
    setGlDrawer(
      (j) => (drawn.push(j.seed), j.seed === job.seed ? new Promise(() => {}) : Promise.resolve({ url: fakeUrl(j), ms: 1 })),
      true,
      20,
    )
    const stuck = ensureBitmaps([job])
    // Queued behind the stuck draw: before the fix this never resolved.
    const next = ensureBitmaps([other])
    const r = await stuck
    expect(r.ok).toBe(false)
    expect(r.error).toContain("did not finish")
    expect(await next).toEqual({ ok: true, ms: 1 })
    expect(drawn).toEqual([job.seed, other.seed])
    expect(bitmapFor(other)).toBe(fakeUrl(other))
  })
  it("start a fresh chain on setGlDrawer, dropping what the old one finishes with", async () => {
    let release: (v: { url: string; ms: number }) => void = () => {}
    setGlDrawer(() => new Promise((res) => (release = res)))
    const old = ensureBitmaps([job])
    // A new drawer does not wait behind the old one's pending draw.
    setGlDrawer(async (j) => ({ url: `new:${j.seed}`, ms: 2 }))
    expect(await ensureBitmaps([job])).toEqual({ ok: true, ms: 2 })
    expect(bitmapFor(job)).toBe(`new:${job.seed}`)
    // The old draw lands late: it changes nothing.
    release({ url: "stale", ms: 9 })
    await old
    expect(bitmapFor(job)).toBe(`new:${job.seed}`)
  })
  it("keep a failure from a replaced drawer out of the new one's memory", async () => {
    let reject: (e: Error) => void = () => {}
    setGlDrawer(() => new Promise((_, rej) => (reject = rej)))
    const old = ensureBitmaps([job])
    setGlDrawer(async (j) => ({ url: `new:${j.seed}`, ms: 3 }))
    // The old draw fails after the swap: nothing is remembered against the new drawer.
    reject(new Error("context lost"))
    expect((await old).ok).toBe(false)
    expect(bitmapError(job)).toBeUndefined()
    expect(await ensureBitmaps([job])).toEqual({ ok: true, ms: 3 })
    expect(bitmapFor(job)).toBe(`new:${job.seed}`)
  })
  it("say so without a browser at all", async () => {
    expect(glSupport()).toBeUndefined()
    expect(await ensureBitmaps([job])).toEqual({ ok: false, ms: 0, error: "needs a browser" })
    expect(await ensureBitmaps([])).toEqual({ ok: true, ms: 0 })
  })
})

describe("the scene library", () => {
  it("holds GL scenes that validate, fit the budget and render with a subject in the right third (their default composition)", () => {
    expect(SCENES.length).toBeGreaterThanOrEqual(2)
    for (const s of SCENES) {
      const v = validateSpec(s.scene)
      expect(v.errors, s.name).toEqual([])
      expect(v.raster, s.name).toBeLessThanOrEqual(LIMITS.raster)
      const r = renderSpec(v.spec!, dark, defaultGeometry(), undefined, undefined, fakeUrl)
      expect(r.errors, s.name).toEqual([])
      expect(r.gl.pending, s.name).toEqual([])
      expect(r.subjects.some((x) => x.x > r.comp.open.x0), s.name).toBe(true)
      expect(s.title.length, s.name).toBeGreaterThan(3)
    }
    expect(SCENES.some((s) => s.gl)).toBe(true)
  })
})
