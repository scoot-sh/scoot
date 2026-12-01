// The quantize style stage (chain/stages/quantize.ts): its params and the
// rule across them, its class and noise by dither (and what the validator
// makes of them in a chain), its uniforms, and its dithers' averages through
// the CPU model of its GLSL (tests/chain/quantize-model.ts; the page's
// output is checked against that model by scripts/quantize-check.cjs).
import { afterAll, beforeAll, describe, expect, it } from "vitest"
import { validateSpec, sceneJsonSchema, describeCatalog } from "../src/wallpaper/spec"
import { styleJob } from "../src/wallpaper/chain/job"
import { classOf, registerStage, stageByType } from "../src/wallpaper/chain/registry"
import { planChain } from "../src/wallpaper/chain/plan"
import { planStage } from "../src/wallpaper/chain/validate"
import { cellPx, FLAT_RAMP, quantize, rampAxis, rampLevels } from "../src/wallpaper/chain/stages/quantize"
import { hexToOklab } from "../src/tokens/color"
import { registerFixtureStages, invert } from "./chain/fixture-stages"
import { quantizeModel } from "./chain/quantize-model"

let off: () => void
beforeAll(() => (off = registerFixtureStages()))
afterAll(() => off())

const base = { version: 1, seed: 3, grain: 0, layers: [{ type: "sky" }] }
const styled = (style: unknown, extra: object = {}) => validateSpec({ ...base, ...extra, style })
const ROLES: Record<string, string> = { ink: "#101418", paper: "#f2ede4", accent: "#e0a458", black: "#000000", white: "#ffffff", ground: "#1a2030", near: "#3a4a60" }
const job = (style: unknown, w = 1920, h = 1080, seed = 3) => {
  const v = styled(style, { seed })
  if (!v.spec) throw new Error(v.errors.join("; "))
  return styleJob(v.spec.style!, { color: (c) => ROLES[c as string] ?? "#808080", x: () => 0, y: () => 0, W: 1920, H: (h * 1920) / w, bar: 0, w, h, seed, layers: [{ type: "sky", solid: true }], gbuffer: null })
}

describe("params", () => {
  it("is shipped, with its example valid", () => {
    expect(stageByType("quantize")).toBe(quantize)
    expect(styled([quantize.example]).errors).toEqual([])
  })
  it("fills defaults: a blue dither at 1 design px, full spread", () => {
    expect(styled([{ type: "quantize", roles: ["ink", "paper"] }]).spec!.style![0]).toEqual({ type: "quantize", roles: ["ink", "paper"], ramp: [], steps: 4, dither: "blue", cell: 1, spread: 1, mix: 1, quiet: 0.6 })
  })
  it("takes roles or a ramp, not both and not neither", () => {
    expect(styled([{ type: "quantize", ramp: ["ink", "paper"], steps: 5 }]).errors).toEqual([])
    expect(styled([{ type: "quantize" }]).errors).toEqual([expect.stringMatching(/^style\[0\]: quantize: give roles \(2 to 8 colors to snap to\) or ramp/)])
    expect(styled([{ type: "quantize", roles: ["ink", "paper"], ramp: ["ink", "paper"] }]).errors).toEqual(["style[0]: quantize: give roles or ramp, not both"])
    expect(styled([{ type: "quantize", roles: ["ink"] }]).errors).toEqual(["style[0]: quantize: roles needs at least 2 colors"])
    expect(styled([{ type: "quantize", ramp: ["ink"] }]).errors).toEqual(["style[0]: quantize: ramp needs at least 2 colors"])
  })
  it("refuses bad params with their own message, before the rule across them", () => {
    expect(styled([{ type: "quantize", roles: ["#ff0000", "paper"] }]).errors).toEqual([expect.stringMatching(/^style\[0\]\.roles: must be a role/)])
    expect(styled([{ type: "quantize", roles: Array(9).fill("ink") }]).errors).toEqual(["style[0].roles: must be 0 to 8 colors"])
    expect(styled([{ type: "quantize", ramp: Array(7).fill("ink") }]).errors).toEqual(["style[0].ramp: must be 0 to 6 colors"])
    expect(styled([{ type: "quantize", roles: ["ink", "paper"], dither: "floyd" }]).errors).toEqual(["style[0].dither: must be one of none, bayer4, bayer8, ign, blue"])
    expect(styled([{ type: "quantize", roles: ["ink", "paper"], cell: 0 }]).errors).toEqual(["style[0].cell: must be 0.5 to 16"])
    expect(styled([{ type: "quantize", ramp: ["ink", "paper"], steps: 17 }]).errors).toEqual(["style[0].steps: must be 2 to 16"])
    expect(styled([{ type: "quantize", roles: ["ink", "paper"], spread: 1.5 }]).errors).toEqual(["style[0].spread: must be 0 to 1"])
    // Not yet: a per-layer ramp needs the G-buffer.
    expect(styled([{ type: "quantize", ramp: "per-layer" }]).errors).toEqual(["style[0].ramp: must be 0 to 6 colors"])
    expect(styled([{ type: "quantize", roles: ["ink", "paper"], glsl: "x" }]).errors[0]).toMatch(/^style\[0\]\.glsl: unknown param for quantize/)
  })
})

describe("class and noise", () => {
  const p = (dither: string, spread = 1) => ({ dither, spread })
  it("is a tone stage without a dither and a print stage that adds noise with one", () => {
    expect(classOf(quantize, p("none"))).toBe(2)
    expect(quantize.addsNoise!(p("none"))).toBe(false)
    for (const d of ["bayer4", "bayer8", "ign", "blue"]) {
      expect(classOf(quantize, p(d))).toBe(6)
      expect(quantize.addsNoise!(p(d))).toBe(true)
      // At spread 0 it is the hard split: flat color, still a print stage.
      expect(quantize.addsNoise!(p(d, 0))).toBe(false)
      expect(classOf(quantize, p(d, 0))).toBe(6)
    }
  })
  it("sits at its class in a chain: bands before a lens stage, a dither after it", () => {
    const bands = { type: "quantize", roles: ["ink", "paper"], dither: "none" }
    const dots = { type: "quantize", roles: ["ink", "paper"], dither: "blue" }
    expect(styled([bands, { type: "boxblur" }]).errors).toEqual([])
    expect(styled([{ type: "boxblur" }, dots]).errors).toEqual([])
    expect(styled([{ type: "boxblur" }, bands]).errors).toEqual(["style[1]: `quantize` (tone) comes after style[0] `boxblur` (lens): the order is paint, tone, line, material, lens, print, grain; move `quantize` before `boxblur`"])
    expect(styled([dots, { type: "boxblur" }]).errors).toEqual(["style[1]: `boxblur` (lens) comes after style[0] `quantize` (print): the order is paint, tone, line, material, lens, print, grain; move `boxblur` before `quantize`"])
  })
  it("takes one dither: a second print stage, a second noise and the top-level grain are refused", () => {
    const dots = { type: "quantize", roles: ["ink", "paper"], dither: "blue" }
    expect(styled([dots, { ...dots, dither: "bayer4" }]).errors).toContain("style[1]: `quantize` is a second print stage after style[0] `quantize`: a chain takes one (two screens moiré)")
    expect(styled([dots, { type: "speckle" }]).errors).toEqual(["style[1]: `speckle` adds noise, and so does style[0] `quantize`: keep one (two noise sources double the grain)"])
    expect(styled([dots], { grain: 0.03 }).errors).toEqual(['grain: must be 0 when a style stage adds noise (style[0] `quantize`): set "grain": 0'])
    expect(validateSpec({ version: 1, layers: [{ type: "sky" }], style: [dots] }).errors).toEqual(["grain: must be 0 when a style stage adds noise (style[0] `quantize`); the default is 0.04: set \"grain\": 0"])
    // Bands add no noise, nor does a dither at spread 0: the top-level grain stays.
    expect(styled([{ ...dots, dither: "none" }], { grain: 0.03 }).errors).toEqual([])
    expect(styled([{ ...dots, spread: 0 }], { grain: 0.03 }).errors).toEqual([])
  })
  it("merges with point-wise neighbors into one pass, and prices its colors", () => {
    const plan = planChain([{ type: "invert", params: { amount: 1 } }, planStage(styled([{ type: "quantize", roles: ["ink", "paper"] }]).spec!.style![0]!)])
    expect(plan.passes).toHaveLength(1)
    const taps = (style: object) => planChain([planStage(styled([style]).spec!.style![0]!)]).passes[0]!.taps
    expect(taps({ type: "quantize", roles: Array(8).fill("ink") })).toBeGreaterThan(taps({ type: "quantize", roles: ["ink", "paper"] }))
    expect(taps({ type: "quantize", roles: ["ink", "paper"], dither: "none" })).toBeLessThan(taps({ type: "quantize", roles: ["ink", "paper"] }))
  })
})

describe("uniforms", () => {
  it("gives roles as sRGB, linear and OKLab, padded to 8", () => {
    const u = job([{ type: "quantize", roles: ["black", "white", "accent"], dither: "bayer8", cell: 2, spread: 0.5 }]).stages[0]!.uniforms
    expect(u).toMatchObject({ mode: 0, n: 3, dither: 2, cell: 2, spread: 0.5 })
    expect((u.col as number[]).slice(0, 9)).toEqual([0, 0, 0, 1, 1, 1, 0xe0 / 255, 0xa4 / 255, 0x58 / 255])
    expect(u.col as number[]).toHaveLength(48)
    expect(u.lab as number[]).toHaveLength(24)
    expect((u.lab as number[])[3]).toBeCloseTo(1, 4)
    expect((u.lin as number[]).slice(0, 6)).toEqual([0, 0, 0, 1, 1, 1])
  })
  it("gives a ramp's steps, its ends exactly its first and last roles, and each step's own lightness", () => {
    const u = job([{ type: "quantize", ramp: ["ink", "accent", "paper"], steps: 5, dither: "none" }]).stages[0]!.uniforms
    expect(u).toMatchObject({ mode: 1, n: 5, dither: 0 })
    const col = u.col as number[]
    const at = (j: number) => "#" + col.slice(j * 3, j * 3 + 3).map((v) => Math.round(v * 255).toString(16).padStart(2, "0")).join("")
    expect(at(0)).toBe(ROLES.ink)
    expect(at(2)).toBe(ROLES.accent)
    expect(at(4)).toBe(ROLES.paper)
    const lev = u.lev as number[]
    expect(lev).toHaveLength(16)
    for (let j = 0; j < 5; j++) expect(lev[j]).toBe(hexToOklab(at(j)).L)
    // Not evenly spaced: the accent is far lighter than the ink/paper midpoint.
    expect(lev[2]! - lev[0]!).toBeGreaterThan(0.25)
    expect(rampLevels(["#000000", "#ffffff"], 3)[1]).toBe("#636363")
  })
  it("reads a ramp whose ends share a lightness over the whole 0..1 range", () => {
    // Two roles this test colors at one lightness.
    ROLES.red = "#a05050"
    ROLES.blue = "#5070a8"
    const dl = Math.abs(hexToOklab(ROLES.red).L - hexToOklab(ROLES.blue).L)
    expect(dl).toBeLessThan(FLAT_RAMP)
    expect((job([{ type: "quantize", ramp: ["red", "blue"], steps: 3, dither: "none" }]).stages[0]!.uniforms.lev as number[]).slice(0, 3)).toEqual([0, 0.5, 1])
  })
  it("spaces a ramp that turns back evenly from its first lightness to its last", () => {
    expect(rampAxis(["#000000", "#ffffff", "#101418"]).map((v) => +v.toFixed(6))).toEqual([0, hexToOklab("#101418").L / 2, hexToOklab("#101418").L].map((v) => +v.toFixed(6)))
    // Two steps at one lightness do not run one way either.
    rampAxis(["#000000", "#808080", "#808080", "#ffffff"]).forEach((v, j) => expect(v).toBeCloseTo(j / 3, 6))
    // Light to dark runs one way.
    expect(rampAxis(["#ffffff", "#808080", "#000000"])).toEqual(["#ffffff", "#808080", "#000000"].map((h) => hexToOklab(h).L))
  })
  it("sizes the cell in whole output px, at least 1, by the output's scale", () => {
    expect(cellPx(1, 1)).toBe(1)
    expect(cellPx(0.5, 1)).toBe(1)
    expect(cellPx(0.5, 2)).toBe(1)
    expect(cellPx(2, 2560 / 1920)).toBe(3)
    expect(cellPx(3, 2)).toBe(6)
    expect(job([{ type: "quantize", roles: ["ink", "paper"], cell: 3 }], 3840, 2160).stages[0]!.uniforms.cell).toBe(6)
  })
})

describe("the dither, through the model", () => {
  /** The share of a 64 x 64 tile the model turns to the second color for a flat sRGB `v` grey between black and white. */
  const share = (dither: string, v: number, extra: object = {}) => {
    const s = job([{ type: "quantize", roles: ["black", "white"], dither, ...extra }], 64, 64).stages[0]!
    let on = 0
    for (let y = 0; y < 64; y++) for (let x = 0; x < 64; x++) if (quantizeModel(s.uniforms, s.seed, [v, v, v], x, y).out[0] === 1) on++
    return on / 4096
  }
  const linear = (v: number) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)
  it("keeps the linear-light average: grey levels dithered in black and white", () => {
    for (const v of [0.1, 0.25, 0.5, 0.75, 0.9]) {
      expect(Math.abs(share("blue", v) - linear(v)), `blue ${v}`).toBeLessThanOrEqual(1 / 4096)
      expect(Math.abs(share("bayer8", v) - linear(v)), `bayer8 ${v}`).toBeLessThanOrEqual(1 / 64)
      expect(Math.abs(share("bayer4", v) - linear(v)), `bayer4 ${v}`).toBeLessThanOrEqual(1 / 16)
      expect(Math.abs(share("ign", v) - linear(v)), `ign ${v}`).toBeLessThan(0.02)
    }
  })
  it("narrows to the hard OKLab split as spread goes to 0", () => {
    // sRGB 0.5 is OKLab L 0.6: nearer white, though only 21% of it in linear light.
    expect(share("none", 0.5)).toBe(1)
    expect(share("blue", 0.5, { spread: 0 })).toBe(1)
    expect(share("blue", 0.3, { spread: 0 })).toBe(0)
    const half = share("blue", 0.5, { spread: 0.5 })
    expect(half).toBeGreaterThan(linear(0.5))
    expect(half).toBeLessThan(1)
  })
  it("snaps to the nearest step of a ramp without a dither, and dithers between the two around it", () => {
    const s = job([{ type: "quantize", ramp: ["black", "white"], steps: 3, dither: "none" }], 64, 64).stages[0]!
    const mid = s.uniforms.col as number[]
    expect(quantizeModel(s.uniforms, s.seed, [0.02, 0.02, 0.02], 0, 0).out).toEqual([0, 0, 0])
    expect(quantizeModel(s.uniforms, s.seed, [0.98, 0.98, 0.98], 0, 0).out).toEqual([1, 1, 1])
    expect(quantizeModel(s.uniforms, s.seed, [0.4, 0.4, 0.4], 0, 0).out).toEqual(mid.slice(3, 6))
    const d = job([{ type: "quantize", ramp: ["black", "white"], steps: 3, dither: "blue" }], 64, 64).stages[0]!
    const seen = new Set<string>()
    for (let y = 0; y < 64; y++) for (let x = 0; x < 64; x++) seen.add(quantizeModel(d.uniforms, d.seed, [0.3, 0.3, 0.3], x, y).out.join(","))
    expect([...seen].sort()).toEqual(["0,0,0", mid.slice(3, 6).join(",")].sort())
  })
  it("keeps the linear-light average along a ramp of 3 roles, whose steps are not evenly spaced in lightness", () => {
    // The reviewer's case: ink, accent, paper in 5 steps (lightness 0.19, 0.47, 0.76, 0.85, 0.95).
    for (const ramp of [["ink", "accent", "paper"], ["paper", "accent", "ink"]]) {
      const s = job([{ type: "quantize", ramp, steps: 5, dither: "blue" }], 64, 64).stages[0]!
      const col = s.uniforms.col as number[]
      const lum = (c: readonly number[]) => 0.2126 * linear(c[0]!) + 0.7152 * linear(c[1]!) + 0.0722 * linear(c[2]!)
      for (const v of [0.2, 0.35, 0.5, 0.65, 0.8]) {
        let sum = 0
        for (let y = 0; y < 64; y++) for (let x = 0; x < 64; x++) sum += lum(quantizeModel(s.uniforms, s.seed, [v, v, v], x, y).out)
        const mean = sum / 4096
        // The two steps around the grey's lightness, mixed to its linear share.
        const L = hexToOklab("#" + [v, v, v].map((c) => Math.round(c * 255).toString(16).padStart(2, "0")).join("")).L
        // Each step's real lightness, from its color (not from the uniforms under test).
        const steps = [0, 1, 2, 3, 4].map((j) => {
          const c = col.slice(j * 3, j * 3 + 3)
          return { L: hexToOklab("#" + c.map((v) => Math.round(v * 255).toString(16).padStart(2, "0")).join("")).L, y: lum(c) }
        })
        const lo = steps.filter((p) => p.L <= L).sort((a, b) => b.L - a.L)[0]
        const hi = steps.filter((p) => p.L > L).sort((a, b) => a.L - b.L)[0]
        if (!lo || !hi) continue
        const t = (L ** 3 - lo.L ** 3) / (hi.L ** 3 - lo.L ** 3)
        expect(Math.abs(mean - (lo.y + t * (hi.y - lo.y))), `${ramp.join(">")} ${v}`).toBeLessThan(0.002)
      }
    }
  })
  it("offsets the map by the seed", () => {
    const a = job([{ type: "quantize", roles: ["black", "white"] }], 64, 64, 1).stages[0]!
    const b = job([{ type: "quantize", roles: ["black", "white"] }], 64, 64, 2).stages[0]!
    const row = (s: typeof a) => Array.from({ length: 64 }, (_, x) => quantizeModel(s.uniforms, s.seed, [0.5, 0.5, 0.5], x, 0).out[0]).join("")
    expect(row(a)).not.toBe(row(b))
  })
})

describe("tables", () => {
  it("ships the blue map as a 64 x 64 RGBA table, and refuses a malformed one", () => {
    const t = quantize.tables!.blue!
    expect([t.w, t.h, t.data.length]).toEqual([64, 64, 64 * 64 * 4])
    const ranks = new Set<number>()
    for (let i = 0; i < 4096; i++) ranks.add(t.data[i * 4]! + 256 * t.data[i * 4 + 1]!)
    expect(ranks.size).toBe(4096)
    const ok = { ...invert, type: "tabled", example: { type: "tabled" } }
    expect(() => registerStage({ ...ok, tables: { lut: { w: 2, h: 2, data: new Uint8Array(15) } } })).toThrow(/must be w x h RGBA8 bytes/)
    expect(() => registerStage({ ...ok, tables: { mix: { w: 1, h: 1, data: new Uint8Array(4) } } })).toThrow(/table "mix" is reserved/)
    // A scoped pass declares `uniform uint sN_scope[8]`; a table of that name would be declared twice and fail to compile.
    for (const name of ["scope", "seed", "src", "in", "p0", "p12"]) expect(() => registerStage({ ...ok, tables: { [name]: { w: 1, h: 1, data: new Uint8Array(4) } } }), name).toThrow(`table "${name}" is reserved`)
    expect(() => registerStage({ ...ok, tables: { "Bad-Name": { w: 1, h: 1, data: new Uint8Array(4) } } })).toThrow(/must be camelCase/)
    // A uniform named like a table is caught when the stage registers, not first at render time.
    expect(() => registerStage({ ...ok, uniforms: () => ({ lut: 1 }), tables: { lut: { w: 1, h: 1, data: new Uint8Array(4) } } })).toThrow('stage tabled: uniform "lut" is also a table\'s name')
    expect(stageByType("tabled")).toBeUndefined()
  })
})

describe("schema and catalog", () => {
  it("lists quantize with its params, and its class as depending on them", () => {
    const s = sceneJsonSchema() as { properties: { style: { items: { oneOf: { properties: Record<string, { const?: string; enum?: string[] }>; description: string }[] } } } }
    const q = s.properties.style.items.oneOf.find((b) => b.properties.type!.const === "quantize")!
    expect(Object.keys(q.properties)).toEqual(["type", "note", "mix", "quiet", "region", "layers", "exceptLayers", "roles", "ramp", "steps", "dither", "cell", "spread"])
    expect(q.properties.dither!.enum).toEqual(["none", "bayer4", "bayer8", "ign", "blue"])
    expect(q.description).toMatch(/by its params/)
    const c = describeCatalog().styleChain.stages.find((x) => x.type === "quantize")!
    expect(c.class).toEqual({ n: 6, name: "print at its defaults; it depends on its params" })
    expect(c.cost.raster).toBeGreaterThan(0)
  })
})
