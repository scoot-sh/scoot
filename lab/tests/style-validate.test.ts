// The style chain's validator (chain/validate.ts through validateSpec): a
// stage's params read like a layer's, the shared params, the canonical class
// order with errors that name the fix, one print stage, the noise rule, the
// stage and pass limits, the raster cost, and an absent or empty chain that
// leaves every spec's hash alone.
import { readFileSync } from "node:fs"
import { resolve } from "node:path"
import { afterAll, beforeAll, describe, expect, it } from "vitest"
import { COST, LIMITS, rasterCost, specHash, usesGl, validateSpec } from "../src/wallpaper/spec"
import { registerStage } from "../src/wallpaper/chain/registry"
import { STYLE_LIMITS } from "../src/wallpaper/chain/validate"
import { PASS_TAPS } from "../src/wallpaper/chain/plan"
import { ANCHORS } from "../src/wallpaper/anchors"
import { registerFixtureStages } from "./chain/fixture-stages"

let off: () => void
beforeAll(() => (off = registerFixtureStages()))
afterAll(() => off())

const base = { version: 1, seed: 3, grain: 0, layers: [{ type: "sky" }] }
const styled = (style: unknown, extra: object = {}) => validateSpec({ ...base, ...extra, style })

describe("a stage's params", () => {
  it("fills defaults, the shared ones included", () => {
    const v = styled([{ type: "invert" }])
    expect(v.errors).toEqual([])
    expect(v.spec!.style).toEqual([{ type: "invert", mix: 1, quiet: 0.6, amount: 1 }])
    // Canonical key order: type, the stage's params as declared, then the shared ones.
    expect(Object.keys(styled([{ mix: 0.5, strength: 0.2, type: "tint", color: "ink" }]).spec!.style![0]!)).toEqual(["type", "color", "strength", "mix", "quiet"])
  })
  it("keeps a note and a region, filling the region's defaults", () => {
    const v = styled([{ type: "tint", note: "warm", region: { top: "bar" } }])
    expect(v.spec!.style![0]).toEqual({ type: "tint", mix: 1, quiet: 0.6, color: "accent", strength: 0.5, note: "warm", region: { top: "bar", bottom: 1, feather: 0 } })
  })
  it("refuses an unknown type, naming the stages", () => {
    expect(styled([{ type: "sepia" }]).errors).toEqual([expect.stringMatching(/^style\[0\]\.type: must be one of quantize, paper, film, invert, tint, speckle, posterize, boxblur, halfsoft, idprobe, idedge$/)])
    expect(styled([{}]).errors[0]).toMatch(/^style\[0\]\.type:/)
    expect(styled(["invert"]).errors).toEqual(["style[0]: must be an object"])
  })
  it("refuses an unknown param, listing the allowed ones (GLSL included)", () => {
    expect(styled([{ type: "invert", glsl: "void main(){}" }]).errors).toEqual(["style[0].glsl: unknown param for invert (allowed: amount, mix, quiet, region, layers, exceptLayers, note)"])
  })
  it("refuses out-of-range and mistyped params", () => {
    expect(styled([{ type: "invert", amount: 2 }]).errors).toEqual(["style[0].amount: must be 0 to 1"])
    expect(styled([{ type: "boxblur", radius: 2.5 }]).errors).toEqual(["style[0].radius: must be a whole number"])
    expect(styled([{ type: "invert", mix: -0.1 }]).errors).toEqual(["style[0].mix: must be 0 to 1"])
    expect(styled([{ type: "invert", quiet: "loud" }]).errors).toEqual(["style[0].quiet: must be a finite number"])
    expect(styled([{ type: "tint", color: "#ff0000" }]).errors[0]).toMatch(/^style\[0\]\.color: must be a role/)
  })
  it("refuses prototype keys and an inherited name", () => {
    expect(styled([JSON.parse('{"type":"invert","__proto__":{"x":1}}')]).errors).toEqual(["style[0].__proto__: refused key"])
    expect(styled([{ type: "invert", toString: 1 }]).errors[0]).toMatch(/^style\[0\]\.toString: unknown param/)
    expect(styled([{ type: "toString" }]).errors[0]).toMatch(/^style\[0\]\.type:/)
  })
  it("checks a region: keys, positions, feather, and top above bottom", () => {
    expect(styled([{ type: "invert", region: { top: 0.2, bottom: 0.8, feather: 40 } }]).errors).toEqual([])
    expect(styled([{ type: "invert", region: { top: { at: "horizon", d: -0.1 }, bottom: "focus" } }]).errors).toEqual([])
    expect(styled([{ type: "invert", region: { top: 0.8, bottom: 0.2 } }]).errors).toEqual(["style[0].region: top must be above bottom"])
    expect(styled([{ type: "invert", region: { top: 0.5, bottom: 0.5 } }]).errors).toEqual(["style[0].region: top must be above bottom"])
    // Every anchor a layer's position takes (anchors.ts), and the forms around them.
    for (const a of ANCHORS) expect(styled([{ type: "invert", region: { top: 0, bottom: a } }]).errors).toEqual([])
    expect(styled([{ type: "invert", region: { top: { at: "thirds.tl", d: 0.05 }, bottom: "golden.r" } }]).errors).toEqual([])
    expect(styled([{ type: "invert", region: { top: "middle" } }]).errors[0]).toMatch(/^style\[0\]\.region\.top: must be a number, one of focus, horizon, bar, open,/)
    // A mirrored edge needs a subject, as a layer's counterweight does.
    expect(styled([{ type: "invert", region: { top: { mirror: "subject" } } }]).errors).toEqual(["style[0].region.top: mirrors the subject, but the scene has none (sun, crescent, peak, spires, building, skyline, bridge, emblem, or a shader with program grooves)"])
    expect(styled([{ type: "invert", region: { bottom: { mirror: "subject", scale: 0.5 } } }], { layers: [{ type: "sky" }, { type: "sun", x: "focus", y: 0.3 }] }).errors).toEqual([])
    expect(styled([{ type: "invert", region: { left: 0 } }]).errors).toEqual(["style[0].region.left: unknown key (allowed: top, bottom, feather)"])
    expect(styled([{ type: "invert", region: { feather: 500 } }]).errors).toEqual(["style[0].region.feather: must be 0 to 400"])
    expect(styled([{ type: "invert", region: { top: "sky" } }]).errors[0]).toMatch(/^style\[0\]\.region\.top: must be a number, one of/)
    expect(styled([{ type: "invert", region: [0, 1] }]).errors[0]).toMatch(/^style\[0\]\.region: must be/)
    // A scene3d anchor must be one some layer exports, as for a layer's position.
    const sideB = JSON.parse(readFileSync(resolve(__dirname, "./fixtures/scenes/library/side-b.scene.json"), "utf8"))
    expect(styled([{ type: "invert", region: { top: "prop:turntable" } }], { layers: sideB.layers }).errors).toEqual([])
    expect(styled([{ type: "invert", region: { top: "prop:nope" } }], { layers: sideB.layers }).errors[0]).toMatch(/^style\[0\]\.region\.top: "prop:nope" is not an anchor any scene3d layer exports/)
    expect(styled([{ type: "invert", region: { bottom: "set:window" } }]).errors[0]).toMatch(/^style\[0\]\.region\.bottom: "set:window" is not an anchor/)
  })
  it("refuses a style that is not an array, and too many stages", () => {
    expect(styled({ type: "invert" }).errors).toEqual(["style: must be an array of style stages"])
    expect(styled(Array.from({ length: STYLE_LIMITS.styles + 1 }, () => ({ type: "invert" }))).errors).toEqual([`style: at most ${STYLE_LIMITS.styles} stages`])
    expect(LIMITS.styles).toBe(6)
    expect(LIMITS.stylePasses).toBe(12)
  })
})

describe("the canonical order", () => {
  it("accepts a chain in class order, equal classes in any order", () => {
    expect(styled([{ type: "tint" }, { type: "invert" }, { type: "boxblur" }, { type: "halfsoft" }, { type: "posterize" }, { type: "speckle" }]).errors).toEqual([])
  })
  it("refuses a stage out of order, naming the order and the move", () => {
    expect(styled([{ type: "boxblur" }, { type: "invert" }]).errors).toEqual([
      "style[1]: `invert` (tone) comes after style[0] `boxblur` (lens): the order is paint, tone, line, material, lens, print, grain; move `invert` before `boxblur`",
    ])
  })
  it("names the first stage it must move before", () => {
    const e = styled([{ type: "tint" }, { type: "posterize" }, { type: "boxblur" }, { type: "invert" }]).errors
    expect(e).toEqual([
      "style[2]: `boxblur` (lens) comes after style[1] `posterize` (print): the order is paint, tone, line, material, lens, print, grain; move `boxblur` before `posterize`",
      "style[3]: `invert` (tone) comes after style[1] `posterize` (print): the order is paint, tone, line, material, lens, print, grain; move `invert` before `posterize`",
    ])
  })
  it("follows a class that depends on params", () => {
    const off2 = registerStage({
      type: "shifty",
      class: (p) => ((p.late as boolean) ? 7 : 1),
      kind: "point",
      help: "test",
      params: { late: { kind: "bool", default: false, help: "x" } },
      example: { type: "shifty" },
      taps: () => 0,
      uniforms: () => ({}),
      glsl: "vec3 $apply(vec3 c, vec2 p, ivec2 ip, float hf) { return c; }",
    })
    try {
      expect(styled([{ type: "shifty" }, { type: "invert" }]).errors).toEqual([])
      expect(styled([{ type: "shifty", late: true }, { type: "invert" }]).errors[0]).toMatch(/`invert` \(tone\) comes after style\[0\] `shifty` \(grain\)/)
    } finally {
      off2()
    }
  })
  it("takes one print stage", () => {
    expect(styled([{ type: "posterize" }, { type: "posterize", levels: 3 }]).errors).toEqual(["style[1]: `posterize` is a second print stage after style[0] `posterize`: a chain takes one (two screens moiré)"])
  })
})

describe("the noise rule", () => {
  it("refuses a noise stage with the top-level grain, set or defaulted", () => {
    expect(styled([{ type: "speckle" }], { grain: 0.05 }).errors).toEqual(['grain: must be 0 when a style stage adds noise (style[0] `speckle`): set "grain": 0'])
    const { grain: _, ...noGrain } = base
    expect(validateSpec({ ...noGrain, style: [{ type: "speckle" }] }).errors).toEqual(['grain: must be 0 when a style stage adds noise (style[0] `speckle`); the default is 0.04: set "grain": 0'])
  })
  it("accepts a noise stage that adds none at its params, and the grain beside a stage that adds none", () => {
    expect(styled([{ type: "speckle", amount: 0 }], { grain: 0.05 }).errors).toEqual([])
    expect(styled([{ type: "invert" }], { grain: 0.05 }).errors).toEqual([])
  })
  it("takes one stage that adds noise", () => {
    expect(styled([{ type: "speckle" }, { type: "speckle", amount: 0.1 }]).errors).toEqual(["style[1]: `speckle` adds noise, and so does style[0] `speckle`: keep one (two noise sources double the grain)"])
  })
})

describe("passes and cost", () => {
  // The spec's raster with this much style cost: rounded to 0.01 as the validator rounds it.
  const withStyle = (style: number) => Math.round((rasterCost(validateSpec(base).spec!.layers) + style) * 100) / 100
  it("counts the chain into the raster budget", () => {
    const v = styled([{ type: "invert" }])
    // One point-wise pass: its read, its draw and writes.
    expect(v.raster).toBe(withStyle(COST.styleBase + (1 + PASS_TAPS) * COST.styleTap))
    const blur = styled([{ type: "boxblur", radius: 4 }])
    // Two passes of 9 taps, the last also reading its input.
    expect(blur.raster).toBe(withStyle(COST.styleBase + (9 + 9 + 1 + 2 * PASS_TAPS) * COST.styleTap))
    const half = styled([{ type: "halfsoft" }])
    expect(half.raster).toBe(withStyle(COST.styleBase + ((1 + PASS_TAPS) * 0.25 + 2 + PASS_TAPS) * COST.styleTap))
  })
  it("adds the G-buffer when a stage reads it: its fixed part and the solid layers drawn again", () => {
    const v = styled([{ type: "idprobe" }])
    // The one sky, drawn again in ID mode.
    const sky = rasterCost([{ type: "sky", stops: v.spec!.layers[0]!.stops }]) - COST.base
    expect(v.raster).toBe(withStyle(COST.styleBase + (2 + PASS_TAPS) * COST.styleTap + COST.gbuffer + sky))
  })
  it("refuses a chain over the raster budget, saying what the chain costs", () => {
    const saved = COST.styleTap
    COST.styleTap = 1
    try {
      const v = styled([{ type: "boxblur", radius: 16 }])
      expect(v.spec).toBeNull()
      expect(v.errors[0]).toMatch(/^layers: too slow to rasterize: about [\d.]+ full-canvas filter passes \(the style chain [\d.]+ of them\), the budget is 8\.5/)
    } finally {
      COST.styleTap = saved
    }
  })
  it("refuses more than the pass budget after merging", () => {
    // Six two-pass blurs: 12 passes, at the limit; point-wise stages merge into the last.
    const six = Array.from({ length: 6 }, () => ({ type: "boxblur", radius: 1 }))
    expect(styled(six).errors).toEqual([])
    const wide = registerStage({
      type: "triple",
      class: 5,
      kind: "convolution",
      help: "test",
      params: {},
      example: { type: "triple" },
      passes: () => [0, 1, 2].map(() => ({ scale: 1 as const, taps: 1, glsl: "vec4 $pass(vec2 p, ivec2 ip, vec2 uv, float hf) { return tap($src, ip); }" })),
      uniforms: () => ({}),
    })
    try {
      expect(styled(Array.from({ length: 5 }, () => ({ type: "triple" }))).errors).toEqual(["style: 15 shader passes after merging, the budget is 12 (point-wise stages merge into the pass before them; each convolution pass counts)"])
    } finally {
      wide()
    }
  })
  it("reports a malformed stage instead of throwing", () => {
    const bad = registerStage({
      type: "broken",
      class: 5,
      kind: "convolution",
      help: "test",
      params: {},
      example: { type: "broken" },
      passes: () => [{ scale: 0.5, taps: 1, glsl: "" }],
      uniforms: () => ({}),
    })
    try {
      expect(styled([{ type: "broken" }]).errors).toEqual(["style: a stage could not be planned: style[0] broken: its last pass must draw at scale 1"])
    } finally {
      bad()
    }
  })
})

describe("hashes", () => {
  it("leaves a spec without style, or with an empty one, as it was", () => {
    expect(validateSpec(base).spec).not.toHaveProperty("style")
    expect(styled([]).spec).not.toHaveProperty("style")
    expect(specHash({ ...base, style: [] })).toBe(specHash(base))
  })
  it("keeps the old generated looks' and every library scene's hash (main's values, computed without the chain)", () => {
    const main: Record<string, string> = {
      "lab/tests/fixtures/scenes/afterglow-generated": "d90de9b2",
      "lab/tests/fixtures/scenes/linen-generated": "8de1f559",
      "lab/tests/fixtures/scenes/library/alpenglow": "a35713f1",
      "lab/tests/fixtures/scenes/library/city-alpine": "087838fd",
      "lab/tests/fixtures/scenes/library/city-desert": "122a56df",
      "lab/tests/fixtures/scenes/library/city-rain": "0df9994a",
      "lab/tests/fixtures/scenes/library/city-riverside": "86263daa",
      "lab/tests/fixtures/scenes/library/dune-sea": "4d749592",
      "lab/tests/fixtures/scenes/library/duotone-range": "8a952522",
      "lab/tests/fixtures/scenes/library/ember-range": "c072e4dc",
      "lab/tests/fixtures/scenes/library/engraving": "791c6bed",
      "lab/tests/fixtures/scenes/library/flat-planet": "8e88e30f",
      "lab/tests/fixtures/scenes/library/gridline": "9f3d4ca7",
      "lab/tests/fixtures/scenes/library/harbor": "fa9c28f8",
      "lab/tests/fixtures/scenes/library/ink-range": "726eb0f1",
      "lab/tests/fixtures/scenes/library/mesa-dusk": "6566e915",
      "lab/tests/fixtures/scenes/library/night-desk": "b271f619",
      "lab/tests/fixtures/scenes/library/observatory": "55e433a7",
      "lab/tests/fixtures/scenes/library/pixel-dusk": "dc66d3ff",
      "lab/tests/fixtures/scenes/library/pixel-planet": "0d5426bc",
      "lab/tests/fixtures/scenes/library/side-a": "84bdcdd0",
      "lab/tests/fixtures/scenes/library/side-b": "12c3f1c3",
      "lab/tests/fixtures/scenes/library/silk": "cfc6caf0",
      "lab/tests/fixtures/scenes/library/snowfield": "e7826b95",
    }
    for (const [at, hash] of Object.entries(main)) {
      const file = at.startsWith("looks/") ? resolve(__dirname, "../..", at, "wallpaper.scene.json") : resolve(__dirname, "../..", `${at}.scene.json`)
      const spec = JSON.parse(readFileSync(file, "utf8"))
      expect(spec, at).not.toHaveProperty("style")
      expect(specHash(spec), at).toBe(hash)
    }
  })
  it("gives a styled spec another hash, per stage and param", () => {
    const a = specHash({ ...base, style: [{ type: "invert" }] })
    expect(a).not.toBe(specHash(base))
    expect(specHash({ ...base, style: [{ type: "invert", amount: 0.5 }] })).not.toBe(a)
    // Defaults filled: the same scene.
    expect(specHash({ ...base, style: [{ type: "invert", amount: 1, mix: 1, quiet: 0.6 }] })).toBe(a)
    // Keys in any order: the same scene (the chain's JSON is canonical).
    expect(specHash({ ...base, style: [{ quiet: 0.6, amount: 1, type: "invert", mix: 1 }] })).toBe(a)
    const r = { type: "tint", note: "n", region: { feather: 4, bottom: 0.9, top: "bar" }, strength: 0.2, color: "ink" }
    expect(specHash({ ...base, style: [r] })).toBe(specHash({ ...base, style: [{ color: "ink", type: "tint", region: { top: "bar", bottom: 0.9, feather: 4 }, strength: 0.2, note: "n" }] }))
  })
  it("needs WebGL2", () => {
    expect(usesGl(styled([{ type: "invert" }]).spec!)).toBe(true)
    expect(usesGl(validateSpec(base).spec!)).toBe(false)
  })
})
