// The sea program: what the validator, the cost model and the job carry for
// it. Its pixels (the glitter path under the sun, the same bytes on every
// bake) need a browser: scripts/gl-determinism.cjs draws a sea (its
// shader-low scene), and scripts/raster-fuzz.cjs times it (the sea6 cases).
import { describe, expect, it } from "vitest"
import { COST } from "../src/wallpaper/cost"
import { derivePalette } from "../src/wallpaper/palette"
import { composition, defaultGeometry, renderSpec } from "../src/wallpaper/render"
import { describeCatalog, LIMITS, rasterCost, specHash, usesGl, validateSpec } from "../src/wallpaper/spec"
import { jobKey, type ShaderJob } from "../src/wallpaper/gl/jobs"
import { HORIZON_MIN, shaderBand, shaderEvals } from "../src/wallpaper/gl/prims"
import { fragmentSource, PROGRAM_DEFS, PROGRAM_EVALS, PROGRAM_HELP, PROGRAM_PARAMS, PROGRAMS } from "../src/wallpaper/gl/programs"

const dark = derivePalette({ background: "#141615", foreground: "#f1efea", accent: "#fd8c60", polarity: "dark" })
const COLORS = ["ground", "horizon", "sky-mid", "sun"]
const sea = (extra: object = {}) => ({ type: "shader", program: "sea", colors: COLORS, ...extra })
const minimal = (layers: unknown[], horizon?: number) => ({ version: 1, seed: 1, ...(horizon === undefined ? {} : { horizon }), layers })
const spec = (layers: unknown[], horizon?: number) => {
  const v = validateSpec(minimal(layers, horizon))
  if (!v.spec) throw new Error(v.errors.join("; "))
  return v.spec
}
const geo = defaultGeometry()
const job = (layers: unknown[], horizon?: number, size?: { w: number; h: number }) =>
  renderSpec(spec(layers, horizon), dark, geo, size).gl.jobs.find((j) => j.kind === "shader") as ShaderJob
const errorsOf = (layer: object) => validateSpec(minimal([layer])).errors
// A sun low enough to keep clear of the bar under the highest horizon.
const LOW_SUN = { type: "sun", r: 60, y: { at: "horizon", d: -0.05 } }

describe("the sea program", () => {
  it("is a curated color program with help and measured evaluations", () => {
    expect(PROGRAMS).toContain("sea")
    expect(PROGRAM_DEFS.sea.output).toBe("color")
    // No fwidth: pixels outside the band return at once, so it costs only its band.
    expect(PROGRAM_DEFS.sea.derivatives).toBeUndefined()
    expect(fragmentSource("sea")).not.toMatch(/fwidth|#define DERIVATIVES/)
    expect(PROGRAM_EVALS.sea).toEqual({ perOctave: 3, fixed: 8, banded: true })
    expect(PROGRAM_HELP.sea).toMatch(/deep water, the sky low, the sky high and the glint/)
  })
  it("samples the waves with gnoiseD alone: no second noise call for the normals", () => {
    const body = PROGRAM_DEFS.sea.body
    expect(body.match(/gnoiseD\(/g)).toHaveLength(1)
    expect(body).not.toMatch(/\bgnoise\(|\bfbm\(|\bfbmD\(/)
    // One constant-bound loop over the octaves; no time, no pow on the lobe (exp under a floor).
    expect(body.match(/for \(int i = 0; i < 6; i\+\+\)/g)).toHaveLength(1)
    expect(body).toMatch(/exp\(max\(-0\.5 \* \(dEl \* dEl \/ vEl \+ dAz \* dAz \/ vAz\), -40\.0\)\)/)
    expect(body).not.toMatch(/\bpow\(|uTime|iTime/)
  })
  it("reads every new uniform it needs from the shared head", () => {
    const src = fragmentSource("sea")
    for (const u of ["uSwell", "uGlint", "uShininess", "uHaze", "uSun", "uHorizon"]) expect(src, u).toContain(`uniform ${u === "uSun" ? "vec2" : "float"} ${u};`)
  })
})

describe("validating a sea", () => {
  it("takes exactly four colors and says which in one sentence", () => {
    expect(errorsOf(sea())).toEqual([])
    const msg = 'layers[0]: program "sea" takes 4 colors: deep water, the sky low, the sky high and the glint'
    expect(errorsOf(sea({ colors: COLORS.slice(0, 3) }))).toEqual([msg])
    expect(errorsOf(sea({ colors: [...COLORS, "white"] }))).toEqual([msg])
    // The shader's default ramp has four colors, so a bare sea is valid; other programs keep 2 to 5.
    expect(errorsOf({ type: "shader", program: "sea" })).toEqual([])
    expect(errorsOf({ type: "shader", program: "warp", colors: ["bg", "fg"] })).toEqual([])
  })
  it("refuses each new param out of its range", () => {
    for (const [k, bad, range] of [
      ["swell", 3.5, "0 to 3"],
      ["swell", -0.1, "0 to 3"],
      ["glint", 1.2, "0 to 1"],
      ["shininess", 10, "20 to 3000"],
      ["shininess", 5000, "20 to 3000"],
      ["haze", 2, "0 to 1"],
    ] as const)
      expect(errorsOf(sea({ [k]: bad })), `${k} ${bad}`).toEqual([`layers[0].${k}: must be ${range}`])
    expect(errorsOf(sea({ swell: "1" }))).toEqual(["layers[0].swell: must be a finite number"])
    for (const ok of [{ swell: 0 }, { swell: 3 }, { glint: 0 }, { shininess: 20 }, { shininess: 3000 }, { haze: 0 }, { haze: 1 }]) expect(errorsOf(sea(ok)), JSON.stringify(ok)).toEqual([])
  })
  it("fills the defaults, only for a sea, and keeps every other shader's hash", () => {
    expect(spec([sea()]).layers[0]).toMatchObject({ swell: 1, glint: 0.7, shininess: 400, haze: 0.5 })
    // The sea's params exist only under program sea: another program refuses
    // them and never gets them filled, so its scene keeps its hash
    // (gl-enablers.test.ts pins the bare shader).
    expect(spec([{ type: "shader" }]).layers[0]).not.toHaveProperty("swell")
    // Nor does its job carry them, so its bitmap's key stays as it was.
    for (const k of ["swell", "glint", "shininess", "haze"]) expect(job([{ type: "shader" }]), k).not.toHaveProperty(k)
    expect(job([sea()])).toMatchObject({ swell: 1, glint: 0.7, shininess: 400, haze: 0.5 })
    for (const k of ["swell", "glint", "shininess", "haze"]) expect(errorsOf({ type: "shader", [k]: 0.5 }).join(), k).toMatch(new RegExp(`layers\\[0\\]\\.${k}: .*sea`))
    // A sea that spells out its defaults is the sea that leaves them out.
    expect(specHash(minimal([sea({ swell: 1, glint: 0.7, shininess: 400, haze: 0.5 })]))).toBe(specHash(minimal([sea()])))
    for (const change of [{ swell: 0.5 }, { glint: 0 }, { shininess: 900 }, { haze: 0.2 }])
      expect(specHash(minimal([sea(change)])), JSON.stringify(change)).not.toBe(specHash(minimal([sea()])))
  })
  it("ties the band bound to the validator's highest horizon", () => {
    expect(HORIZON_MIN).toBe(0.3)
    expect(validateSpec(minimal([sea()], HORIZON_MIN)).errors).toEqual([])
    expect(validateSpec(minimal([sea()], HORIZON_MIN - 0.01)).errors).toEqual([`horizon: must be ${HORIZON_MIN} to 0.95`])
  })
})

describe("a sea's job", () => {
  const comp = composition(geo, 0.72, "right")
  it("starts at the horizon whatever top says, and keeps a top below it", () => {
    expect(job([sea()]).top).toBeCloseTo(comp.horizon, 6)
    expect(job([sea({ top: 0.2 })]).top).toBeCloseTo(comp.horizon, 6)
    expect(job([sea({ top: "bar" })]).top).toBeCloseTo(comp.horizon, 6)
    expect(job([sea({ top: 0.9 })]).top).toBeCloseTo(0.9 * comp.H, 6)
    expect(job([sea({ top: { at: "horizon", d: 0.05 } })]).top).toBeCloseTo(comp.horizon + 0.05 * comp.H, 6)
    // Another program's band is unchanged.
    expect(job([{ type: "shader", program: "warp" }]).top).toBe(0)
  })
  it("draws nothing when its bottom is above the horizon: the band is empty, not inverted", () => {
    const j = job([sea({ bottom: 0.5 })])
    expect(j.top).toBeGreaterThan(j.bottom)
  })
  it("carries the new params, the sun and the horizon, and draws again when one changes", () => {
    const j = job([{ type: "crescent", x: 0.8, y: 0.4 }, sea({ swell: 0.4, glint: 0.9, shininess: 800, haze: 0.2 })])
    expect(j).toMatchObject({ program: "sea", swell: 0.4, glint: 0.9, shininess: 800, haze: 0.2 })
    expect(j.sun).toEqual([0.8 * comp.W, 0.4 * comp.H])
    expect(j.horizon).toBeCloseTo(comp.horizon, 6)
    const base = jobKey(job([sea()]))
    for (const change of [{ swell: 0.4 }, { glint: 0.9 }, { shininess: 800 }, { haze: 0.2 }]) expect(jobKey(job([sea(change)])), JSON.stringify(change)).not.toBe(base)
  })
})

describe("what a sea costs", () => {
  const layer = (extra: object = {}) => spec([sea(extra)]).layers[0]!
  it("is charged at most the canvas below the highest horizon, fixed part included", () => {
    expect(shaderBand(layer())).toBeCloseTo(1 - HORIZON_MIN, 9)
    expect(shaderBand(layer({ top: "horizon" }))).toBeCloseTo(1 - HORIZON_MIN, 9)
    expect(shaderBand(layer({ bottom: 0.9 }))).toBeCloseTo(0.9 - HORIZON_MIN, 9)
    expect(shaderBand(layer({ bottom: 1.5 }))).toBeCloseTo(1 - HORIZON_MIN, 9)
    expect(shaderBand(layer({ top: 0.8 }))).toBeCloseTo(0.2, 9)
    expect(shaderBand(layer({ bottom: 0.2 }))).toBe(0)
    // Other programs keep the band they cover.
    expect(shaderBand(spec([{ type: "shader" }]).layers[0]!)).toBe(1)
    const l = layer({ octaves: 5 })
    expect(shaderEvals(l)).toBeCloseTo((8 + 3 * 5) * (1 - HORIZON_MIN), 9)
    expect(rasterCost([l]) - COST.base - 2 * COST.element).toBeCloseTo(COST.gl + COST.shaderEval * shaderEvals(l), 9)
  })
  it("at its most expensive stands alone with a sky and a sun, and doubles under a mirror", () => {
    const worst = sea({ octaves: 6, scale: 0.2, shininess: 3000 })
    expect(validateSpec(minimal([{ type: "sky" }, LOW_SUN, worst], HORIZON_MIN)).errors).toEqual([])
    expect(validateSpec(minimal([{ type: "sky" }, LOW_SUN, worst, { type: "water", mirror: 0.5 }], HORIZON_MIN)).raster).toBeGreaterThan(validateSpec(minimal([{ type: "sky" }, LOW_SUN, worst])).raster)
  })
  it("is listed for agents with its evaluations", () => {
    const listed = describeCatalog().programs.sea as { help: string; evals: object; params: readonly string[]; example: object }
    expect(listed).toMatchObject({ help: PROGRAM_HELP.sea, evals: PROGRAM_EVALS.sea, params: PROGRAM_PARAMS.sea })
    expect(validateSpec(minimal([listed.example])).errors).toEqual([])
    const shader = describeCatalog().primitives.find((p) => p.type === "shader")!
    for (const k of ["swell", "glint", "shininess", "haze"]) expect(shader.params[k]?.help, k).toMatch(/^sea: /)
  })
})

describe("a sea under its sun", () => {
  it("validates within the budget, needs WebGL, and lights the sea from its sun", () => {
    const scene = validateSpec({ version: 1, layers: [{ type: "sky" }, { type: "sun", x: "focus", y: { at: "horizon", d: -0.08 }, r: 90, halo: 0 }, { type: "shader", program: "sea" }] })
    expect(scene.errors).toEqual([])
    expect(usesGl(scene.spec!)).toBe(true)
    expect(scene.raster).toBeLessThanOrEqual(LIMITS.raster)
    const r = renderSpec(scene.spec!, dark, geo)
    expect(r.errors).toEqual([])
    const j = r.gl.jobs.find((x) => x.kind === "shader") as ShaderJob
    const comp = composition(geo, scene.spec!.horizon, "right")
    expect(j.program).toBe("sea")
    expect(j.sun[0]).toBeCloseTo(comp.focus.x, 6)
    expect(j.top).toBeCloseTo(comp.horizon, 6)
  })
})
