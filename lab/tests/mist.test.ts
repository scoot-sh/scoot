// The mist program: what the validator (its colors, its own params, the bar
// band it must leave clear), the cost model and the job carry for it. Its
// pixels (the bank's profile against its formula, clear above it, lit on
// the sun's side, the same bytes on every bake) need a browser:
// scripts/gl-determinism.cjs draws them, and scripts/raster-fuzz.cjs times
// it (the mist cases).
import { describe, expect, it } from "vitest"
import { COST } from "../src/wallpaper/cost"
import { derivePalette } from "../src/wallpaper/palette"
import { composition, defaultGeometry, renderSpec } from "../src/wallpaper/render"
import { describeCatalog, LIMITS, rasterCost, sceneJsonSchema, specHash, validateSpec } from "../src/wallpaper/spec"
import { jobKey, type ShaderJob } from "../src/wallpaper/gl/jobs"
import { shaderBand, shaderEvals, shaderRaster } from "../src/wallpaper/gl/prims"
import { fragmentSource, MIST, PROGRAM_DEFS, PROGRAM_EVALS, PROGRAM_HELP, PROGRAM_PARAMS, PROGRAMS } from "../src/wallpaper/gl/programs"
import { sceneByName } from "../src/wallpaper/library"
import { fbmField } from "./gnoise-port"

const dark = derivePalette({ background: "#141615", foreground: "#f1efea", accent: "#fd8c60", polarity: "dark" })
const COLORS = ["far", "haze", "glow"]
const OWN = ["floor", "rise", "fog", "wisp"] as const
// Clear of the bar: from its bottom, faded in over more than the default margin.
const CLEAR = { top: "bar", feather: 120 }
const mist = (extra: object = {}) => ({ type: "shader", program: "mist", colors: COLORS, ...CLEAR, ...extra })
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

describe("the mist program", () => {
  it("is a curated density program with help naming its three colors", () => {
    expect(PROGRAMS).toContain("mist")
    expect(PROGRAM_DEFS.mist.output).toBe("density")
    // No fwidth: pixels outside the band return at once, so it costs only its band.
    expect(PROGRAM_DEFS.mist.derivatives).toBeUndefined()
    expect(fragmentSource("mist")).not.toMatch(/fwidth|#define DERIVATIVES/)
    expect(fragmentSource("mist")).toMatch(/#define DENSITY/)
    expect(PROGRAM_HELP.mist).toMatch(/shade, body and lit/)
    expect(PROGRAM_PARAMS.mist).toEqual(["scale", "octaves", "angle", "stretch", "warp", ...OWN])
  })
  it("thins by e every rise above its floor, the wisps in its log density: one noise pass, no light march", () => {
    const body = PROGRAM_DEFS.mist.body
    // The optical depth: fog at the floor, e-folds of height above it, the noise in deviations times wisp.
    expect(body).toMatch(/float tau = uFog \* exp\(max\(uWisp \* s - h, -40\.0\)\);/)
    expect(body).toMatch(/float a = 1\.0 - exp\(-tau\);/)
    expect(body.match(/for \(int i = 0; i < 6; i\+\+\)/g)).toHaveLength(1)
    expect(body).not.toMatch(/\bfbm\(|\bfbmD\(|gnoiseD\(/)
    expect(body).not.toMatch(/uTime|iTime/)
    // The warp's offsets are scoot's own, not the domain-warping article's (nor the clouds').
    expect(body).not.toMatch(/vec2\(8\.3, 2\.8\)|vec2\(5\.2, 1\.3\)|vec2\(1\.7, 9\.2\)|vec2\(3\.1, 7\.4\)|vec2\(6\.9, 4\.6\)/)
  })
  it("reads every uniform it needs from the shared head", () => {
    const src = fragmentSource("mist")
    for (const u of ["uFloor", "uRise", "uFog", "uWisp", "uHorizon"]) expect(src, u).toContain(`uniform float ${u};`)
    expect(src).toContain("uniform vec2 uSun;")
  })
})

describe("mist's wisp", () => {
  // The deviation constant the shader divides the field by, so wisp counts e-folds per deviation.
  const K = Number(/float sd = ([0-9.]+) \* sqrt\(all2\) \/ total;/.exec(PROGRAM_DEFS.mist.body)?.[1])
  it("divides the field by its measured deviation: within 5% of one deviation at every octave count", () => {
    expect(K).toBeGreaterThan(0)
    let r = 777
    const rnd = () => (r = (Math.imul(r, 1664525) + 1013904223) >>> 0) / 4294967296
    for (const [octaves, seed] of [[1, 3], [3, 11], [6, 5]] as const) {
      const out: number[] = []
      let k = 0
      for (let i = 0; i < 60000; i++) {
        const [n, kk] = fbmField(rnd() * 500 - 250, rnd() * 500 - 250, octaves, seed)
        out.push(n)
        k = kk
      }
      const mean = out.reduce((a, b) => a + b, 0) / out.length
      const sd = Math.sqrt(out.reduce((a, b) => a + (b - mean) ** 2, 0) / out.length) / (K * k)
      expect(Math.abs(sd - 1), `octaves ${octaves}: ${sd}`).toBeLessThan(0.05)
    }
  })
})

describe("validating mist", () => {
  it("takes exactly three colors and says which in one sentence", () => {
    expect(errorsOf(mist())).toEqual([])
    const msg = 'layers[0]: program "mist" takes 3 colors: shade, body and lit'
    expect(errorsOf(mist({ colors: COLORS.slice(0, 2) }))).toEqual([msg])
    expect(errorsOf(mist({ colors: [...COLORS, "white"] }))).toEqual([msg])
  })
  it("refuses each own param out of its range", () => {
    for (const [k, bad, range] of [
      ["rise", 9, "10 to 400"],
      ["rise", 401, "10 to 400"],
      ["fog", 0.4, "0.5 to 12"],
      ["fog", 13, "0.5 to 12"],
      ["wisp", -0.1, "0 to 2"],
      ["wisp", 2.1, "0 to 2"],
    ] as const)
      expect(errorsOf(mist({ [k]: bad })), `${k} ${bad}`).toEqual([`layers[0].${k}: must be ${range}`])
    for (const ok of [{ rise: 10 }, { rise: 400 }, { fog: 0.5 }, { fog: 12 }, { wisp: 0 }, { wisp: 2 }, { floor: 0.9 }, { floor: { at: "horizon", d: 0.05 } }])
      expect(errorsOf(mist(ok)), JSON.stringify(ok)).toEqual([])
  })
  it("fills the defaults only for mist, and keeps every other shader's hash and job", () => {
    expect(spec([mist()]).layers[0]).toMatchObject({ floor: "horizon", rise: MIST.rise, fog: MIST.fog, wisp: MIST.wisp })
    const clouds = { type: "shader", program: "clouds", colors: ["ground", "sky-mid", "glow", "sun"], top: "bar", feather: 120 }
    for (const other of [{ type: "shader" }, { type: "shader", program: "sea", colors: ["ground", "horizon", "sky-mid", "sun"] }, clouds]) {
      const l = spec([other]).layers[0]!
      const j = job([other])
      for (const k of OWN) {
        expect(l, k).not.toHaveProperty(k)
        expect(j, k).not.toHaveProperty(k)
      }
    }
    for (const k of OWN) expect(errorsOf({ type: "shader", [k]: k === "floor" ? 0.5 : 1 }).join(), k).toMatch(new RegExp(`layers\\[0\\]\\.${k}: .*mist`))
    // Mist that spells out its defaults is the mist that leaves them out.
    expect(specHash(minimal([mist({ floor: "horizon", rise: MIST.rise, fog: MIST.fog, wisp: MIST.wisp })]))).toBe(specHash(minimal([mist()])))
    for (const change of [{ floor: 0.8 }, { rise: 150 }, { fog: 8 }, { wisp: 0 }])
      expect(specHash(minimal([mist(change)])), JSON.stringify(change)).not.toBe(specHash(minimal([mist()])))
  })
  it("publishes the mist-only params in the schema, absent for every other program", () => {
    const text = JSON.stringify(sceneJsonSchema())
    expect(text).toContain('"mist"')
    for (const k of OWN) expect(text, k).toMatch(new RegExp(`"${k}":\\{[^}]*"description":"mist: [^"]*\\(only when program is mist\\)"`))
    expect(text).toMatch(/"else":\{"properties":\{"floor":false,"rise":false,"fog":false,"wisp":false\}\}/)
  })
})

describe("mist leaves the bar band clear", () => {
  const barMsg = /layers\[0\]: the mist layer .*bar band.*keepClear\.bar to false/
  const cloudsMsg = /layers\[0\]: the clouds layer .*bar band/
  const clouds = (extra: object) => ({ type: "shader", program: "clouds", colors: ["ground", "sky-mid", "glow", "sun"], ...extra })
  const fade = Math.ceil(BAND - comp.barBottom)
  // Every cell: top above or at the bar x feather under or over the margin x margin none, default or 0.1, for both soft programs.
  it("refuses a bank above the bar's bottom, or not faded in past the margin, in every cell, as it does clouds", () => {
    for (const margin of [0, 0.03, 0.1]) {
      const band = comp.barBottom + margin * comp.H
      const need = Math.ceil(band - comp.barBottom)
      for (const [top, feather] of [
        [0, 0],
        [0, 600],
        [{ at: "bar", d: -0.01 }, 200],
        ["bar", Math.max(need - 1, 0)],
        ["bar", need],
        ["bar", need + 40],
      ] as const) {
        const above = top !== "bar"
        const short = top === "bar" && feather < need
        const refused = above || short
        const scene = { keepClear: { bar: true, margin } }
        const label = JSON.stringify({ margin, top, feather })
        const m = errorsOf(mist({ top, feather }), scene).join()
        const c = errorsOf(clouds({ top, feather }), scene).join()
        if (refused) {
          expect(m, `mist ${label}`).toMatch(barMsg)
          expect(c, `clouds ${label}`).toMatch(cloudsMsg)
        } else {
          expect(m, `mist ${label}`).toBe("")
          expect(c, `clouds ${label}`).toBe("")
        }
      }
    }
    expect(fade).toBeGreaterThan(0)
  })
  it("passes a bank starting below the band, whatever its feather", () => {
    expect(errorsOf(mist({ top: (BAND + 1) / comp.H, feather: 0 }))).toEqual([])
    expect(errorsOf(mist({ top: { at: "horizon", d: -0.2 }, feather: 0 }))).toEqual([])
  })
  it("is waived as every keep-clear rule is: keepClear.bar false, or a faint layer", () => {
    expect(errorsOf(mist({ top: 0, feather: 0 }), { keepClear: { bar: false } })).toEqual([])
    expect(errorsOf(mist({ top: 0, feather: 0, opacity: 0.4 }))).toEqual([])
    expect(errorsOf(mist({ top: 0, feather: 0, opacity: 0.5 })).join()).toMatch(barMsg)
  })
  it("names the fix: the bar plus a feather of the margin, or a top below the band", () => {
    const msg = errorsOf(mist({ top: 0, feather: 0 })).join()
    expect(msg).toContain(`feather of at least ${fade}`)
    expect(msg).toContain(`below y ${Math.ceil(BAND)}`)
  })
  it("ignores an empty band: a bank whose bottom is above its top draws nothing", () => {
    expect(errorsOf(mist({ top: 0, bottom: 0, feather: 0 }))).toEqual([])
  })
})

describe("a mist job", () => {
  it("keeps its band as given: a bank may reach below the horizon, under the nearer ridges", () => {
    expect(job([mist()]).bottom).toBe(comp.H)
    expect(job([mist({ bottom: 0.9 })]).bottom).toBeCloseTo(0.9 * comp.H, 6)
    expect(job([mist()]).top).toBeCloseTo(comp.barBottom, 6)
  })
  it("carries its floor in design px, its params and the sun, and draws again when one changes", () => {
    const j = job([{ type: "sun", x: 0.8, y: 0.6, r: 60 }, mist({ floor: 0.8, rise: 150, fog: 6, wisp: 1.2 })])
    expect(j).toMatchObject({ program: "mist", rise: 150, fog: 6, wisp: 1.2 })
    expect(j.floor).toBeCloseTo(0.8 * comp.H, 6)
    expect(job([mist()]).floor).toBeCloseTo(comp.horizon, 6)
    expect(j.sun).toEqual([0.8 * comp.W, 0.6 * comp.H])
    const base = jobKey(job([mist()]))
    for (const change of [{ floor: 0.8 }, { rise: 150 }, { fog: 6 }, { wisp: 1.2 }]) expect(jobKey(job([mist(change)])), JSON.stringify(change)).not.toBe(base)
    // Moving the sun redraws the mist.
    expect(jobKey(job([{ type: "sun", x: 0.3, y: 0.6, r: 60 }, mist()]))).not.toBe(jobKey(job([{ type: "sun", x: 0.8, y: 0.6, r: 60 }, mist()])))
  })
  it("draws at half size with resolution 0.5", () => {
    const j = job([mist({ resolution: 0.5 })], {}, { w: 1920, h: 1080 })
    expect([j.w, j.h]).toEqual([960, 540])
  })
})

describe("what mist costs", () => {
  const layer = (extra: object = {}, scene: object = {}) => spec([mist(extra)], scene).layers[0]!
  it("is charged its band, fixed part included", () => {
    expect(PROGRAM_EVALS.mist.banded).toBe(true)
    expect(shaderBand(layer({ top: 0.5, bottom: 0.8, feather: 0 }))).toBeCloseTo(0.3, 9)
    const l = layer({ octaves: 5, top: 0.4, bottom: 0.9, feather: 0 })
    const e = PROGRAM_EVALS.mist
    expect(shaderEvals(l)).toBeCloseTo((e.fixed + e.perOctave * 5) * 0.5, 9)
    expect(rasterCost([l]) - COST.base - 2 * COST.element).toBeCloseTo(COST.gl + COST.shaderEval * shaderEvals(l), 9)
  })
  it("costs a quarter of its draw at resolution 0.5", () => {
    const full = shaderRaster(layer({ octaves: 6 })) - COST.gl
    expect(shaderRaster(layer({ octaves: 6, resolution: 0.5 })) - COST.gl).toBeCloseTo(full / 4, 9)
  })
  it("at its most expensive, full size over the whole canvas, still fits beside a sky and a sun", () => {
    const worst = mist({ octaves: 6, top: 0, feather: 0, bottom: 1 })
    const v = validateSpec(minimal([{ type: "sky" }, { type: "sun", r: 60, y: { at: "horizon", d: -0.05 } }, worst], { keepClear: { bar: false } }))
    expect(v.errors).toEqual([])
    expect(v.raster).toBeLessThanOrEqual(LIMITS.raster)
  })
  it("is listed for agents with its evaluations and an example that validates", () => {
    const listed = describeCatalog().programs.mist as { help: string; evals: object; params: readonly string[]; example: Record<string, unknown> }
    expect(listed).toMatchObject({ help: PROGRAM_HELP.mist, evals: PROGRAM_EVALS.mist, params: PROGRAM_PARAMS.mist })
    expect(validateSpec(minimal([listed.example])).errors).toEqual([])
    expect(listed.example.resolution).toBe(0.5)
    const shader = describeCatalog().primitives.find((p) => p.type === "shader")!
    for (const k of OWN) expect(shader.params[k]?.help, k).toMatch(/^mist: /)
  })
})

describe("the Valley mist library scene", () => {
  it("validates within the budget, needs WebGL, and lays a half-size bank between two ranges, clear of the bar", () => {
    const s = sceneByName("valley-mist")!
    expect(s.gl).toBe(true)
    const v = validateSpec(s.scene)
    expect(v.errors).toEqual([])
    expect(v.raster).toBeLessThanOrEqual(LIMITS.raster)
    const layers = s.scene.layers as { type: string; program?: string }[]
    const at = layers.findIndex((l) => l.type === "shader" && l.program === "mist")
    expect(layers.slice(0, at).some((l) => l.type === "ridges"), "a far range behind the bank").toBe(true)
    expect(layers.slice(at + 1).some((l) => l.type === "ridges"), "a near range in front of it").toBe(true)
    const r = renderSpec(s.scene, dark, geo, { w: 1920, h: 1080 })
    expect(r.errors).toEqual([])
    const j = r.gl.jobs.find((x) => x.kind === "shader" && x.program === "mist") as ShaderJob
    const c = composition(geo, s.scene.horizon, "right")
    expect(j.w).toBe(960)
    expect(j.top).toBeGreaterThanOrEqual(c.barBottom)
  })
})
