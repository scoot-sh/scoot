// The clouds program: what the validator (its colors, its own params, the
// bar band it must leave clear), the cost model and the job carry for it.
// Its pixels (a lit deck, clear between clouds, the same bytes on every
// bake) need a browser: scripts/gl-determinism.cjs draws the Cloud deck
// library scene, and scripts/raster-fuzz.cjs times it (the clouds6 cases).
import { describe, expect, it } from "vitest"
import { COST } from "../src/wallpaper/cost"
import { derivePalette } from "../src/wallpaper/palette"
import { composition, defaultGeometry, renderSpec } from "../src/wallpaper/render"
import { describeCatalog, LIMITS, rasterCost, sceneJsonSchema, specHash, validateSpec } from "../src/wallpaper/spec"
import { jobKey, type ShaderJob } from "../src/wallpaper/gl/jobs"
import { HORIZON_MAX, shaderBand, shaderEvals, shaderRaster } from "../src/wallpaper/gl/prims"
import { fragmentSource, PROGRAM_DEFS, PROGRAM_EVALS, PROGRAM_HELP, PROGRAM_PARAMS, PROGRAMS } from "../src/wallpaper/gl/programs"
import { sceneByName } from "../src/wallpaper/library"

const dark = derivePalette({ background: "#141615", foreground: "#f1efea", accent: "#fd8c60", polarity: "dark" })
const COLORS = ["ground", "sky-mid", "glow", "sun"]
const OWN = ["coverage", "softness", "lining", "thickness"] as const
// Clear of the bar: from its bottom, faded in over more than the default margin.
const CLEAR = { top: "bar", feather: 120 }
const clouds = (extra: object = {}) => ({ type: "shader", program: "clouds", colors: COLORS, ...CLEAR, ...extra })
const minimal = (layers: unknown[], extra: object = {}) => ({ version: 1, seed: 1, layers, ...extra })
const spec = (layers: unknown[], extra: object = {}) => {
  const v = validateSpec(minimal(layers, extra))
  if (!v.spec) throw new Error(v.errors.join("; "))
  return v.spec
}
const geo = defaultGeometry()
const comp = composition(geo, 0.72, "right")
// The bar band the keep-clear rules use: the bar's bottom plus the default margin (0.03 of the height).
const BAND = comp.barBottom + 0.03 * comp.H
const job = (layers: unknown[], extra: object = {}, size?: { w: number; h: number }) =>
  renderSpec(spec(layers, extra), dark, geo, size).gl.jobs.find((j) => j.kind === "shader") as ShaderJob
const errorsOf = (layer: object, extra: object = {}) => validateSpec(minimal([layer], extra)).errors

describe("the clouds program", () => {
  it("is a curated density program with help naming its four colors", () => {
    expect(PROGRAMS).toContain("clouds")
    expect(PROGRAM_DEFS.clouds.output).toBe("density")
    // No fwidth: pixels outside the band return at once, so it costs only its band.
    expect(PROGRAM_DEFS.clouds.derivatives).toBeUndefined()
    expect(fragmentSource("clouds")).not.toMatch(/fwidth|#define DERIVATIVES/)
    expect(fragmentSource("clouds")).toMatch(/#define DENSITY/)
    expect(PROGRAM_HELP.clouds).toMatch(/shadow, body, lit and rim/)
    expect(PROGRAM_PARAMS.clouds).toEqual(["scale", "octaves", "angle", "stretch", "warp", ...OWN])
  })
  it("lights the deck from one noise pass: gnoiseD per octave, no second fbm toward the sun", () => {
    const body = PROGRAM_DEFS.clouds.body
    expect(body.match(/gnoiseD\(/g)).toHaveLength(1)
    expect(body).not.toMatch(/\bfbm\(|\bfbmD\(/)
    expect(body.match(/for \(int i = 0; i < 6; i\+\+\)/g)).toHaveLength(1)
    expect(body).not.toMatch(/uTime|iTime/)
    // Beer law: light falls off as exp(-optical depth), floored so no denormal reaches SwiftShader.
    expect(body).toMatch(/exp\(max\(-/)
    // The silver lining mixes toward the rim by lining alone: lining 0 mixes none, and nothing is added and clipped.
    expect(body).toMatch(/c = mix\(c, uColors\[3\], clamp\(uLining \* /)
    expect(body).not.toMatch(/c \+= uColors\[3\]/)
    // The warp's offsets are scoot's own, not the domain-warping article's.
    expect(body).not.toMatch(/vec2\(8\.3, 2\.8\)|vec2\(5\.2, 1\.3\)|vec2\(1\.7, 9\.2\)/)
  })
  it("reads every uniform it needs from the shared head", () => {
    const src = fragmentSource("clouds")
    for (const u of ["uCoverage", "uSoftness", "uLining", "uThickness", "uHorizon"]) expect(src, u).toContain(`uniform float ${u};`)
    expect(src).toContain("uniform vec2 uSun;")
  })
})

// The prelude's gradient noise and the clouds' fbm, ported to JS (uint math
// as GLSL does it): the coverage threshold rests on its deviation.
const pcg = (v: number) => {
  const s = (Math.imul(v >>> 0, 747796405) + 2891336453) >>> 0
  const w = Math.imul(((s >>> ((s >>> 28) + 4)) ^ s) >>> 0, 277803737) >>> 0
  return ((w >>> 22) ^ w) >>> 0
}
const hash2 = (x: number, y: number, seed: number) => pcg((Math.imul(x >>> 0, 1597334677) ^ Math.imul(y >>> 0, 3812015801) ^ seed) >>> 0)
function gnoise(px: number, py: number, seed: number): number {
  const ix = Math.floor(px)
  const iy = Math.floor(py)
  const fx = px - ix
  const fy = py - iy
  const fade = (f: number) => f * f * f * (f * (f * 6 - 15) + 10)
  const corner = (x: number, y: number, a: number, b: number) => {
    const h = hash2(x, y, seed)
    return ((h & 65535) * (2 / 65535) - 1) * a + ((h >>> 16) * (2 / 65535) - 1) * b
  }
  const mix = (a: number, b: number, t: number) => a + (b - a) * t
  const ux = fade(fx)
  return 1.2 * mix(mix(corner(ix, iy, fx, fy), corner(ix + 1, iy, fx - 1, fy), ux), mix(corner(ix, iy + 1, fx, fy - 1), corner(ix + 1, iy + 1, fx - 1, fy - 1), ux), fade(fy))
}
/** The clouds' fbm at a point, normalized, and sqrt(sum a^2) / sum a for its octaves. */
function cloudField(x: number, y: number, octaves: number, seed: number): [number, number] {
  let n = 0
  let total = 0
  let all2 = 0
  let a = 0.5
  for (let i = 0; i < octaves; i++) {
    n += a * gnoise(x, y, seed)
    total += a
    all2 += a * a
    const nx = 0.8 * x - 0.6 * y
    const ny = 0.6 * x + 0.8 * y
    x = 2 * nx + 13.1
    y = 2 * ny + 7.7
    a *= 0.5
  }
  return [n / total, Math.sqrt(all2) / total]
}

describe("clouds' coverage", () => {
  // The deviation constant the shader's threshold uses.
  const K = Number(/float sd = ([0-9.]+) \* sqrt\(all2\) \/ total;/.exec(PROGRAM_DEFS.clouds.body)?.[1])
  const sample = (octaves: number, seed: number, count = 60000) => {
    let r = 12345
    const rnd = () => (r = (Math.imul(r, 1664525) + 1013904223) >>> 0) / 4294967296
    const out: number[] = []
    let k = 0
    for (let i = 0; i < count; i++) {
      const [n, kk] = cloudField(rnd() * 500 - 250, rnd() * 500 - 250, octaves, seed)
      out.push(n)
      k = kk
    }
    return { out, k }
  }
  it("models the field's deviation within 5% at every octave count", () => {
    expect(K).toBeGreaterThan(0)
    for (const octaves of [1, 3, 6]) {
      const { out, k } = sample(octaves, 11)
      const mean = out.reduce((a, b) => a + b, 0) / out.length
      const sd = Math.sqrt(out.reduce((a, b) => a + (b - mean) ** 2, 0) / out.length)
      expect(Math.abs((K * k) / sd - 1), `octaves ${octaves}: sd ${sd}`).toBeLessThan(0.05)
    }
  })
  it("covers about the share asked: within 0.04 from 0.15 to 0.85", () => {
    for (const [octaves, seed] of [[5, 11], [3, 7]] as const) {
      const { out, k } = sample(octaves, seed)
      for (const c of [0.15, 0.4, 0.6, 0.85]) {
        // The shader's threshold (t0): the logistic probit on the modelled deviation.
        const t0 = (K * k * Math.log((1 - c) / c)) / 1.7
        const share = out.filter((n) => n > t0).length / out.length
        expect(Math.abs(share - c), `coverage ${c}, octaves ${octaves}: ${share}`).toBeLessThan(0.04)
      }
    }
  })
})

describe("validating clouds", () => {
  it("takes exactly four colors and says which in one sentence", () => {
    expect(errorsOf(clouds())).toEqual([])
    const msg = 'layers[0]: program "clouds" takes 4 colors: shadow, body, lit and rim'
    expect(errorsOf(clouds({ colors: COLORS.slice(0, 3) }))).toEqual([msg])
    expect(errorsOf(clouds({ colors: [...COLORS, "white"] }))).toEqual([msg])
  })
  it("refuses each own param out of its range", () => {
    for (const [k, bad, range] of [
      ["coverage", 1.1, "0 to 1"],
      ["coverage", -0.1, "0 to 1"],
      ["softness", 0.01, "0.02 to 0.5"],
      ["softness", 0.6, "0.02 to 0.5"],
      ["lining", 1.5, "0 to 1"],
      ["thickness", 3.5, "0 to 3"],
      ["thickness", -1, "0 to 3"],
    ] as const)
      expect(errorsOf(clouds({ [k]: bad })), `${k} ${bad}`).toEqual([`layers[0].${k}: must be ${range}`])
    for (const ok of [{ coverage: 0 }, { coverage: 1 }, { softness: 0.02 }, { softness: 0.5 }, { lining: 0 }, { thickness: 0 }, { thickness: 3 }])
      expect(errorsOf(clouds(ok)), JSON.stringify(ok)).toEqual([])
  })
  it("fills the defaults only for clouds, and keeps every other shader's hash and job", () => {
    expect(spec([clouds()]).layers[0]).toMatchObject({ coverage: 0.4, softness: 0.15, lining: 0.6, thickness: 1 })
    for (const other of [{ type: "shader" }, { type: "shader", program: "sea", colors: COLORS }]) {
      const l = spec([other]).layers[0]!
      const j = job([other])
      for (const k of OWN) {
        expect(l, k).not.toHaveProperty(k)
        expect(j, k).not.toHaveProperty(k)
      }
    }
    for (const k of OWN) expect(errorsOf({ type: "shader", [k]: 0.5 }).join(), k).toMatch(new RegExp(`layers\\[0\\]\\.${k}: .*clouds`))
    // Clouds that spell out their defaults are the clouds that leave them out.
    expect(specHash(minimal([clouds({ coverage: 0.4, softness: 0.15, lining: 0.6, thickness: 1 })]))).toBe(specHash(minimal([clouds()])))
    for (const change of [{ coverage: 0.7 }, { softness: 0.3 }, { lining: 0 }, { thickness: 2 }])
      expect(specHash(minimal([clouds(change)])), JSON.stringify(change)).not.toBe(specHash(minimal([clouds()])))
  })
  it("publishes the clouds-only params in the schema, absent for every other program", () => {
    const shader = (sceneJsonSchema() as { $defs?: unknown; definitions?: unknown }) as object
    const text = JSON.stringify(shader)
    expect(text).toContain('"clouds"')
    for (const k of OWN) expect(text, k).toMatch(new RegExp(`"${k}":\\{"description":"clouds: [^"]*\\(only when program is clouds\\)"`))
    expect(text).toMatch(/"else":\{"properties":\{"coverage":false,"softness":false,"lining":false,"thickness":false\}\}/)
  })
})

describe("clouds leave the bar band clear", () => {
  const barMsg = /layers\[0\]: the clouds layer .*bar band.*keepClear\.bar to false/
  it("refuses a deck whose cover starts above the bar's bottom, whatever its feather", () => {
    expect(errorsOf(clouds({ top: 0, feather: 600 })).join()).toMatch(barMsg)
    expect(errorsOf(clouds({ top: { at: "bar", d: -0.01 }, feather: 200 })).join()).toMatch(barMsg)
  })
  it("refuses a deck from the bar's bottom that is not faded in past the margin", () => {
    expect(errorsOf(clouds({ top: "bar", feather: 0 })).join()).toMatch(barMsg)
    expect(errorsOf(clouds({ top: "bar", feather: Math.floor(BAND - comp.barBottom) - 1 })).join()).toMatch(barMsg)
  })
  it("passes a deck from the bar faded in over the margin, or one starting below the band", () => {
    expect(errorsOf(clouds({ top: "bar", feather: Math.ceil(BAND - comp.barBottom) }))).toEqual([])
    expect(errorsOf(clouds({ top: (BAND + 1) / comp.H, feather: 0 }))).toEqual([])
    expect(errorsOf(clouds({ top: { at: "bar", d: 0.05 }, feather: 0 }))).toEqual([])
  })
  it("follows the scene's margin: none lets a hard edge sit on the bar's bottom", () => {
    expect(errorsOf(clouds({ top: "bar", feather: 0 }), { keepClear: { bar: true, margin: 0 } })).toEqual([])
    expect(errorsOf(clouds({ top: "bar", feather: 40 }), { keepClear: { bar: true, margin: 0.1 } }).join()).toMatch(barMsg)
  })
  it("is waived as every keep-clear rule is: keepClear.bar false, or a faint layer", () => {
    expect(errorsOf(clouds({ top: 0, feather: 0 }), { keepClear: { bar: false } })).toEqual([])
    expect(errorsOf(clouds({ top: 0, feather: 0, opacity: 0.4 }))).toEqual([])
    expect(errorsOf(clouds({ top: 0, feather: 0, opacity: 0.5 })).join()).toMatch(barMsg)
  })
  it("applies to clouds alone: another program may still cover the bar", () => {
    expect(errorsOf({ type: "shader", program: "warp", top: 0 })).toEqual([])
    expect(errorsOf({ type: "shader", program: "mesh", top: 0, feather: 0 })).toEqual([])
  })
  it("names the fix: the bar plus a feather of the margin, or a top below the band", () => {
    const msg = errorsOf(clouds({ top: 0, feather: 0 })).join()
    expect(msg).toContain(`feather of at least ${Math.ceil(BAND - comp.barBottom)}`)
    expect(msg).toContain(`below y ${Math.ceil(BAND)}`)
  })
})

describe("a clouds job", () => {
  it("ends at the horizon whatever bottom says, and keeps a bottom above it", () => {
    expect(job([clouds()]).bottom).toBeCloseTo(comp.horizon, 6)
    expect(job([clouds({ bottom: 0.95 })]).bottom).toBeCloseTo(comp.horizon, 6)
    expect(job([clouds({ bottom: 0.5 })]).bottom).toBeCloseTo(0.5 * comp.H, 6)
    expect(job([clouds()]).top).toBeCloseTo(comp.barBottom, 6)
    // Another program's band is unchanged.
    expect(job([{ type: "shader", program: "warp" }]).bottom).toBe(comp.H)
  })
  it("draws nothing when its top is below the horizon: the band is empty, not inverted", () => {
    const j = job([clouds({ top: 0.9 })])
    expect(j.top).toBeGreaterThan(j.bottom)
  })
  it("carries its params and the sun, and draws again when one changes", () => {
    const j = job([{ type: "sun", x: 0.8, y: 0.6, r: 60 }, clouds({ coverage: 0.7, softness: 0.3, lining: 0.2, thickness: 2 })])
    expect(j).toMatchObject({ program: "clouds", coverage: 0.7, softness: 0.3, lining: 0.2, thickness: 2 })
    expect(j.sun).toEqual([0.8 * comp.W, 0.6 * comp.H])
    expect(j.horizon).toBeCloseTo(comp.horizon, 6)
    const base = jobKey(job([clouds()]))
    for (const change of [{ coverage: 0.7 }, { softness: 0.3 }, { lining: 0.2 }, { thickness: 2 }]) expect(jobKey(job([clouds(change)])), JSON.stringify(change)).not.toBe(base)
    // Moving the sun redraws the clouds.
    expect(jobKey(job([{ type: "sun", x: 0.3, y: 0.6, r: 60 }, clouds()]))).not.toBe(jobKey(job([{ type: "sun", x: 0.8, y: 0.6, r: 60 }, clouds()])))
  })
  it("draws at half size with resolution 0.5", () => {
    const j = job([clouds({ resolution: 0.5 })], {}, { w: 1920, h: 1080 })
    expect([j.w, j.h]).toEqual([960, 540])
  })
})

describe("what clouds cost", () => {
  const layer = (extra: object = {}, scene: object = {}) => spec([clouds(extra)], scene).layers[0]!
  it("is charged its band, never below the lowest horizon, fixed part included", () => {
    expect(PROGRAM_EVALS.clouds.banded).toBe(true)
    expect(shaderBand(layer())).toBeCloseTo(HORIZON_MAX, 9)
    expect(shaderBand(layer({ top: 0.1, feather: 0 }))).toBeCloseTo(HORIZON_MAX - 0.1, 9)
    expect(shaderBand(layer({ top: 0.1, bottom: 0.5, feather: 0 }))).toBeCloseTo(0.4, 9)
    expect(shaderBand(layer({ top: 0.1, bottom: 1, feather: 0 }))).toBeCloseTo(HORIZON_MAX - 0.1, 9)
    const l = layer({ octaves: 5 })
    const e = PROGRAM_EVALS.clouds
    expect(shaderEvals(l)).toBeCloseTo((e.fixed + e.perOctave * 5) * HORIZON_MAX, 9)
    expect(rasterCost([l]) - COST.base - 2 * COST.element).toBeCloseTo(COST.gl + COST.shaderEval * shaderEvals(l), 9)
  })
  it("costs a quarter of its draw at resolution 0.5", () => {
    const full = shaderRaster(layer({ octaves: 6 })) - COST.gl
    expect(shaderRaster(layer({ octaves: 6, resolution: 0.5 })) - COST.gl).toBeCloseTo(full / 4, 9)
  })
  it("at its most expensive, full size over the whole sky, still fits beside a sky and a sun", () => {
    const worst = clouds({ octaves: 6, top: 0, feather: 0, bottom: 1 })
    const v = validateSpec(minimal([{ type: "sky" }, { type: "sun", r: 60, y: { at: "horizon", d: -0.05 } }, worst], { horizon: 0.95, keepClear: { bar: false } }))
    expect(v.errors).toEqual([])
    expect(v.raster).toBeLessThanOrEqual(LIMITS.raster)
  })
  it("is listed for agents with its evaluations and an example that validates", () => {
    const listed = describeCatalog().programs.clouds as { help: string; evals: object; params: readonly string[]; example: Record<string, unknown> }
    expect(listed).toMatchObject({ help: PROGRAM_HELP.clouds, evals: PROGRAM_EVALS.clouds, params: PROGRAM_PARAMS.clouds })
    expect(validateSpec(minimal([listed.example])).errors).toEqual([])
    expect(listed.example.resolution).toBe(0.5)
    const shader = describeCatalog().primitives.find((p) => p.type === "shader")!
    for (const k of OWN) expect(shader.params[k]?.help, k).toMatch(/^clouds: /)
  })
})

describe("the Cloud deck library scene", () => {
  it("validates within the budget, needs WebGL, and lights a half-size deck from its sun, clear of the bar", () => {
    const s = sceneByName("cloud-deck")!
    expect(s.gl).toBe(true)
    const v = validateSpec(s.scene)
    expect(v.errors).toEqual([])
    expect(v.raster).toBeLessThanOrEqual(LIMITS.raster)
    const r = renderSpec(s.scene, dark, geo, { w: 1920, h: 1080 })
    expect(r.errors).toEqual([])
    const j = r.gl.jobs.find((x) => x.kind === "shader" && x.program === "clouds") as ShaderJob
    const c = composition(geo, s.scene.horizon, "right")
    expect(j.w).toBe(960)
    expect(j.sun[0]).toBeCloseTo(c.focus.x, 6)
    expect(j.top).toBeGreaterThanOrEqual(c.barBottom)
    expect(j.bottom).toBeLessThanOrEqual(c.horizon)
  })
})
