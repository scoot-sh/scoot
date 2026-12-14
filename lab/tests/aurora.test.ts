// The aurora program: what the validator (its colors, its blend, its own
// params, the bar band its cover and its hem must leave clear), the cost
// model and the job carry for it. Its pixels (the hem, the falloff, the
// cap, the folds and rays, the same bytes on every bake) need a browser:
// scripts/gl-determinism.cjs draws them, and scripts/raster-fuzz.cjs times
// it (the aurora cases).
import { describe, expect, it } from "vitest"
import { COST } from "../src/wallpaper/cost"
import { derivePalette } from "../src/wallpaper/palette"
import { composition, defaultGeometry, renderSpec } from "../src/wallpaper/render"
import { describeCatalog, LIMITS, rasterCost, sceneJsonSchema, specHash, usesGl, validateSpec } from "../src/wallpaper/spec"
import { jobKey, type ShaderJob } from "../src/wallpaper/gl/jobs"
import { shaderEvals, shaderRaster } from "../src/wallpaper/gl/prims"
import { AURORA, AURORA_SHAPE, auroraHighestHem, fragmentSource, PROGRAM_DEFS, PROGRAM_EVALS, PROGRAM_HELP, PROGRAM_PARAMS, PROGRAMS } from "../src/wallpaper/gl/programs"

const dark = derivePalette({ background: "#141615", foreground: "#f1efea", accent: "#fd8c60", polarity: "dark" })
const COLORS = ["green", "cyan", "magenta"]
const OWN = ["curtains", "hem", "fold", "height", "rays"] as const
// Clear of the bar: its cover from the bar's bottom faded in over the margin, its hem well below.
const CLEAR = { top: "bar", feather: 120, blend: "add" }
const aurora = (extra: object = {}) => ({ type: "shader", program: "aurora", colors: COLORS, ...CLEAR, ...extra })
const minimal = (layers: unknown[], extra: object = {}) => ({ version: 1, seed: 1, layers, ...extra })
const spec = (layers: unknown[], extra: object = {}) => {
  const v = validateSpec(minimal(layers, extra))
  if (!v.spec) throw new Error(v.errors.join("; "))
  return v.spec
}
const geo = defaultGeometry()
const comp = composition(geo, 0.72, "right")
const S = comp.H / 1080
// The bar band the keep-clear rules use: the bar's bottom plus the default margin (0.03 of the height).
const BAND = comp.barBottom + 0.03 * comp.H
const job = (layers: unknown[], extra: object = {}, size?: { w: number; h: number }) =>
  renderSpec(spec(layers, extra), dark, geo, size).gl.jobs.find((j) => j.kind === "shader") as ShaderJob
const errorsOf = (layer: object, extra: object = {}) => validateSpec(minimal([layer], extra)).errors

describe("the aurora program", () => {
  it("is a curated density program with help naming its three colors", () => {
    expect(PROGRAMS).toContain("aurora")
    expect(PROGRAM_DEFS.aurora.output).toBe("density")
    expect(PROGRAM_DEFS.aurora.derivatives).toBeUndefined()
    expect(fragmentSource("aurora", "add")).toMatch(/#define DENSITY/)
    expect(fragmentSource("aurora", "add")).toMatch(/#define ADDITIVE/)
    expect(fragmentSource("aurora")).not.toMatch(/fwidth/)
    expect(PROGRAM_HELP.aurora).toMatch(/hem, body and crown/)
    expect(PROGRAM_PARAMS.aurora).toEqual(["scale", ...OWN])
  })
  it("draws each curtain from one pass of 1D noise, capped, with constant loops and no time", () => {
    const body = PROGRAM_DEFS.aurora.body
    expect(body.match(/for \(int k = 0; k < 3; k\+\+\)/g)).toHaveLength(1)
    expect(body).not.toMatch(/uTime|iTime|\bfbm\(|\bfbmD\(/)
    // The cap: the light it adds never passes AURORA_SHAPE.cap of a color.
    expect(body).toMatch(new RegExp(`c = min\\(c, vec3\\(1\\.0\\)\\) \\* ${AURORA_SHAPE.cap.toFixed(1).replace(".", "\\.")};`))
    // Falling off by e every height above the hem, floored so no denormal reaches SwiftShader.
    expect(body).toMatch(/exp\(max\(-max\(d, 0\.0\) \/ hs, -40\.0\)\)/)
    // The geometry the validator bounds: the same stagger and swing.
    expect(body).toContain(`float swing = uFold * ${AURORA_SHAPE.swing.toFixed(1)} * s1;`)
    expect(body).toContain(`float stagger = ${AURORA_SHAPE.stagger.toFixed(1)} * s1;`)
    // No offsets from the domain-warping article, nor the clouds' or the mist's.
    expect(body).not.toMatch(/vec2\(8\.3, 2\.8\)|vec2\(5\.2, 1\.3\)|vec2\(1\.7, 9\.2\)|vec2\(3\.1, 7\.4\)|vec2\(6\.9, 4\.6\)|vec2\(2\.6, 5\.3\)|vec2\(7\.9, 0\.8\)/)
  })
  it("reads every uniform it needs from the shared head", () => {
    const src = fragmentSource("aurora")
    for (const u of ["uHem", "uFold", "uAuroraHeight", "uRays"]) expect(src, u).toContain(`uniform float ${u};`)
    expect(src).toContain("uniform int uCurtains;")
  })
})

describe("validating aurora", () => {
  it("takes exactly three colors and says which in one sentence", () => {
    expect(errorsOf(aurora())).toEqual([])
    const msg = 'layers[0]: program "aurora" takes 3 colors: hem, body and crown'
    expect(errorsOf(aurora({ colors: COLORS.slice(0, 2) }))).toEqual([msg])
    expect(errorsOf(aurora({ colors: [...COLORS, "white"] }))).toEqual([msg])
  })
  it("adds light: a normal blend is refused with the fix", () => {
    expect(errorsOf(aurora({ blend: "normal" }))).toEqual(['layers[0]: program "aurora" adds light: set blend to "add"'])
    const { blend: _, ...noBlend } = aurora()
    expect(errorsOf(noBlend)).toEqual(['layers[0]: program "aurora" adds light: set blend to "add"'])
  })
  it("refuses each own param out of its range", () => {
    for (const [k, bad, range] of [
      ["curtains", 0, "1 to 3"],
      ["curtains", 4, "1 to 3"],
      ["fold", -0.1, "0 to 1"],
      ["fold", 1.1, "0 to 1"],
      ["height", 19, "20 to 600"],
      ["height", 601, "20 to 600"],
      ["rays", 1.5, "0 to 1"],
    ] as const)
      expect(errorsOf(aurora({ [k]: bad })), `${k} ${bad}`).toEqual([`layers[0].${k}: must be ${range}`])
    expect(errorsOf(aurora({ curtains: 1.5 })).join()).toMatch(/curtains/)
    for (const ok of [{ curtains: 1 }, { curtains: 3 }, { fold: 0 }, { fold: 1 }, { height: 20 }, { height: 600 }, { rays: 0 }, { rays: 1 }, { hem: 0.6 }])
      expect(errorsOf(aurora(ok)), JSON.stringify(ok)).toEqual([])
  })
  it("fills the defaults only for aurora, and keeps every other shader's hash and job", () => {
    expect(spec([aurora()]).layers[0]).toMatchObject({ curtains: AURORA.curtains, hem: AURORA.hem, fold: AURORA.fold, height: AURORA.height, rays: AURORA.rays })
    const others = [
      { type: "shader" },
      { type: "shader", program: "sea", colors: ["ground", "horizon", "sky-mid", "sun"] },
      { type: "shader", program: "clouds", colors: ["ground", "sky-mid", "glow", "sun"], top: "bar", feather: 120 },
      { type: "shader", program: "mist", colors: ["far", "haze", "glow"], top: "bar", feather: 120 },
    ]
    for (const other of others) {
      const l = spec([other]).layers[0]!
      const j = job([other])
      for (const k of OWN) {
        expect(l, k).not.toHaveProperty(k)
        expect(j, k).not.toHaveProperty(k)
      }
    }
    for (const k of OWN) expect(errorsOf({ type: "shader", [k]: k === "hem" ? 0.5 : 1 }).join(), k).toMatch(new RegExp(`layers\\[0\\]\\.${k}: .*aurora`))
    expect(specHash(minimal([aurora({ ...AURORA })]))).toBe(specHash(minimal([aurora()])))
    for (const change of [{ curtains: 3 }, { hem: 0.6 }, { fold: 0.9 }, { height: 300 }, { rays: 0 }])
      expect(specHash(minimal([aurora(change)])), JSON.stringify(change)).not.toBe(specHash(minimal([aurora()])))
  })
  it("publishes the aurora-only params in the schema, absent for every other program", () => {
    const text = JSON.stringify(sceneJsonSchema())
    expect(text).toContain('"aurora"')
    for (const k of OWN) expect(text, k).toMatch(new RegExp(`"${k}":\\{[^}]*"description":"aurora: [^"]*\\(only when program is aurora\\)"`))
    expect(text).toMatch(/"else":\{"properties":\{"curtains":false,"hem":false,"fold":false,"height":false,"rays":false\}\}/)
  })
})

describe("the aurora's hem stays below the bar band", () => {
  const hemMsg = /layers\[0\]: the aurora's hem reaches up to y -?\d+, into the bar band.*keepClear\.bar to false/
  it("bounds the highest hem: hem, less the curtains' stagger, less the fold's whole swing", () => {
    expect(auroraHighestHem(500, 1, 0, 1080)).toBe(500)
    expect(auroraHighestHem(500, 3, 0, 1080)).toBe(500 - 2 * AURORA_SHAPE.stagger)
    expect(auroraHighestHem(500, 1, 1, 1080)).toBe(500 - AURORA_SHAPE.swing)
    expect(auroraHighestHem(1000, 3, 0.5, 2160)).toBe(1000 - 2 * (2 * AURORA_SHAPE.stagger + 0.5 * AURORA_SHAPE.swing))
  })
  // Every cell: hem placement (just under the band at its highest, just into it) x fold x curtains x margin.
  it("refuses a hem whose highest point reaches the band and passes one just under it, in every cell", () => {
    for (const margin of [0, 0.03, 0.1]) {
      const band = comp.barBottom + margin * comp.H
      for (const curtains of [1, 2, 3])
        for (const fold of [0, 0.5, 1]) {
          const lift = ((curtains - 1) * AURORA_SHAPE.stagger + fold * AURORA_SHAPE.swing) * S
          const scene = { keepClear: { bar: true, margin } }
          const label = JSON.stringify({ margin, curtains, fold })
          // A hem whose highest point sits 2 px under the band: passes.
          const under = (band + lift + 2) / comp.H
          expect(errorsOf(aurora({ hem: under, curtains, fold, top: "bar", feather: Math.ceil(band - comp.barBottom) + 1 }), scene), `under ${label}`).toEqual([])
          // 2 px into it: refused.
          const into = (band + lift - 2) / comp.H
          expect(errorsOf(aurora({ hem: into, curtains, fold, top: "bar", feather: Math.ceil(band - comp.barBottom) + 1 }), scene).join(), `into ${label}`).toMatch(hemMsg)
        }
    }
  })
  it("covers its cover too, as clouds and mist: a top above the bar is refused", () => {
    expect(errorsOf(aurora({ top: 0, feather: 0 })).join()).toMatch(/layers\[0\]: the aurora layer starts at y 0, inside the bar band/)
    expect(errorsOf(aurora({ top: "bar", feather: 0 })).join()).toMatch(/the aurora layer is not fully faded in/)
  })
  it("is waived as every keep-clear rule is: keepClear.bar false, or a faint layer", () => {
    const high = aurora({ hem: 0.05, top: 0, feather: 0 })
    expect(errorsOf(high, { keepClear: { bar: false } })).toEqual([])
    expect(errorsOf({ ...high, opacity: 0.4 })).toEqual([])
    expect(errorsOf({ ...high, opacity: 0.5 }).join()).toMatch(hemMsg)
  })
  it("names the fix: the lowest hem that clears it, or less fold or fewer curtains", () => {
    const msg = errorsOf(aurora({ hem: 0.1, curtains: 3, fold: 1 })).join()
    const lift = (2 * AURORA_SHAPE.stagger + AURORA_SHAPE.swing) * S
    expect(msg).toContain(`a hem below y ${Math.ceil(BAND + lift)}`)
    expect(msg).toMatch(/less fold or fewer curtains/)
  })
})

describe("an aurora job", () => {
  it("carries its hem in design px and its own params, and draws again when one changes", () => {
    const j = job([aurora({ hem: 0.5, curtains: 3, fold: 0.9, height: 300, rays: 0.2 })])
    expect(j).toMatchObject({ program: "aurora", blend: "add", curtains: 3, fold: 0.9, height: 300, rays: 0.2 })
    expect(j.hem).toBeCloseTo(0.5 * comp.H, 6)
    expect(job([aurora()]).hem).toBeCloseTo(comp.horizon - 0.2 * comp.H, 6)
    const base = jobKey(job([aurora()]))
    for (const change of [{ curtains: 3 }, { hem: 0.5 }, { fold: 0.9 }, { height: 300 }, { rays: 0.2 }]) expect(jobKey(job([aurora(change)])), JSON.stringify(change)).not.toBe(base)
  })
  it("draws at half size with resolution 0.5", () => {
    const j = job([aurora({ resolution: 0.5 })], {}, { w: 1920, h: 1080 })
    expect([j.w, j.h]).toEqual([960, 540])
  })
})

describe("what aurora costs", () => {
  const layer = (extra: object = {}) => spec([aurora(extra)]).layers[0]!
  it("is charged per curtain over its band, fixed part included", () => {
    const e = PROGRAM_EVALS.aurora
    expect(e.banded).toBe(true)
    expect(e.perCurtain).toBeGreaterThan(0)
    const l = layer({ curtains: 3, top: 0.2, bottom: 0.7, feather: 60, hem: 0.6 })
    expect(shaderEvals(l)).toBeCloseTo((e.fixed + e.perCurtain! * 3) * 0.5, 9)
    expect(shaderEvals(layer({ curtains: 1, top: 0.2, bottom: 0.7, feather: 60, hem: 0.6 }))).toBeLessThan(shaderEvals(l))
    expect(rasterCost([l]) - COST.base - 2 * COST.element).toBeCloseTo(COST.gl + COST.add + COST.shaderEval * shaderEvals(l), 9)
  })
  it("costs a quarter of its draw at resolution 0.5", () => {
    const full = shaderRaster(layer({ curtains: 3 })) - COST.gl - COST.add
    expect(shaderRaster(layer({ curtains: 3, resolution: 0.5 })) - COST.gl - COST.add).toBeCloseTo(full / 4, 9)
  })
  it("at its most expensive, full size over the whole canvas, still fits beside a sky and stars", () => {
    const worst = aurora({ curtains: 3, top: 0, feather: 0, bottom: 1, hem: 1 })
    const v = validateSpec(minimal([{ type: "sky" }, { type: "stars" }, worst], { keepClear: { bar: false } }))
    expect(v.errors).toEqual([])
    expect(v.raster).toBeLessThanOrEqual(LIMITS.raster)
  })
  it("is listed for agents with its evaluations and an example that validates", () => {
    const listed = describeCatalog().programs.aurora as { help: string; evals: object; params: readonly string[]; example: Record<string, unknown> }
    expect(listed).toMatchObject({ help: PROGRAM_HELP.aurora, evals: PROGRAM_EVALS.aurora, params: PROGRAM_PARAMS.aurora })
    expect(validateSpec(minimal([listed.example])).errors).toEqual([])
    expect(listed.example.blend).toBe("add")
    const shader = describeCatalog().primitives.find((p) => p.type === "shader")!
    for (const k of OWN) expect(shader.params[k]?.help, k).toMatch(/^aurora: /)
  })
})

describe("an aurora over a dark range", () => {
  it("validates within the budget, needs WebGL, adds its curtains' light, and keeps the hem clear of the bar", () => {
    const scene = validateSpec({
      version: 1,
      layers: [
        { type: "sky" },
        { type: "shader", program: "aurora", colors: ["green", "green", "blue"], blend: "add", top: "bar", feather: 120, bottom: "horizon", hem: { at: "horizon", d: -0.15 }, curtains: 2, fold: 0.6 },
        { type: "ridges", count: 2 },
      ],
    })
    expect(scene.errors).toEqual([])
    expect(usesGl(scene.spec!)).toBe(true)
    expect(scene.raster).toBeLessThanOrEqual(LIMITS.raster)
    const r = renderSpec(scene.spec!, dark, geo, { w: 1920, h: 1080 })
    expect(r.errors).toEqual([])
    const j = r.gl.jobs.find((x) => x.kind === "shader" && x.program === "aurora") as ShaderJob
    const c = composition(geo, scene.spec!.horizon, "right")
    expect(j.blend).toBe("add")
    expect(j.top).toBeGreaterThanOrEqual(c.barBottom)
    expect(auroraHighestHem(j.hem!, j.curtains!, j.fold!, c.H)).toBeGreaterThanOrEqual(c.barBottom + 0.03 * c.H)
  })
})
