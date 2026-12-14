// The nebula program: what the validator (its colors, its blend, its own
// params, the bar band its cover and its moon must leave clear), the cost model and the
// job carry for it. Its pixels (the void, the glow's cut and stretch, the
// dust's color, the stars' light at every size, the moon's phase and top,
// the same bytes on every bake) need a browser: scripts/gl-determinism.cjs
// draws them, and scripts/raster-fuzz.cjs times it (the nebula cases).
import { describe, expect, it } from "vitest"
import { CANVAS, COST } from "../src/wallpaper/cost"
import { derivePalette } from "../src/wallpaper/palette"
import { composition, defaultGeometry, renderSpec } from "../src/wallpaper/render"
import { describeCatalog, LIMITS, sceneJsonSchema, specHash, usesGl, validateSpec } from "../src/wallpaper/spec"
import { jobKey, type ShaderJob } from "../src/wallpaper/gl/jobs"
import { nebulaShare, shaderEvals } from "../src/wallpaper/gl/prims"
import { fragmentSource, NEBULA, NEBULA_SHAPE, nebulaMoonReach, nebulaMoonTop, nebulaRadius, PROGRAM_DEFS, PROGRAM_EVALS, PROGRAM_HELP, PROGRAM_PARAMS, PROGRAMS } from "../src/wallpaper/gl/programs"

const dark = derivePalette({ background: "#141615", foreground: "#f1efea", accent: "#fd8c60", polarity: "dark" })
const COLORS = ["black", "ground", "magenta", "blue", "white"]
const OWN = ["reach", "dust", "stars", "starSize", "bright", "moon", "moonX", "moonY", "phase", "maria"] as const
// A nebula is soft, as clouds are: it starts below the bar and fades in by the band's bottom (softInBar).
const nebula = (extra: object = {}) => ({ type: "shader", program: "nebula", colors: COLORS, top: "bar", feather: 120, ...extra })
const minimal = (layers: unknown[], extra: object = {}) => ({ version: 1, seed: 1, layers, ...extra })
const spec = (layers: unknown[], extra: object = {}) => {
  const v = validateSpec(minimal(layers, extra))
  if (!v.spec) throw new Error(v.errors.join("; "))
  return v.spec
}
const geo = defaultGeometry()
const comp = composition(geo, 0.72, "right")
const S = comp.H / 1080
const BAND = comp.barBottom + 0.03 * comp.H
const job = (layers: unknown[], extra: object = {}, size?: { w: number; h: number }) =>
  renderSpec(spec(layers, extra), dark, geo, size).gl.jobs.find((j) => j.kind === "shader") as ShaderJob
const errorsOf = (layer: object, extra: object = {}) => validateSpec(minimal([layer], extra)).errors

describe("the nebula program", () => {
  it("is a curated color program with help naming its five colors", () => {
    expect(PROGRAMS).toContain("nebula")
    expect(PROGRAM_DEFS.nebula.output).toBe("color")
    expect(PROGRAM_DEFS.nebula.derivatives).toBeUndefined()
    expect(fragmentSource("nebula")).not.toMatch(/#define DENSITY|fwidth/)
    expect(PROGRAM_HELP.nebula).toMatch(/void \(the sky\), dust, two emission colors and the stars and moon/)
    expect(PROGRAM_PARAMS.nebula).toEqual(["x", "y", "reach", "scale", "warp", "octaves", "angle", "stretch", "dust", "stars", "starSize", "bright", "moon", "moonX", "moonY", "phase", "maria"])
  })
  it("keeps the geometry the cost model and the validator use, with constant loops, no time and none of IQ's offsets", () => {
    const body = PROGRAM_DEFS.nebula.body
    expect(body).not.toMatch(/uTime|iTime/)
    for (const loop of body.match(/for \(int [a-z] = [^;]+; [a-z] < [^;]+;/g) ?? []) expect(loop).toMatch(/< \d+;$/)
    // The glow's cut: glowR plus shift times warp, in the field's turned units.
    expect(body).toContain(`float far = ${NEBULA_SHAPE.glowR.toFixed(1)} + ${NEBULA_SHAPE.shift.toFixed(1)} * uWarp;`)
    expect(body).toContain("vec2 d = uRot * (p - uNebula) / R;")
    // The shift's bound: 0.565 per axis on a clamped q is under 0.8 in all.
    expect(0.565 * Math.SQRT2).toBeLessThanOrEqual(NEBULA_SHAPE.shift)
    // The three grids of star cells and their keep, as NEBULA_SHAPE says.
    NEBULA_SHAPE.cells.forEach((c, g) => expect(body).toMatch(new RegExp(`starGrid\\(p, ${c.toFixed(1)}, ${g ? `${NEBULA_SHAPE.keep[g]} \\* ` : ""}uStars,`)))
    // The halo: out to one radius past the limb (twice the radius from the center).
    expect(body).toContain(`r < ${(1 + NEBULA_SHAPE.halo).toFixed(1)}`)
    // No offsets from the domain-warping article (q's 0 and (5.2, 1.3), r's (1.7, 9.2) and (8.3, 2.8)).
    expect(body).not.toMatch(/vec2\(5\.2, 1\.3\)|vec2\(1\.7, 9\.2\)|vec2\(8\.3, 2\.8\)|4\.0 \* q/)
  })
  it("sizes its star cells so no star's light reaches half a cell, at any size and resolution", () => {
    // The widest a star reaches (shader: reach), at starSize 1.5 and resolution 0.25 (half a bitmap px is 2 design px).
    const sigMax = 1.3 * 1.5
    const hp = 2
    const gauss = 5 * sigMax + 1.5 * hp
    const arm = 3 * Math.sqrt(sigMax * sigMax + (hp * hp) / 3) + 2
    expect(gauss).toBeLessThan(NEBULA_SHAPE.cells[0]! / 2)
    expect(gauss).toBeLessThan(NEBULA_SHAPE.cells[1]! / 2)
    expect(6.5 * arm).toBeLessThan(NEBULA_SHAPE.cells[2]! / 2)
  })
  it("reads every uniform it needs from the shared head", () => {
    const src = fragmentSource("nebula")
    for (const u of ["uReach", "uDust", "uStars", "uStarSize", "uBright", "uMoon", "uPhase", "uMaria"]) expect(src, u).toContain(`uniform float ${u};`)
    for (const u of ["uNebula", "uMoonAt"]) expect(src, u).toContain(`uniform vec2 ${u};`)
  })
})

describe("validating nebula", () => {
  it("takes exactly five colors and says which in one sentence", () => {
    expect(errorsOf(nebula())).toEqual([])
    const msg = 'layers[0]: program "nebula" takes 5 colors: void, dust, the two emissions and the stars'
    expect(errorsOf(nebula({ colors: COLORS.slice(0, 4) }))).toEqual([msg])
  })
  it("paints a whole sky: an add blend is refused with the fix", () => {
    expect(errorsOf(nebula({ blend: "add", octaves: 2 }))).toEqual(['layers[0]: program "nebula" paints a whole sky: leave blend "normal"'])
  })
  it("refuses each own param out of its range", () => {
    for (const [k, bad, range] of [
      ["reach", -1, "0 to 900"],
      ["reach", 901, "0 to 900"],
      ["dust", 1.1, "0 to 1"],
      ["stars", -0.1, "0 to 1"],
      ["starSize", 0.2, "0.3 to 1.5"],
      ["starSize", 1.6, "0.3 to 1.5"],
      ["bright", 0.6, "0 to 0.5"],
      ["moon", 161, "0 to 160"],
      ["phase", 1.1, "0 to 1"],
      ["maria", -0.1, "0 to 1"],
    ] as const)
      expect(errorsOf(nebula({ [k]: bad })), `${k} ${bad}`).toEqual([`layers[0].${k}: must be ${range}`])
  })
  it("fills the defaults only for nebula (its center at 0.35), and keeps every other shader's hash and job", () => {
    expect(spec([nebula()]).layers[0]).toMatchObject({ x: "focus", y: 0.35, ...NEBULA, moonX: "focus", moonY: 0.3 })
    // The grooves disc keeps its own default center.
    expect(spec([{ type: "shader", program: "grooves", colors: ["sun", "sun-low", "far"] }]).layers[0]).toMatchObject({ x: "focus", y: { at: "horizon", d: -0.1 } })
    const others = [
      { type: "shader" },
      { type: "shader", program: "sea", colors: ["ground", "horizon", "sky-mid", "sun"] },
      { type: "shader", program: "aurora", colors: ["green", "cyan", "magenta"], blend: "add", top: "bar", feather: 120 },
    ]
    for (const other of others) {
      const l = spec([other]).layers[0]!
      const j = job([other])
      for (const k of OWN) expect(l, k).not.toHaveProperty(k)
      for (const k of ["center", "reach", "dust", "stars", "starSize", "bright", "moonAt", "moon", "phase", "maria"]) expect(j, k).not.toHaveProperty(k)
    }
    for (const k of OWN) expect(errorsOf({ type: "shader", [k]: k === "moonX" || k === "moonY" ? 0.5 : 0.5 }).join(), k).toMatch(new RegExp(`layers\\[0\\]\\.${k}: .*nebula`))
    expect(specHash(minimal([nebula({ ...NEBULA })]))).toBe(specHash(minimal([nebula()])))
    for (const change of [{ reach: 100 }, { dust: 0 }, { stars: 1 }, { starSize: 1 }, { bright: 0.3 }, { moon: 30 }, { phase: 0.6 }, { maria: 0.1 }, { y: 0.5 }])
      expect(specHash(minimal([nebula(change)])), JSON.stringify(change)).not.toBe(specHash(minimal([nebula()])))
  })
  it("publishes the nebula-only params in the schema, absent for every other program", () => {
    const text = JSON.stringify(sceneJsonSchema())
    for (const k of OWN) expect(text, k).toMatch(new RegExp(`"${k}":\\{[^}]*"description":"nebula: [^"]*\\(only when program is nebula\\)"`))
  })
})

describe("a nebula's stars and glow stay out of the bar band", () => {
  it("is held to the soft layers' cover rule: a top at the bar's bottom, faded in by the band's bottom", () => {
    expect(errorsOf(nebula())).toEqual([])
    // Stars and a glow under the bar, with bright crosses: the cover rule refuses it.
    const under = { type: "shader", program: "nebula", colors: COLORS, y: 0.03, reach: 150, stars: 0.6 }
    expect(errorsOf(under).join()).toMatch(/layers\[0\]: the nebula layer starts at y 0, inside the bar band .*set top to "bar" with a feather of at least \d+/)
    expect(errorsOf(nebula({ feather: 10 })).join()).toMatch(/the nebula layer is not fully faded in until y \d+, inside the bar band/)
    expect(errorsOf(under, { keepClear: { bar: false } })).toEqual([])
  })
})

describe("the nebula's moon and its halo stay below the bar band", () => {
  const moonMsg = /layers\[0\]: the nebula's moon and its halo reach up to y -?\d+, into the bar band.*keepClear\.bar to false/
  it("bounds the moon's disc (moonY less its radius) and its light (less twice it, the halo's reach) at 1080p", () => {
    expect(nebulaMoonTop(300, 40, 1080)).toBe(260)
    expect(nebulaMoonTop(600, 40, 2160)).toBe(520)
    expect(nebulaMoonReach(300, 40, 1080)).toBe(220)
    expect(nebulaMoonReach(600, 40, 2160)).toBe(440)
  })
  it("refuses a moon whose disc clears the band but whose halo reaches it", () => {
    const moonY = (BAND + 40 * S + 10) / comp.H
    expect(nebulaMoonTop(moonY * comp.H, 40, comp.H)).toBeGreaterThan(BAND)
    expect(errorsOf(nebula({ moon: 40, moonY })).join()).toMatch(moonMsg)
  })
  it("refuses a moon whose halo reaches the band and passes one just under it, for every margin and size", () => {
    for (const margin of [0, 0.03, 0.1])
      for (const moon of [10, 60, 160]) {
        const band = comp.barBottom + margin * comp.H
        const scene = { keepClear: { bar: true, margin } }
        const label = JSON.stringify({ margin, moon })
        expect(errorsOf(nebula({ moon, moonY: (band + 2 * moon * S + 2) / comp.H }), scene), `under ${label}`).toEqual([])
        expect(errorsOf(nebula({ moon, moonY: (band + 2 * moon * S - 2) / comp.H }), scene).join(), `into ${label}`).toMatch(moonMsg)
      }
  })
  it("ignores no moon, a moon outside the layer's band, and one off the canvas", () => {
    expect(errorsOf(nebula({ moon: 0, moonY: 0 }))).toEqual([])
    expect(errorsOf(nebula({ moon: 40, moonY: 0.05, top: 0.3 }))).toEqual([])
    expect(errorsOf(nebula({ moon: 40, moonY: 0.05, moonX: -0.1 }))).toEqual([])
    expect(errorsOf(nebula({ moon: 40, moonY: 0.05, moonX: 1.1 }))).toEqual([])
    // Off the canvas by its disc but not its halo: still refused.
    expect(errorsOf(nebula({ moon: 40, moonY: 0.05, moonX: -60 / comp.W })).join()).toMatch(moonMsg)
  })
  it("is waived as every keep-clear rule is: keepClear.bar false, or a faint layer", () => {
    const high = nebula({ moon: 40, moonY: 0.05 })
    expect(errorsOf(high).join()).toMatch(moonMsg)
    expect(errorsOf(high, { keepClear: { bar: false } })).toEqual([])
    expect(errorsOf({ ...high, opacity: 0.4 })).toEqual([])
  })
  it("names the fix: the lowest moonY that clears it, halo and all, or a smaller moon", () => {
    const msg = errorsOf(nebula({ moon: 40, moonY: 0.05 })).join()
    expect(msg).toContain(`set moonY below y ${Math.ceil(BAND + 2 * 40 * S)}`)
    expect(msg).toMatch(/or a smaller moon/)
  })
})

describe("a nebula job", () => {
  it("carries its center and moon in design px and its own params, and draws again when one changes", () => {
    const j = job([nebula({ x: 0.25, y: 0.4, reach: 200, moon: 30, moonX: 0.8, moonY: 0.3, phase: 0.2 })])
    expect(j).toMatchObject({ program: "nebula", blend: "normal", reach: 200, moon: 30, phase: 0.2, dust: NEBULA.dust, stars: NEBULA.stars })
    expect(j.center![0]).toBeCloseTo(0.25 * comp.W, 6)
    expect(j.center![1]).toBeCloseTo(0.4 * comp.H, 6)
    expect(j.moonAt![0]).toBeCloseTo(0.8 * comp.W, 6)
    expect(j.moonAt![1]).toBeCloseTo(0.3 * comp.H, 6)
    const base = jobKey(job([nebula()]))
    for (const change of [{ reach: 100 }, { dust: 0 }, { stars: 1 }, { starSize: 1 }, { bright: 0.3 }, { moon: 30 }, { phase: 0.6 }, { maria: 0.1 }, { x: 0.2 }, { moonX: 0.2, moon: 20 }])
      expect(jobKey(job([nebula(change)])), JSON.stringify(change)).not.toBe(base)
  })
})

describe("what nebula costs", () => {
  const layer = (extra: object = {}) => spec([nebula(extra)]).layers[0]!
  const e = PROGRAM_EVALS.nebula
  it("bounds its glow's box: glowR plus shift times warp reaches, longer along a stretch, nothing with reach 0", () => {
    expect(nebulaRadius(200, 0, 1, 1080)).toBeCloseTo(NEBULA_SHAPE.glowR * 200, 9)
    expect(nebulaRadius(200, 1, 1, 1080)).toBeCloseTo((NEBULA_SHAPE.glowR + NEBULA_SHAPE.shift) * 200, 9)
    expect(nebulaRadius(200, 1, 4, 1080)).toBeCloseTo(2 * (NEBULA_SHAPE.glowR + NEBULA_SHAPE.shift) * 200, 9)
    expect(nebulaRadius(200, 1, 0.25, 1080)).toBeCloseTo(nebulaRadius(200, 1, 4, 1080), 9)
    expect(nebulaRadius(0, 1, 1, 1080)).toBe(0)
    expect(nebulaShare(layer({ reach: 0 }))).toBe(0)
    const r = nebulaRadius(100, 0.8, 1, 1080)
    expect(nebulaShare(layer({ reach: 100 }))).toBeCloseTo(((2 * r) / CANVAS.w) * ((2 * r) / CANVAS.h), 9)
  })
  it("charges its stars and moon over the band and its glow over the glow's box", () => {
    const none = layer({ reach: 0, stars: 0, moon: 0 })
    expect(shaderEvals(none)).toBeCloseTo(e.fixed, 9)
    expect(shaderEvals(layer({ reach: 0, stars: 1, starSize: 1, moon: 0 }))).toBeCloseTo(e.fixed + e.stars! + e.perStarSize!, 9)
    expect(shaderEvals(layer({ reach: 0, stars: 0, moon: 20 }))).toBeCloseTo(e.fixed + e.moon!, 9)
    const glow = layer({ reach: 100, stars: 0, moon: 0, octaves: 3 })
    expect(shaderEvals(glow)).toBeCloseTo(e.fixed + (e.glow! + 3 * e.perOctave) * nebulaShare(glow), 9)
    // A band halves the stars, and the glow's box no taller than it.
    expect(shaderEvals(layer({ reach: 0, stars: 1, moon: 0, top: 0.25, bottom: 0.75 }))).toBeCloseTo((e.fixed + e.stars! + e.perStarSize! * NEBULA.starSize) * 0.5, 9)
  })
  it("fits each of its three parts at their worst beside a sky, and refuses all three at once", () => {
    for (const worst of [nebula({ octaves: 6, reach: 900, warp: 2, stars: 0, moon: 160, moonY: 0.6 }), nebula({ reach: 0, stars: 1, starSize: 1.5, bright: 0.5, moon: 160, moonY: 0.6 })]) {
      const v = validateSpec(minimal([{ type: "sky" }, worst]))
      expect(v.errors, JSON.stringify(worst)).toEqual([])
      expect(v.raster).toBeLessThanOrEqual(LIMITS.raster)
    }
    expect(validateSpec(minimal([{ type: "sky" }, nebula({ octaves: 6, reach: 900, warp: 2, stars: 1, starSize: 1.5, moon: 160, moonY: 0.6 })])).errors.join()).toMatch(/too slow to rasterize/)
  })
  it("is listed for agents with its evaluations and an example that validates, under the bar and beside a subject", () => {
    const listed = describeCatalog().programs.nebula as { help: string; evals: object; params: readonly string[]; example: Record<string, unknown> }
    expect(listed).toMatchObject({ help: PROGRAM_HELP.nebula, evals: PROGRAM_EVALS.nebula, params: PROGRAM_PARAMS.nebula })
    expect(validateSpec(minimal([listed.example])).errors).toEqual([])
    expect(listed.example).toMatchObject({ top: "bar" })
    const withPeak = validateSpec(minimal([{ type: "sky" }, listed.example, { type: "peak", x: "focus", top: 0.56, base: "horizon", width: 620 }, { type: "ridges", count: 2 }]))
    expect(withPeak.errors).toEqual([])
    expect(withPeak.raster).toBeLessThanOrEqual(LIMITS.raster)
    const shader = describeCatalog().primitives.find((p) => p.type === "shader")!
    for (const k of OWN) expect(shader.params[k]?.help, k).toMatch(/^nebula: /)
    expect(shader.params.x?.help).toMatch(/nebula: the glow's center/)
    expect(COST.shaderEval).toBeGreaterThan(0)
  })
})

describe("a nebula with a moon", () => {
  it("validates within the budget, needs WebGL, and keeps the moon and its halo clear of the bar", () => {
    const scene = validateSpec({
      version: 1,
      layers: [
        { type: "shader", program: "nebula", colors: ["sky-top", "ground", "magenta", "blue", "paper"], top: "bar", feather: 90, bottom: "horizon", x: 0.3, y: 0.4, reach: 150, moon: 40 },
        { type: "ridges", count: 2 },
      ],
    })
    expect(scene.errors).toEqual([])
    expect(usesGl(scene.spec!)).toBe(true)
    expect(scene.raster).toBeLessThanOrEqual(LIMITS.raster)
    const r = renderSpec(scene.spec!, dark, geo, { w: 1920, h: 1080 })
    expect(r.errors).toEqual([])
    const j = r.gl.jobs.find((x) => x.kind === "shader" && x.program === "nebula") as ShaderJob
    const c = composition(geo, scene.spec!.horizon, "right")
    expect(j.moon).toBeGreaterThan(0)
    expect(nebulaMoonReach(j.moonAt![1], j.moon!, c.H)).toBeGreaterThanOrEqual(c.barBottom + 0.03 * c.H)
    expect(j.reach).toBeGreaterThan(0)
  })
})
