// The caustics program: what the validator (its params, the bar band it
// must leave clear), the cost model and the job carry for it, and the
// geometry its shader leans on (that its two windows of troughs never miss
// a nearer border). Its pixels (every pixel of a plain net against a search
// of every trough, smooth cells, its light at every size, dispersion, the
// same bytes on every bake) need a browser: scripts/gl-determinism.cjs draws
// them, and scripts/raster-fuzz.cjs times it (the caustics cases).
import { describe, expect, it } from "vitest"
import { derivePalette } from "../src/wallpaper/palette"
import { composition, defaultGeometry, renderSpec } from "../src/wallpaper/render"
import { describeCatalog, LIMITS, sceneJsonSchema, specHash, validateSpec } from "../src/wallpaper/spec"
import { jobKey, type ShaderJob } from "../src/wallpaper/gl/jobs"
import { shaderEvals, shaderRaster } from "../src/wallpaper/gl/prims"
import { COST } from "../src/wallpaper/cost"
import { CAUSTICS, fragmentSource, PROGRAM_DEFS, PROGRAM_EVALS, PROGRAM_HELP, PROGRAM_PARAMS, PROGRAMS } from "../src/wallpaper/gl/programs"
import { SOFT_PROGRAMS } from "../src/wallpaper/keepclear"
import { sceneByName } from "../src/wallpaper/library"

const dark = derivePalette({ background: "#141615", foreground: "#f1efea", accent: "#fd8c60", polarity: "dark" })
const OWN = ["cells", "nets", "dispersion"] as const
// Caustics are held to the soft layers' cover rule: below the bar, faded in by the band's bottom.
const caustics = (extra: object = {}) => ({ type: "shader", program: "caustics", colors: ["black", "cyan", "white"], top: "bar", feather: 120, ...extra })
const minimal = (layers: unknown[], extra: object = {}) => ({ version: 1, seed: 1, layers, ...extra })
const spec = (layers: unknown[], extra: object = {}) => {
  const v = validateSpec(minimal(layers, extra))
  if (!v.spec) throw new Error(v.errors.join("; "))
  return v.spec
}
const geo = defaultGeometry()
const job = (layers: unknown[]) => renderSpec(spec(layers), dark, geo).gl.jobs.find((j) => j.kind === "shader") as ShaderJob
const errorsOf = (layer: object, extra: object = {}) => validateSpec(minimal([layer], extra)).errors

// The shader's construction, in doubles: one trough a grid cell, jittered by
// J of the cell; a point's cell border is the nearest bisector between its
// nearest trough a and another trough b.
function seeded(seed: number) {
  let s = seed >>> 0
  return () => {
    s = (Math.imul(s, 1664525) + 1013904223) >>> 0
    return s / 4294967296
  }
}
function troughs(J: number, seed: number) {
  const memo = new Map<string, [number, number]>()
  return (i: number, j: number): [number, number] => {
    const k = `${i},${j}`
    let t = memo.get(k)
    if (!t) {
      const r = seeded((Math.imul(i, 73856093) ^ Math.imul(j, 19349663) ^ seed) >>> 0)
      t = [i + 0.5 + J * (r() - 0.5), j + 0.5 + J * (r() - 0.5)]
      memo.set(k, t)
    }
    return t
  }
}
const bisector = (q: [number, number], a: [number, number], b: [number, number]) => {
  const ex = b[0] - a[0]
  const ey = b[1] - a[1]
  return ((0.5 * ex + a[0] - q[0]) * ex + (0.5 * ey + a[1] - q[1]) * ey) / Math.hypot(ex, ey)
}
/** The border distance with the shader's windows (pass 1 and pass 2 each `r` cells around), and with every trough within 4 cells. */
function borders(q: [number, number], t: (i: number, j: number) => [number, number], r: number): { window: number; full: number } {
  const cx = Math.floor(q[0])
  const cy = Math.floor(q[1])
  const nearest = (span: number) => {
    let best = Infinity
    let at: [number, number] = [cx, cy]
    for (let j = -span; j <= span; j++)
      for (let i = -span; i <= span; i++) {
        const s = t(cx + i, cy + j)
        const d = (s[0] - q[0]) ** 2 + (s[1] - q[1]) ** 2
        if (d < best) {
          best = d
          at = [cx + i, cy + j]
        }
      }
    return at
  }
  const ca = nearest(1)
  const a = t(ca[0], ca[1])
  let window = Infinity
  for (let j = -r; j <= r; j++) for (let i = -r; i <= r; i++) if (i || j) window = Math.min(window, bisector(q, a, t(ca[0] + i, ca[1] + j)))
  const cf = nearest(4)
  const af = t(cf[0], cf[1])
  let full = Infinity
  for (let j = -5; j <= 5; j++) for (let i = -5; i <= 5; i++) if (i || j) full = Math.min(full, bisector(q, af, t(cf[0] + i, cf[1] + j)))
  return { window, full }
}

describe("the caustics program", () => {
  it("is a curated color program with help naming its ramp and its params", () => {
    expect(PROGRAMS).toContain("caustics")
    expect(PROGRAM_DEFS.caustics.output).toBe("color")
    expect(PROGRAM_DEFS.caustics.derivatives).toBeUndefined()
    expect(PROGRAM_HELP.caustics).toMatch(/a ramp from the floor to the light/)
    expect(PROGRAM_PARAMS.caustics).toEqual(["cells", "nets", "lineWidth", "dispersion", "scale", "warp", "octaves", "angle", "stretch"])
  })
  it("keeps the construction the windows were checked for: troughs jittered 0.6 of a cell, two 3x3 passes, constant loops, no time", () => {
    const body = PROGRAM_DEFS.caustics.body
    expect(body).not.toMatch(/uTime|iTime/)
    expect(body).toContain("const float CJ = 0.6;")
    expect(body.match(/for \(int j = -1; j <= 1; j\+\+\) \{\n\s+for \(int i = -1; i <= 1; i\+\+\) \{/g)).toHaveLength(2)
    expect(body).not.toMatch(/for \(int [a-z] = -2/)
    for (const loop of body.match(/for \(int [a-z] = [^;]+; [a-z] <=? [^;]+;/g) ?? []) expect(loop).toMatch(/<=? \d+;$/)
    // The bisector distance, and the fold's 1 / sqrt profile.
    expect(body).toContain("float d = dot(0.5 * e + a - q, e) * inv;")
    expect(body).toContain("sqrt(w / (abs(d) + w))")
  })
  it("never misses a nearer border with its windows at jitter 0.6, and would past it", () => {
    for (const seed of [1, 7, 4242]) {
      const t = troughs(0.6, seed)
      const r = seeded(seed * 31 + 5)
      for (let n = 0; n < 20000; n++) {
        const q: [number, number] = [r() * 200 - 100, r() * 200 - 100]
        const { window, full } = borders(q, t, 1)
        expect(window, `seed ${seed} at ${q.join(", ")}`).toBeCloseTo(full, 9)
      }
    }
    // At jitter 0.9 the same windows miss borders: the bound is real.
    const t = troughs(0.9, 3)
    const r = seeded(99)
    let missed = 0
    for (let n = 0; n < 20000; n++) {
      const q: [number, number] = [r() * 200 - 100, r() * 200 - 100]
      const { window, full } = borders(q, t, 1)
      if (window - full > 1e-9) missed++
    }
    expect(missed).toBeGreaterThan(0)
  })
  it("reads every uniform it needs from the shared head", () => {
    const src = fragmentSource("caustics")
    for (const u of ["uCells", "uDispersion"]) expect(src, u).toContain(`uniform float ${u};`)
    expect(src).toContain("uniform int uNets;")
  })
})

describe("validating caustics", () => {
  it("takes a ramp of 2 to 5 colors and either blend", () => {
    for (const colors of [["black", "white"], ["black", "blue", "cyan", "glow", "white"]]) expect(errorsOf(caustics({ colors })), colors.join()).toEqual([])
    expect(errorsOf(caustics({ colors: ["black", "white"], blend: "add" }))).toEqual([])
    expect(errorsOf(caustics({ colors: ["black"] })).join()).toMatch(/colors: must be 2 to 5 colors/)
  })
  it("refuses each own param out of its range", () => {
    for (const [k, bad, range] of [
      ["cells", 2, "3 to 40"],
      ["cells", 41, "3 to 40"],
      ["nets", 0, "1 to 2"],
      ["nets", 3, "1 to 2"],
      ["dispersion", -0.1, "0 to 1"],
      ["dispersion", 1.1, "0 to 1"],
    ] as const)
      expect(errorsOf(caustics({ [k]: bad })), `${k} ${bad}`).toEqual([`layers[0].${k}: must be ${range}`])
  })
  it("fills its defaults only for caustics, and keeps every other shader's hash and job", () => {
    expect(spec([caustics()]).layers[0]).toMatchObject(CAUSTICS)
    for (const other of [{ type: "shader" }, { type: "shader", program: "sea", colors: ["ground", "horizon", "sky-mid", "sun"] }]) {
      const l = spec([other]).layers[0]!
      const j = job([other])
      for (const k of OWN) {
        expect(l, k).not.toHaveProperty(k)
        expect(j, k).not.toHaveProperty(k)
      }
    }
    for (const k of OWN) expect(errorsOf({ type: "shader", [k]: 1 }).join(), k).toMatch(new RegExp(`layers\\[0\\]\\.${k}: .*caustics`))
    expect(specHash(minimal([caustics({ ...CAUSTICS })]))).toBe(specHash(minimal([caustics()])))
    for (const change of [{ cells: 20 }, { nets: 2 }, { dispersion: 0.5 }])
      expect(specHash(minimal([caustics(change)])), JSON.stringify(change)).not.toBe(specHash(minimal([caustics()])))
  })
  it("publishes the caustics-only params in the schema, absent for every other program", () => {
    const text = JSON.stringify(sceneJsonSchema())
    for (const k of OWN) expect(text, k).toMatch(new RegExp(`"${k}":\\{[^}]*"description":"caustics: [^"]*\\(only when program is caustics\\)"`))
  })
})

describe("caustics stay out of the bar band", () => {
  it("is held to the soft layers' cover rule, with its fix, and waived as every keep-clear rule is", () => {
    expect(SOFT_PROGRAMS).toContain("caustics")
    expect(errorsOf(caustics())).toEqual([])
    const under = { type: "shader", program: "caustics", colors: ["black", "white"] }
    expect(errorsOf(under).join()).toMatch(/layers\[0\]: the caustics layer starts at y 0, inside the bar band .*set top to "bar" with a feather of at least \d+/)
    expect(errorsOf(caustics({ feather: 10 })).join()).toMatch(/the caustics layer is not fully faded in until y \d+, inside the bar band/)
    expect(errorsOf(under, { keepClear: { bar: false } })).toEqual([])
    expect(errorsOf({ ...under, opacity: 0.4 })).toEqual([])
    // A band below the bar is clear whatever its feather.
    expect(errorsOf({ ...under, top: 0.5 })).toEqual([])
  })
})

describe("a caustics job", () => {
  it("carries its own params and draws again when one changes", () => {
    expect(job([caustics({ cells: 20, nets: 1, dispersion: 0.4 })])).toMatchObject({ program: "caustics", cells: 20, nets: 1, dispersion: 0.4 })
    const base = jobKey(job([caustics()]))
    for (const change of [{ cells: 20 }, { dispersion: 0.5 }, { lineWidth: 3 }, { warp: 0 }])
      expect(jobKey(job([caustics(change)])), JSON.stringify(change)).not.toBe(base)
    // Two nets over the whole canvas fit only at half resolution.
    const half = { resolution: 0.5 }
    expect(jobKey(job([caustics({ ...half, nets: 2 })]))).not.toBe(jobKey(job([caustics(half)])))
  })
  it("gives lineWidth in the bitmap's px: the same design width at every size", () => {
    const at = (w: number, h: number) => renderSpec(spec([caustics({ lineWidth: 2 })]), dark, geo, { w, h }).gl.jobs[0] as ShaderJob
    expect(at(1920, 1080).lineWidth).toBeCloseTo(2, 9)
    expect(at(3840, 2160).lineWidth).toBeCloseTo(4, 9)
  })
})

describe("what caustics cost", () => {
  const layer = (extra: object = {}) => spec([caustics(extra)]).layers[0]!
  const e = PROGRAM_EVALS.caustics
  it("charges its nets over its band, and the swell's octaves only with warp; dispersion and cells cost nothing more", () => {
    expect(shaderEvals(layer({ nets: 1, warp: 0 }))).toBeCloseTo(e.fixed + e.perNet!, 9)
    expect(shaderEvals(layer({ nets: 2, warp: 0, resolution: 0.5 }))).toBeCloseTo(e.fixed + 2 * e.perNet!, 9)
    expect(shaderEvals(layer({ nets: 1, warp: 1, octaves: 3 }))).toBeCloseTo(e.fixed + e.perNet! + 3 * e.perOctave, 9)
    expect(shaderEvals(layer({ nets: 1, warp: 0, dispersion: 1, cells: 40 }))).toBeCloseTo(e.fixed + e.perNet!, 9)
    // A band half the canvas, half the cost.
    expect(shaderEvals(layer({ nets: 2, warp: 0, top: 0.5, bottom: 1 }))).toBeCloseTo((e.fixed + 2 * e.perNet!) * 0.5, 9)
    // The evaluations are a pixel's; resolution prices the pixels (its square), not them.
    expect(shaderRaster(layer({ nets: 2, warp: 0, resolution: 0.5 }))).toBeCloseTo(COST.gl + 0.25 * COST.shaderEval * (e.fixed + 2 * e.perNet!), 6)
  })
  it("is listed for agents with its evaluations and an example that validates, clear of the bar and beside a subject", () => {
    const listed = describeCatalog().programs.caustics as { help: string; evals: object; params: readonly string[]; example: Record<string, unknown> }
    expect(listed).toMatchObject({ help: PROGRAM_HELP.caustics, evals: PROGRAM_EVALS.caustics, params: PROGRAM_PARAMS.caustics })
    expect(validateSpec(minimal([listed.example])).errors).toEqual([])
    const withPeak = validateSpec(minimal([{ type: "sky" }, listed.example, { type: "peak", x: "focus", top: 0.56, base: "horizon", width: 620 }]))
    expect(withPeak.errors).toEqual([])
    expect(withPeak.raster).toBeLessThanOrEqual(LIMITS.raster)
    const shader = describeCatalog().primitives.find((p) => p.type === "shader")!
    for (const k of OWN) expect(shader.params[k]?.help, k).toMatch(/^caustics: /)
    expect(shader.params.lineWidth?.help).toMatch(/caustics: the lines' bright core/)
  })
})

describe("the Pool light library scene", () => {
  it("validates within the budget, needs WebGL, keeps the bar band clear and has its subject in the right third", () => {
    const s = sceneByName("pool-light")!
    expect(s.gl).toBe(true)
    const v = validateSpec(s.scene)
    expect(v.errors).toEqual([])
    expect(v.raster).toBeLessThanOrEqual(LIMITS.raster)
    const r = renderSpec(s.scene, dark, geo, { w: 1920, h: 1080 })
    expect(r.errors).toEqual([])
    const j = r.gl.jobs.find((x) => x.kind === "shader" && x.program === "caustics") as ShaderJob
    const c = composition(geo, s.scene.horizon, "right")
    expect(j.top).toBeGreaterThanOrEqual(c.barBottom + 0.03 * c.H)
    const sun = s.scene.layers.find((l) => l.type === "sun")!
    expect(sun.x).toBe("focus")
  })
})
