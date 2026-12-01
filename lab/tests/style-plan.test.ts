// Planning a style chain (chain/plan.ts), the registry's checks on a stage
// definition, the job the renderer resolves (chain/job.ts), and the chain in
// the schema and the catalog. The browser half (the passes drawn on
// SwiftShader) is scripts/style-check.cjs.
import { afterAll, beforeAll, describe, expect, it } from "vitest"
import { PASS_TAPS, peakTargetPixels, planChain, planCost } from "../src/wallpaper/chain/plan"
import { styleRaster } from "../src/wallpaper/chain/validate"
import { allStages, registerStage } from "../src/wallpaper/chain/registry"
import { declaredUniforms, globalNames } from "../src/wallpaper/chain/glsl"
import { stageSeed } from "../src/wallpaper/chain/job"
import { SHIPPED_STAGES } from "../src/wallpaper/chain/stages/index"
import { COST, describeCatalog, sceneJsonSchema, validateSpec } from "../src/wallpaper/spec"
import { renderSpec, defaultGeometry, composition } from "../src/wallpaper/render"
import { derivePalette } from "../src/wallpaper/palette"
import { FIXTURE_STAGES, invert, registerFixtureStages } from "./chain/fixture-stages"

let off: () => void
beforeAll(() => (off = registerFixtureStages()))
afterAll(() => off())

const st = (type: string, params: Record<string, unknown> = {}) => {
  const def = allStages().find((d) => d.type === type)!
  return { type, params: { ...Object.fromEntries(Object.entries(def.params).map(([k, d]) => [k, d.default])), ...params } }
}

describe("merging", () => {
  it("runs consecutive point-wise stages in one pass", () => {
    const plan = planChain([st("tint"), st("invert"), st("speckle")])
    expect(plan.passes).toHaveLength(1)
    const [p] = plan.passes
    expect(p!.slots).toEqual([
      { prefix: "s0_", stage: 0 },
      { prefix: "s1_", stage: 1 },
      { prefix: "s2_", stage: 2 },
    ])
    expect(p!.inputs).toEqual([["uSrc", 0]])
    // Its read, its draw and writes, and the speckle's hash.
    expect(p!.taps).toBe(1 + PASS_TAPS + 0 + 0 + 1)
    // Each stage's names carry its own prefix, in order.
    const f = p!.fragment
    expect(f.indexOf("s0_apply(c")).toBeLessThan(f.indexOf("s1_apply(c"))
    expect(f.indexOf("s1_apply(c")).toBeLessThan(f.indexOf("s2_apply(c"))
    expect(f).not.toContain("$")
  })
  it("gives each convolution pass its own pass, and merges point-wise stages after it into its last", () => {
    const plan = planChain([st("invert"), st("boxblur", { radius: 2 }), st("posterize"), st("speckle")])
    expect(plan.passes.map((p) => p.slots.map((s) => s.stage))).toEqual([[0], [1], [1, 2, 3]])
    expect(plan.passes.map((p) => p.out)).toEqual([1, 2, 3])
    expect(plan.out).toBe(3)
    // The blur reads the inverted image, its second pass the first, and both see the stage's input.
    expect(plan.passes[1]!.inputs).toEqual([
      ["s0_src", 1],
      ["s0_in", 1],
    ])
    expect(plan.passes[2]!.inputs).toEqual([
      ["s0_src", 2],
      ["s0_in", 1],
    ])
    expect(plan.passes[2]!.taps).toBe(5 + PASS_TAPS + 1 + 0 + 1)
    expect(plan.passes[2]!.fragment).toContain("s1_apply(c")
    expect(plan.passes[2]!.fragment).toContain("s2_apply(c")
    // The first pass is not the last: it writes its result straight out.
    expect(plan.passes[1]!.fragment).toContain("outColor = o;")
  })
  it("plans scales and reads of earlier passes", () => {
    const plan = planChain([st("halfsoft")])
    expect(plan.passes.map((p) => p.scale)).toEqual([0.5, 1])
    expect(plan.passes[1]!.inputs).toEqual([
      ["s0_src", 1],
      ["s0_in", 0],
      ["s0_p0", 1],
    ])
    expect(planCost(plan)).toBeCloseTo(COST.styleBase + ((1 + PASS_TAPS) * 0.25 + (2 + PASS_TAPS)) * COST.styleTap)
  })
  it("prices a design-px kernel at the output's scale", () => {
    // radius 4 design px: 9 taps a pass at 1920, 17 at 3840.
    expect(planChain([st("boxblur", { radius: 4 })], 2).passes.map((p) => p.taps)).toEqual([17 + PASS_TAPS, 17 + PASS_TAPS + 1])
    const stages = validateSpec({ version: 1, grain: 0, layers: [{ type: "sky" }], style: [{ type: "boxblur", radius: 4 }] }).spec!.style!
    expect(styleRaster(stages, 1)).toBeCloseTo(COST.styleBase + (9 + 9 + 1 + 2 * PASS_TAPS) * COST.styleTap)
    expect(styleRaster(stages, 2)).toBeCloseTo(COST.styleBase + (17 + 17 + 1 + 2 * PASS_TAPS) * COST.styleTap)
    expect(styleRaster([], 2)).toBe(0)
  })
  it("refuses a stage whose pass count changes with the output size", () => {
    const offGrow = registerStage({
      type: "grows",
      class: 5,
      kind: "convolution",
      help: "test",
      params: {},
      example: { type: "grows" },
      passes: (_p, k) => Array.from({ length: k > 1 ? 2 : 1 }, () => ({ scale: 1 as const, taps: 1, glsl: "vec4 $pass(vec2 p, ivec2 ip, vec2 uv, float hf) { return tap($src, ip); }" })),
      uniforms: () => ({}),
    })
    try {
      expect(planChain([{ type: "grows", params: {} }]).passes).toHaveLength(1)
      expect(() => planChain([{ type: "grows", params: {} }], 2)).toThrow("style[0] grows: its pass count changes with the output size")
      expect(validateSpec({ version: 1, grain: 0, layers: [{ type: "sky" }], style: [{ type: "grows" }] }).errors).toEqual([
        "style: a stage could not be planned: style[0] grows: its pass count changes with the output size",
      ])
    } finally {
      offGrow()
    }
  })
  it("costs nothing without stages", () => {
    expect(planChain([])).toEqual({ passes: [], out: 0, gbuffer: false })
    expect(planCost(planChain([]))).toBe(0)
  })
  it("throws on an unknown stage or a malformed one", () => {
    expect(() => planChain([{ type: "nope", params: {} }])).toThrow(/no stage "nope"/)
    const bad = (passes: unknown) =>
      registerStage({ type: "bad", class: 5, kind: "convolution", help: "x", params: {}, example: { type: "bad" }, passes: () => passes as never, uniforms: () => ({}) })
    for (const [passes, why] of [
      [[], /at least one pass/],
      [[{ scale: 0.3, taps: 1, glsl: "" }], /scale must be 1, 0.5 or 0.25/],
      [[{ scale: 1, taps: 1, reads: [0], glsl: "" }], /reads pass 0, which is not an earlier pass/],
      [[{ scale: 1, taps: Number.NaN, glsl: "" }], /taps must be a finite number/],
      [[{ scale: 1, taps: -1, glsl: "" }], /taps must be a finite number/],
    ] as const) {
      const offBad = bad(passes)
      try {
        expect(() => planChain([{ type: "bad", params: {} }])).toThrow(why)
      } finally {
        offBad()
      }
    }
  })
})

describe("target memory", () => {
  it("counts the targets the runner makes, each at its pass's scale, as its pool keeps them per size", () => {
    const px = 1920 * 1080
    // Point-wise stages merge into one pass: one target.
    expect(peakTargetPixels(planChain([st("tint"), st("invert")]), 1920, 1080)).toBe(px)
    // A two-pass blur holds its first pass while the second draws.
    expect(peakTargetPixels(planChain([st("boxblur", { radius: 2 })]), 1920, 1080)).toBe(2 * px)
    // After a point-wise pass, the blur's input (read by both passes as s0_in) stays too.
    expect(peakTargetPixels(planChain([st("invert"), st("boxblur", { radius: 2 })]), 1920, 1080)).toBe(3 * px)
    // A half-scale pass counts a quarter.
    expect(peakTargetPixels(planChain([st("halfsoft"), st("invert")]), 1920, 1080)).toBe(960 * 540 + px)
    // A freed target serves only a pass of its own size: the half-size one stays pooled while the
    // blur holds three full-size ones (3.25 frames, though at most three frames are live at once).
    expect(peakTargetPixels(planChain([st("halfsoft"), st("boxblur", { radius: 2 })]), 1920, 1080)).toBe(960 * 540 + 3 * px)
    // A full-size target freed by an earlier stage is reused by a later one of the same size.
    expect(peakTargetPixels(planChain([st("boxblur", { radius: 2 }), st("boxblur", { radius: 2 })]), 1920, 1080)).toBe(3 * px)
    // An odd size rounds each scaled side up, as the runner sizes its targets.
    expect(peakTargetPixels(planChain([st("halfsoft"), st("invert")]), 3, 3)).toBe(2 * 2 + 9)
  })
})

describe("the registry", () => {
  it("registers the shipped stages, then the fixtures (registered only here)", () => {
    expect(SHIPPED_STAGES.map((s) => s.type)).toContain("quantize")
    expect(allStages().map((s) => s.type)).toEqual([...SHIPPED_STAGES, ...FIXTURE_STAGES].map((s) => s.type))
  })
  it("refuses a malformed definition", () => {
    const ok = { ...invert, type: "okay", example: { type: "okay" } }
    expect(() => registerStage(invert)).toThrow(/already registered/)
    expect(() => registerStage({ ...ok, type: "Bad-Name", example: { type: "Bad-Name" } })).toThrow(/camelCase/)
    expect(() => registerStage({ ...ok, params: { mix: invert.params.amount! } })).toThrow(/param "mix" is reserved/)
    expect(() => registerStage({ ...ok, params: { layers: invert.params.amount! } })).toThrow(/param "layers" is reserved/)
    expect(() => registerStage({ ...ok, class: 8 as never })).toThrow(/class must be 1 to 7/)
    expect(() => registerStage({ ...ok, glsl: "vec3 apply(vec3 c) { return c; }" })).toThrow(/must define vec3 \$apply/)
    expect(() => registerStage({ ...ok, example: { type: "other" } })).toThrow(/example must name its type/)
    // A name the pass declares for every stage (sN_scope, sN_mix, a convolution's sN_src): taken by the stage, it would be declared twice.
    expect(() => registerStage({ ...ok, glsl: "uniform float $scope;\nvec3 $apply(vec3 c, vec2 p, ivec2 ip, float hf) { return c * $scope; }\n" })).toThrow('stage okay: its GLSL declares "$scope", a name the pass declares for the stage')
    expect(() => registerStage({ ...ok, glsl: "uniform float $mix;\nvec3 $apply(vec3 c, vec2 p, ivec2 ip, float hf) { return c * $mix; }\n" })).toThrow(/declares "\$mix"/)
    expect(() => registerStage({ ...ok, uniforms: () => ({ scope: 1 }) })).toThrow('stage okay: uniform "scope" is reserved (a name the pass declares for the stage)')
    expect(allStages().some((s) => s.type === "okay")).toBe(false)
  })
  it("removes only the stage it added", () => {
    const offOk = registerStage({ ...invert, type: "okay", example: { type: "okay" } })
    offOk()
    offOk()
    expect(allStages().map((s) => s.type)).toEqual([...SHIPPED_STAGES, ...FIXTURE_STAGES].map((s) => s.type))
  })
  it("refuses a top-level name without the $ prefix, in a point-wise stage or a convolution pass", () => {
    const ok = { ...invert, type: "okay", example: { type: "okay" } }
    const helper = "float half(float x) { return x * 0.5; }\nvec3 $apply(vec3 c, vec2 p, ivec2 ip, float hf) { return vec3(half(c.r)); }\n"
    expect(() => registerStage({ ...ok, glsl: helper })).toThrow('stage okay: its GLSL declares "half" without the $ prefix (two of it in one pass would collide)')
    expect(() => registerStage({ ...ok, glsl: "uniform float amount;\nvec3 $apply(vec3 c, vec2 p, ivec2 ip, float hf) { return c * amount; }\n" })).toThrow(/declares "amount"/)
    expect(() => registerStage({ ...ok, glsl: "const float K = 2.0;\nvec3 $apply(vec3 c, vec2 p, ivec2 ip, float hf) { return c * K; }\n" })).toThrow(/declares "K"/)
    expect(() =>
      registerStage({
        type: "convy",
        class: 5,
        kind: "convolution",
        help: "test",
        params: {},
        example: { type: "convy" },
        passes: () => [{ scale: 1, taps: 1, glsl: "vec4 grab(sampler2D s, ivec2 ip) { return tap(s, ip); }\nvec4 $pass(vec2 p, ivec2 ip, vec2 uv, float hf) { return grab($src, ip); }" }],
        uniforms: () => ({}),
      }),
    ).toThrow(/stage convy: its GLSL declares "grab"/)
    expect(allStages().some((s) => s.type === "okay" || s.type === "convy")).toBe(false)
  })
  it("reads a source's top-level names: not locals, parameters or comments", () => {
    const src = `#define $N 4
// float notMe;
/* vec3 norMe() {} */
uniform highp float $a, $b;
uniform vec3 $c[3];
const float $k = max(1.0, 2.0);
struct $S { float x; };
vec3 $f(vec3 c, float y) { float local = 1.0; for (int i = 0; i < 3; i++) { local += y; } return c * local; }
float $f(float c) { return c; }
`
    expect(globalNames(src)).toEqual(["$N", "$a", "$b", "$c", "$k", "$S", "$f", "$f"])
  })
  it("merges every registered point-wise stage with itself without a name repeating", () => {
    // A merged pass carries each stage's names once per slot, renamed: none may repeat more than in the stage alone.
    const repeats = (names: string[]) => names.filter((n, i) => names.indexOf(n) !== i).sort()
    const stages = allStages()
    expect(stages.length).toBeGreaterThan(0)
    for (const def of stages) {
      const one = planChain([st(def.type)])
      const two = planChain([st(def.type), st(def.type)])
      if (def.kind === "point") expect(two.passes).toHaveLength(1)
      for (const p of two.passes) expect(p.fragment).not.toContain("$")
      const once = new Set(repeats(globalNames(one.passes.at(-1)!.fragment)))
      const twice = new Set(repeats(globalNames(two.passes.at(-1)!.fragment)))
      // The stage's own overloads (if any) repeat in each slot; nothing else may.
      const expected = new Set([...once, ...(def.kind === "point" ? [...once].map((n) => n.replace(/^s0_/, "s1_")) : [])])
      expect([...twice].sort(), def.type).toEqual([...expected].sort())
    }
  })
  it("finds every uniform a source declares", () => {
    expect(declaredUniforms("uniform float a;\nuniform highp vec3 b[5];\nuniform sampler2D c;\nfloat uniformish;")).toEqual(["a", "b", "c"])
  })
})

describe("the job", () => {
  const pal = derivePalette({ background: "#14161c", foreground: "#e6e1d6", accent: "#e0a458", polarity: "dark" })
  const geo = defaultGeometry(1920, 1080)
  const spec = (style: unknown, seed = 5) => validateSpec({ version: 1, seed, grain: 0, layers: [{ type: "sky" }], style }).spec!
  it("is null without a chain, and never in the SVG", () => {
    const r = renderSpec(spec(undefined), pal, geo)
    expect(r.style).toBeNull()
    const s = renderSpec(spec([{ type: "invert" }]), pal, geo)
    expect(s.style).not.toBeNull()
    expect(s.svg).toBe(r.svg)
  })
  it("seeds each stage from the spec's seed and its place", () => {
    const r = renderSpec(spec([{ type: "tint" }, { type: "speckle" }], 41), pal, geo)
    expect(r.style!.stages.map((s) => s.seed)).toEqual([41 + 7919, 41 + 2 * 7919])
    expect(stageSeed(2147483647, 5)).toBe((2147483647 + 6 * 7919) >>> 0)
  })
  it("resolves roles against the palette (a pin included) and keeps mix and quiet", () => {
    const r = renderSpec(spec([{ type: "tint", color: "accent", strength: 0.25, mix: 0.5, quiet: 0.9 }]), { ...pal, accent: "#ff8000" }, geo)
    const s = r.style!.stages[0]!
    expect(s.uniforms).toEqual({ color: [1, 128 / 255, 0], strength: 0.25 })
    expect(s.mix).toBe(0.5)
    expect(s.quiet).toBe(0.9)
    expect(s.params).toEqual({ color: "accent", strength: 0.25 })
  })
  it("resolves a region's anchors to design px and the bar band from the geometry", () => {
    const sp = validateSpec({ version: 1, seed: 1, grain: 0, horizon: 0.6, layers: [{ type: "sky" }], style: [{ type: "invert", region: { top: "bar", bottom: { at: "horizon", d: 0.1 }, feather: 30 } }] }).spec!
    const r = renderSpec(sp, pal, geo)
    const comp = composition(geo, 0.6)
    expect(r.style!.bar).toBe(comp.barBottom)
    expect(r.style!.stages[0]!.region).toEqual([comp.barBottom, comp.horizon + 0.1 * comp.H, 30])
    expect(renderSpec(spec([{ type: "invert" }]), pal, geo).style!.stages[0]!.region).toBeNull()
  })
  it("refuses a region whose anchors come out empty in the composition, as a render error", () => {
    const sp = spec([{ type: "invert", region: { top: "horizon", bottom: "bar" } }])
    const r = renderSpec(sp, pal, geo)
    expect(r.style).toBeNull()
    expect(r.errors).toHaveLength(1)
    expect(r.errors[0]).toMatch(/^style: style\[0\] invert: its region is empty here \(top at \d+ design px, bottom at \d+\); set top above bottom$/)
    // The same anchors the right way round resolve.
    expect(renderSpec(spec([{ type: "invert", region: { top: "bar", bottom: "horizon" } }]), pal, geo).errors).toEqual([])
    // A fraction against an anchor is judged where the anchor lands.
    expect(renderSpec(spec([{ type: "invert", region: { top: 0.95, bottom: "horizon" } }]), pal, geo).errors[0]).toMatch(/region is empty here/)
  })
  it("scales design px to output px (a 2560 and a 3840 bake are the same picture)", () => {
    const sp = spec([{ type: "boxblur", radius: 4 }])
    const at = (w: number, h: number) => renderSpec(sp, pal, defaultGeometry(w, h), { w, h }).style!
    expect(at(1920, 1080).stages[0]!.uniforms).toEqual({ r: 4 })
    expect(at(3840, 2160).stages[0]!.uniforms).toEqual({ r: 8 })
    expect(at(3840, 2160)).toMatchObject({ w: 3840, h: 2160, W: 1920, H: 1080 })
  })
  it("reports a stage the renderer does not know as a render error, never a throw", () => {
    const sp = spec([{ type: "tint" }])
    off()
    try {
      const r = renderSpec(sp, pal, geo)
      expect(r.style).toBeNull()
      expect(r.errors).toEqual(['style: style[0]: no stage "tint"'])
    } finally {
      off = registerFixtureStages()
    }
  })
})

describe("schema and catalog", () => {
  it("lists every registered stage in the schema, with the shared params", () => {
    const s = sceneJsonSchema() as { properties: { style: { maxItems: number; items: { oneOf: { properties: Record<string, unknown> }[] } } } }
    expect(s.properties.style.maxItems).toBe(6)
    const branches = s.properties.style.items.oneOf
    expect(branches).toHaveLength(SHIPPED_STAGES.length + FIXTURE_STAGES.length)
    const invertBranch = branches.find((b) => (b.properties.type as { const: string }).const === "invert")!
    expect(Object.keys(invertBranch.properties)).toEqual(["type", "note", "mix", "quiet", "region", "layers", "exceptLayers", "amount"])
  })
  it("describes the chain and every stage with its class, params, cost and example", () => {
    const c = describeCatalog().styleChain
    expect(c.order).toEqual(["paint", "tone", "line", "material", "lens", "print", "grain"])
    const blur = c.stages.find((s) => s.type === "boxblur")!
    expect(blur).toMatchObject({ kind: "convolution", class: { n: 5, name: "lens" }, gbuffer: false, example: { type: "boxblur", radius: 3 } })
    expect(blur.cost.raster).toBeCloseTo(COST.styleBase + (15 + 2 * PASS_TAPS) * COST.styleTap, 2)
    for (const s of c.stages) {
      expect(validateSpec({ version: 1, grain: 0, layers: [{ type: "sky" }], style: [s.example] }).errors, s.type).toEqual([])
    }
  })
})
