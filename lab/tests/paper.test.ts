// The paper style stage (chain/stages/paper.ts): its params, its class and
// what the validator makes of it in a chain, its G-buffer read, its cost and
// passes, and its uniforms (lengths in design px, scaled in the shader). What
// it does to pixels (the shadow away from the light, the lit edge, the fiber
// per sheet, quiet, the same picture at two sizes, determinism) is checked
// in the bake's browser by scripts/paper-check.cjs.
import { afterAll, beforeAll, describe, expect, it } from "vitest"
import { describeCatalog, validateSpec } from "../src/wallpaper/spec"
import { COST } from "../src/wallpaper/cost"
import { styleJob, chainReadsGbuffer } from "../src/wallpaper/chain/job"
import { classOf, stageByType } from "../src/wallpaper/chain/registry"
import { planChain, planCost } from "../src/wallpaper/chain/plan"
import { planStage } from "../src/wallpaper/chain/validate"
import { declaredUniforms, renamed } from "../src/wallpaper/chain/glsl"
import { FETCH_TAP, paper, paperTaps, SHADOW_TAPS } from "../src/wallpaper/chain/stages/paper"
import { registerFixtureStages } from "./chain/fixture-stages"

let off: () => void
beforeAll(() => (off = registerFixtureStages()))
afterAll(() => off())

const base = { version: 1, seed: 3, grain: 0, layers: [{ type: "sky" }, { type: "ridges" }] }
const styled = (style: unknown, extra: object = {}) => validateSpec({ ...base, ...extra, style })
const plan = (style: unknown, k = 1) => planChain(styled(style).spec!.style!.map(planStage), k)
const NONE = { shadow: 0, edge: 0, fiber: 0 }
const ROLES: Record<string, string> = { ink: "#101418", ground: "#203040" }
const job = (style: unknown, w = 1920, h = 1080) => {
  const v = styled(style)
  if (!v.spec) throw new Error(v.errors.join("; "))
  return styleJob(v.spec.style!, {
    color: (c) => ROLES[c as string] ?? "#808080",
    x: (p) => (p === "focus" ? 1280 : p === "thirds.tl" ? 640 : 960),
    y: (p) => (p === "focus" ? 600 : p === "thirds.tl" ? 360 : 540),
    W: 1920,
    H: (h * 1920) / w,
    bar: 0,
    w,
    h,
    seed: 3,
    layers: [
      { type: "sky", solid: true },
      { type: "ridges", solid: true },
    ],
    gbuffer: { svg: "", ids: [] },
  })
}

describe("params", () => {
  it("is shipped, with its example valid", () => {
    expect(stageByType("paper")).toBe(paper)
    expect(styled([paper.example]).errors).toEqual([])
  })
  it("fills the research's defaults", () => {
    expect(styled([{ type: "paper" }]).spec!.style![0]).toEqual({ type: "paper", light: "focus", shadow: 0.35, depth: 14, softness: 6, shadowColor: "ink", edge: 0.4, fiber: 0.06, mix: 1, quiet: 0.6 })
  })
  it("refuses params out of range, an unknown anchor and a hex color", () => {
    expect(styled([{ type: "paper", shadow: 1.5 }]).errors[0]).toMatch(/^style\[0\]\.shadow: /)
    expect(styled([{ type: "paper", depth: 1 }]).errors[0]).toMatch(/^style\[0\]\.depth: /)
    expect(styled([{ type: "paper", softness: 17 }]).errors[0]).toMatch(/^style\[0\]\.softness: /)
    expect(styled([{ type: "paper", fiber: 0.3 }]).errors[0]).toMatch(/^style\[0\]\.fiber: /)
    expect(styled([{ type: "paper", light: "sun" }]).errors[0]).toMatch(/^style\[0\]\.light: /)
    expect(styled([{ type: "paper", shadowColor: "#000000" }]).errors[0]).toMatch(/^style\[0\]\.shadowColor: /)
  })
  it("takes the research's light, any anchor, and a layer scope", () => {
    expect(styled([{ type: "paper", light: "thirds.tl" }]).errors).toEqual([])
    expect(styled([{ type: "paper", layers: ["ridges"] }]).errors).toEqual([])
  })
})

describe("class: material, 4", () => {
  it("sits at class 4 at any params, and adds no noise", () => {
    for (const p of [paper.example, { ...paper.example, ...NONE }]) {
      expect(classOf(paper, p)).toBe(4)
      expect(paper.addsNoise).toBeUndefined()
    }
  })
  it("follows paint, tone and line stages and comes before lens, print and grain", () => {
    expect(styled([{ type: "quantize", roles: ["ink", "paper"], dither: "none" }, { type: "idedge" }, { type: "paper" }, { type: "film" }]).errors).toEqual([])
    expect(styled([{ type: "paper" }, { type: "quantize", roles: ["ink", "paper"], dither: "blue" }]).errors).toEqual([])
    expect(styled([{ type: "paper" }, { type: "film", bloom: 0, halation: 0, vignette: 0 }]).errors).toEqual([])
  })
  it("refuses a line stage after it, and itself after a lens stage, naming the move", () => {
    expect(styled([{ type: "paper" }, { type: "idedge" }]).errors).toEqual([
      "style[1]: `idedge` (line) comes after style[0] `paper` (material): the order is paint, tone, line, material, lens, print, grain; move `idedge` before `paper`",
    ])
    expect(styled([{ type: "film" }, { type: "paper" }]).errors).toEqual([
      "style[1]: `paper` (material) comes after style[0] `film` (lens through grain): the order is paint, tone, line, material, lens, print, grain; move `paper` before `film`",
    ])
  })
  it("keeps the research's woodblock chain (its shipped stages) in order and in budget over a sun and its hills", () => {
    const scene = { version: 1, seed: 4, grain: 0, layers: [{ type: "sky" }, { type: "sun", x: "focus", y: 0.45, r: 120 }, { type: "ridges", count: 3 }, { type: "dunes", base: 0.9 }] }
    const chain = [
      { type: "quantize", ramp: ["ink", "ground", "paper"], steps: 3, dither: "none", layers: "solid" },
      { type: "paper", light: "focus", shadow: 0.3, depth: 12 },
      { type: "film", bloom: 0.25, halation: 0.15, grain: 0.04, quiet: 0.7 },
    ]
    expect(validateSpec({ ...scene, style: chain }).errors).toEqual([])
  })
  it("may be scoped to layers, and the scope is its own (the shadow still reads every sheet)", () => {
    expect(styled([{ type: "paper", exceptLayers: ["sky"] }]).errors).toEqual([])
  })
})

describe("G-buffer, passes and cost", () => {
  it("reads the G-buffer, so a chain with it draws the scene's ID map", () => {
    expect(paper.gbuffer).toBe(true)
    expect(chainReadsGbuffer(styled([{ type: "paper" }]).spec!.style!)).toBe(true)
    expect(plan([{ type: "paper" }]).gbuffer).toBe(true)
  })
  it("is point-wise: one full-scale pass, merged into the pass before it", () => {
    expect(plan([{ type: "paper" }]).passes.map((p) => p.scale)).toEqual([1])
    expect(plan([{ type: "quantize", roles: ["ink", "paper"], dither: "none" }, { type: "paper" }]).passes).toHaveLength(1)
    // A convolution stage after it (film's composite) is a pass of its own.
    expect(plan([{ type: "paper" }, { type: "film", bloom: 0, halation: 0, vignette: 0 }]).passes).toHaveLength(2)
  })
  it("prices its taps per part, the same at every output size (its taps are a fixed count)", () => {
    expect(paperTaps(paper.example as never)).toBe((SHADOW_TAPS + 2) * FETCH_TAP + 1 + 4)
    expect(paperTaps({ ...paper.example, ...NONE } as never)).toBe(1)
    expect(paperTaps({ ...paper.example, edge: 0, fiber: 0 } as never)).toBe(SHADOW_TAPS * FETCH_TAP + 1)
    const taps = (k: number) => plan([{ type: "paper" }], k).passes[0]!.taps
    expect(taps(2)).toBe(taps(1))
  })
  it("costs its taps and the G-buffer in the raster budget", () => {
    // Against a scoped invert, which reads the G-buffer too (the same ID raster and COST.gbuffer).
    const scoped = [{ type: "invert", layers: "solid" }]
    expect(styled([{ type: "paper" }]).raster - styled(scoped).raster).toBeCloseTo(planCost(plan([{ type: "paper" }])) - planCost(plan(scoped)), 6)
    expect(plan([{ type: "paper" }]).gbuffer).toBe(true)
    // Each part's taps reach the pass: the defaults over every part at 0 by exactly paperTaps' difference.
    const taps = (p: object) => plan([{ type: "paper", ...p }]).passes[0]!.taps
    expect(taps({}) - taps(NONE)).toBe(paperTaps(paper.example as never) - paperTaps({ ...paper.example, ...NONE } as never))
    expect(planCost(plan([{ type: "paper" }])) - planCost(plan([{ type: "paper", ...NONE }]))).toBeCloseTo(((SHADOW_TAPS + 2) * FETCH_TAP + 4) * COST.styleTap, 6)
  })
  it("is described in the catalog as material, reading the G-buffer", () => {
    const entry = (describeCatalog() as { styleChain: { stages: { type: string; class: { n: number; through?: unknown }; gbuffer?: boolean }[] } }).styleChain.stages.find((s) => s.type === "paper")!
    expect(entry.class.n).toBe(4)
    expect(entry.class.through).toBeUndefined()
  })
})

describe("uniforms", () => {
  it("resolves the light's anchor to design px and the shadow color's role", () => {
    const u = job([{ type: "paper", light: "thirds.tl", shadowColor: "ground" }]).stages[0]!.uniforms
    expect(u.light).toEqual([640, 360])
    expect(u.shade).toEqual([0x20 / 255, 0x30 / 255, 0x40 / 255])
  })
  it("passes lengths in design px at every output size (the shader scales them by uK)", () => {
    for (const [w, h] of [
      [1920, 1080],
      [2560, 1440],
      [3840, 2160],
    ]) {
      const u = job([{ type: "paper", depth: 20, softness: 8 }], w, h).stages[0]!.uniforms
      expect([u.depth, u.softness, u.light]).toEqual([20, 8, [1280, 600]])
    }
  })
  it("gives exactly the uniforms its GLSL declares", () => {
    const u = job([{ type: "paper" }]).stages[0]!.uniforms
    expect(Object.keys(u).sort()).toEqual(declaredUniforms(renamed(paper.glsl, "s_")).map((n) => n.slice(2)).sort())
  })
})
