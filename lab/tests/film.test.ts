// The film style stage (chain/stages/film.ts): its params, its split class
// (lens parts at 5, grain at 7) and what the validator makes of it in a
// chain, its noise, its passes, cost and memory, and its uniforms (kernels in
// design px, the same picture at every output size). What it does to pixels
// (bloom over the threshold only, the halation rim, tonal grain, the
// vignette, quiet, determinism) is checked in the bake's browser by
// scripts/film-check.cjs.
import { afterAll, beforeAll, describe, expect, it } from "vitest"
import { describeCatalog, LIMITS, validateSpec } from "../src/wallpaper/spec"
import { styleJob } from "../src/wallpaper/chain/job"
import { allStages, classOf, lastClassOf, stageByType } from "../src/wallpaper/chain/registry"
import { planChain, peakTargetPixels } from "../src/wallpaper/chain/plan"
import { planStage, STYLE_LIMITS } from "../src/wallpaper/chain/validate"
import { film, filmKernel, LOOP_TAP, MAX_PAIRS, sigmaA, sigmaB } from "../src/wallpaper/chain/stages/film"
import { registerFixtureStages } from "./chain/fixture-stages"

let off: () => void
beforeAll(() => (off = registerFixtureStages()))
afterAll(() => off())

const base = { version: 1, seed: 3, grain: 0, layers: [{ type: "sky" }] }
const styled = (style: unknown, extra: object = {}) => validateSpec({ ...base, ...extra, style })
const ROLES: Record<string, string> = { horizon: "#c08060", red: "#d04040", ink: "#101418", paper: "#f2ede4" }
const FOCUS = { x: 1280, y: 600 }
const job = (style: unknown, w = 1920, h = 1080) => {
  const v = styled(style)
  if (!v.spec) throw new Error(v.errors.join("; "))
  return styleJob(v.spec.style!, {
    color: (c) => ROLES[c as string] ?? "#808080",
    x: (p) => (p === "focus" ? FOCUS.x : 0),
    y: (p) => (p === "focus" ? FOCUS.y : 0),
    W: 1920,
    H: (h * 1920) / w,
    bar: 0,
    w,
    h,
    seed: 3,
    layers: [{ type: "sky", solid: true }],
    gbuffer: null,
  })
}
const lensOnly = { type: "film", grain: 0 }
const grainOnly = { type: "film", bloom: 0, halation: 0, vignette: 0, grain: 0.05 }
const plan = (style: unknown, k = 1) => planChain(styled(style).spec!.style!.map(planStage), k)

describe("params", () => {
  it("is shipped, with its example valid", () => {
    expect(stageByType("film")).toBe(film)
    expect(styled([film.example]).errors).toEqual([])
  })
  it("fills the research's defaults", () => {
    expect(styled([{ type: "film" }]).spec!.style![0]).toEqual({
      type: "film",
      bloom: 0.35,
      threshold: 0.72,
      radius: 0.6,
      halation: 0.25,
      halationColor: "horizon",
      grain: 0.05,
      grainSize: 1.2,
      vignette: 0.08,
      mix: 1,
      quiet: 0.6,
    })
  })
  it("refuses values out of range, a hex color and an unknown param", () => {
    const e = (p: object) => styled([{ type: "film", ...p }]).errors
    expect(e({ bloom: 1.5 })).toEqual(["style[0].bloom: must be 0 to 1"])
    expect(e({ threshold: -0.1 })).toEqual(["style[0].threshold: must be 0 to 1"])
    expect(e({ radius: 2 })).toEqual(["style[0].radius: must be 0 to 1"])
    expect(e({ halation: -1 })).toEqual(["style[0].halation: must be 0 to 1"])
    expect(e({ grain: 0.3 })).toEqual(["style[0].grain: must be 0 to 0.2"])
    expect(e({ grainSize: 0.2 })).toEqual(["style[0].grainSize: must be 0.5 to 4"])
    expect(e({ vignette: 0.6 })).toEqual(["style[0].vignette: must be 0 to 0.5"])
    expect(e({ halationColor: "#ff0000" })[0]).toMatch(/^style\[0\]\.halationColor: must be a role/)
    expect(e({ halationColor: "none" })[0]).toMatch(/^style\[0\]\.halationColor: /)
    expect(e({ glsl: "x" })[0]).toMatch(/^style\[0\]\.glsl: unknown param for film/)
  })
  it("takes a role or a mix of two for its halation", () => {
    expect(styled([{ type: "film", halationColor: "red" }]).errors).toEqual([])
    expect(styled([{ type: "film", halationColor: { mix: ["red", "horizon"], t: 0.5 } }]).errors).toEqual([])
  })
})

describe("class: lens parts at 5, grain at 7", () => {
  const p = (o: object) => styled([{ type: "film", ...o }]).spec!.style![0]!
  it("is a lens stage that runs through grain when it has both", () => {
    expect(classOf(film, p({}))).toBe(5)
    expect(lastClassOf(film, p({}))).toBe(7)
  })
  it("is a lens stage alone with grain 0, and a grain stage alone with only grain", () => {
    expect([classOf(film, p(lensOnly)), lastClassOf(film, p(lensOnly))]).toEqual([5, 5])
    expect([classOf(film, p(grainOnly)), lastClassOf(film, p(grainOnly))]).toEqual([7, 7])
    // Every part at 0 changes nothing: a lens stage, so a lens film may follow it.
    const zero = p({ bloom: 0, halation: 0, vignette: 0, grain: 0 })
    expect([classOf(film, zero), lastClassOf(film, zero), film.addsNoise!(zero)]).toEqual([5, 5, false])
    expect(styled([{ type: "film", bloom: 0, halation: 0, vignette: 0, grain: 0 }, lensOnly]).errors).toEqual([])
    // A vignette is optics: lens.
    expect(classOf(film, p({ ...grainOnly, vignette: 0.1 }))).toBe(5)
  })
  it("takes lens and line stages before it, and lens stages after a lens-only film", () => {
    expect(styled([{ type: "invert" }, { type: "boxblur" }, film.example]).errors).toEqual([])
    expect(styled([lensOnly, { type: "boxblur" }]).errors).toEqual([])
  })
  it("refuses a print stage after its grain, naming the order and the split that fixes it", () => {
    expect(styled([{ type: "film" }, { type: "posterize" }]).errors).toEqual([
      "style[1]: `posterize` (print) comes after style[0] `film` (lens through grain): the order is paint, tone, line, material, lens, print, grain; split `film`: give it grain 0 and end the chain with a second `film` that has only grain (bloom, halation and vignette 0)",
    ])
    // The split is valid: lens, print, grain.
    expect(styled([lensOnly, { type: "posterize" }, grainOnly]).errors).toEqual([])
  })
  it("before a dither, which adds noise of its own, offers grain 0 rather than a split", () => {
    const dots = { type: "quantize", roles: ["ink", "paper"], dither: "blue" }
    expect(styled([{ type: "film" }, dots]).errors).toContain(
      "style[1]: `quantize` (print) comes after style[0] `film` (lens through grain): the order is paint, tone, line, material, lens, print, grain; give `film` grain 0 (another stage adds noise of its own, and a chain keeps one noise source)",
    )
    // The fix it offers is valid; the split would not be (two noise sources).
    expect(styled([lensOnly, dots]).errors).toEqual([])
    expect(styled([lensOnly, dots, grainOnly]).errors).toEqual(["style[2]: `film` adds noise, and so does style[1] `quantize`: keep one (two noise sources double the grain)"])
  })
  it("never advises moving a stage that belongs between the film's parts before the film", () => {
    // A print stage moved ahead of a lens one would break the order the other way.
    for (const follower of [{ type: "posterize" }, { type: "quantize", roles: ["ink", "paper"], dither: "blue" }, { type: "quantize", roles: ["ink", "paper"] }])
      for (const e of styled([{ type: "film" }, follower]).errors) expect(e).not.toMatch(/move `\w+` before `film`/)
  })
  it("offers no split to a stage that belongs before the film's lens part", () => {
    expect(styled([{ type: "film" }, { type: "invert" }]).errors).toEqual([
      "style[1]: `invert` (tone) comes after style[0] `film` (lens through grain): the order is paint, tone, line, material, lens, print, grain; move `invert` before `film`",
    ])
  })
  it("never offers a move that would leave two films out of order the other way, naming the film to change by place", () => {
    const head = "style[1]: `film` (lens) comes after style[0] `film` (lens through grain): the order is paint, tone, line, material, lens, print, grain; "
    const drop = "give style[0] grain 0 (another stage adds noise of its own, and a chain keeps one noise source)"
    for (const [a, b] of [[{}, {}], [{}, { grain: 0.2 }], [{ grain: 0.2 }, {}]]) expect(styled([{ type: "film", ...a }, { type: "film", ...b }]).errors).toContain(head + drop)
  })
  it("moves a film before a print stage only with its grain split off or dropped", () => {
    const head = (t: string) => `style[1]: \`film\` (lens) comes after style[0] \`${t}\` (print): the order is paint, tone, line, material, lens, print, grain; move \`film\` before \`${t}\` and `
    const split = "split `film`: give it grain 0 and end the chain with a second `film` that has only grain (bloom, halation and vignette 0)"
    const drop = "give `film` grain 0 (another stage adds noise of its own, and a chain keeps one noise source)"
    expect(styled([{ type: "posterize" }, { type: "film" }]).errors).toEqual([head("posterize") + split])
    expect(styled([{ type: "quantize", roles: ["ink", "paper"] }, { type: "film", grain: 0.2 }]).errors).toContain(head("quantize") + drop)
    expect(styled([{ type: "quantize", roles: ["ink", "paper"], dither: "blue" }, { type: "film" }]).errors).toContain(head("quantize") + drop)
  })
  it("leaves out a split that would go over the pass budget", () => {
    // Splitting the first film would make 13 passes: only the move is offered.
    expect(styled([{ type: "film" }, { type: "film", grain: 0 }]).errors).toEqual([
      "style[1]: `film` (lens) comes after style[0] `film` (lens through grain): the order is paint, tone, line, material, lens, print, grain; move style[1] before style[0]",
    ])
    const split = styled([{ type: "film", grain: 0 }, { type: "film", grain: 0 }, { type: "film", bloom: 0, halation: 0, vignette: 0 }])
    expect(split.errors.some((e) => /shader passes/.test(e))).toBe(true)
  })
  it("names two films by their places", () => {
    expect(styled([grainOnly, lensOnly]).errors).toEqual(["style[1]: `film` (lens) comes after style[0] `film` (grain): the order is paint, tone, line, material, lens, print, grain; move style[1] before style[0]"])
  })
  it("refuses a lens stage after its grain, and itself after a print stage", () => {
    // boxblur is the film's own first class, so moving it before the film is a fix too.
    expect(styled([{ type: "film" }, { type: "boxblur" }]).errors).toContain(
      "style[1]: `boxblur` (lens) comes after style[0] `film` (lens through grain): the order is paint, tone, line, material, lens, print, grain; move `boxblur` before `film`, or split `film`: give it grain 0 and end the chain with a second `film` that has only grain (bloom, halation and vignette 0)",
    )
    expect(styled([{ type: "posterize" }, lensOnly]).errors).toEqual([
      "style[1]: `film` (lens) comes after style[0] `posterize` (print): the order is paint, tone, line, material, lens, print, grain; move `film` before `posterize`",
    ])
    // A grain-only film is class 7: it may follow a print stage.
    expect(styled([{ type: "posterize" }, grainOnly]).errors).toEqual([])
  })
})

// Every fix an ordering error offers must work: the property below reads each
// suggestion as a user would, applies it to the chain, and checks the result.
type Raw = Record<string, unknown>
const ORDER_ERROR = /^style\[(\d+)\]: `\w+` \(\w+\) comes after style\[(\d+)\] `\w+` \([^)]*\): the order is [a-z, ]+; (.*)$/
const SPLIT_TAIL = ": give it grain 0 and end the chain with a second `film` that has only grain (bloom, halation and vignette 0)"
const NOISE_ERROR = /adds noise, and so does/

/** The stage a suggestion names: `type` (it must be the only one) or style[i]. */
function refer(chain: readonly Raw[], ref: string): Raw {
  const at = /^style\[(\d+)\]$/.exec(ref)
  if (at) return chain[Number(at[1])]!
  const type = /^`(\w+)`$/.exec(ref)?.[1]
  const hits = chain.filter((s) => s.type === type)
  if (hits.length !== 1) throw new Error(`"${ref}" names ${hits.length} stages`)
  return hits[0]!
}

/** A suggestion applied to `chain`: "move X before Y", optionally "and" a fix, or a fix alone. */
function apply(chain: readonly Raw[], advice: string): Raw[] {
  let out = [...chain]
  let rest = advice
  let move: [Raw, Raw] | null = null
  const m = /^move (`\w+`|style\[\d+\]) before (`\w+`|style\[\d+\])(?: and (.*))?$/.exec(advice)
  if (m) {
    move = [refer(chain, m[1]!), refer(chain, m[2]!)]
    rest = m[3] ?? ""
  }
  const swap = (from: Raw, to: Raw) => {
    out = out.map((s) => (s === from ? to : s))
    if (move) move = [move[0] === from ? to : move[0], move[1] === from ? to : move[1]]
  }
  if (rest) {
    const split = new RegExp(`^split (\`\\w+\`|style\\[\\d+\\])${SPLIT_TAIL.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")}$`).exec(rest)
    const drop = /^give (`\w+`|style\[\d+\]) grain 0 \([^)]*\)$/.exec(rest)
    if (split) {
      const x = refer(chain, split[1]!)
      swap(x, { ...x, grain: 0 })
      out.push({ type: "film", bloom: 0, halation: 0, vignette: 0, grain: x.grain ?? film.params.grain!.default, grainSize: x.grainSize ?? film.params.grainSize!.default })
    } else if (drop) {
      const x = refer(chain, drop[1]!)
      swap(x, { ...x, grain: 0 })
    } else throw new Error(`cannot read the suggestion "${rest}"`)
  }
  if (move) {
    const [x, y] = move
    out = out.filter((s) => s !== x)
    out.splice(out.indexOf(y), 0, x)
  }
  return out
}

describe("every fix an ordering error offers", () => {
  const films: Raw[] = [{ type: "film" }, { type: "film", grain: 0 }, { type: "film", bloom: 0, halation: 0, vignette: 0 }, { type: "film", grain: 0.2 }]
  // Each registered stage's example and the single stages of its fuzz chains, where they validate alone.
  // Built in the tests: the fixture stages register in beforeAll.
  const others = () =>
    allStages()
      .flatMap((d) => [d.example as Raw, ...Object.values(d.fuzz ?? {}).flatMap((c) => c.filter((s) => s.type === d.type) as Raw[])])
      .filter((s) => styled([s]).errors.length === 0)
  it("covers films against every registered stage", () => {
    expect(new Set(others().map((s) => s.type))).toEqual(new Set(allStages().map((d) => d.type).filter((t) => t !== "broken")))
  })
  it("leaves a chain in order, with no error the chain did not already have", () => {
    const bad: string[] = []
    let tried = 0
    const pairs = [...films, ...others()].flatMap((o) => films.flatMap((f) => [[f, o], [o, f]]))
    for (const chain of pairs) {
      const before = styled(chain).errors
      for (const e of before) {
        const m = ORDER_ERROR.exec(e)
        if (!m) continue
        for (const advice of m[3]!.split(", or ")) {
          tried++
          let after: string[]
          try {
            after = styled(apply(chain, advice)).errors
          } catch (x) {
            after = [String((x as Error).message)]
          }
          // Two noise sources do not depend on order: a chain that had them may keep them.
          const left = after.filter((a) => !(NOISE_ERROR.test(a) && before.some((b) => NOISE_ERROR.test(b))))
          if (left.length) bad.push(`${JSON.stringify(chain)}: "${advice}" -> ${left.join(" | ")}`)
        }
      }
    }
    expect(tried).toBeGreaterThan(20)
    expect(bad).toEqual([])
  })
})

describe("noise", () => {
  it("adds noise only with grain over 0", () => {
    expect(film.addsNoise!({ ...film.example, grain: 0.05 })).toBe(true)
    expect(film.addsNoise!({ ...film.example, grain: 0 })).toBe(false)
  })
  it("is refused with the top-level grain or another noise stage, and allowed with grain 0", () => {
    expect(validateSpec({ version: 1, layers: [{ type: "sky" }], style: [{ type: "film" }] }).errors).toEqual(['grain: must be 0 when a style stage adds noise (style[0] `film`); the default is 0.04: set "grain": 0'])
    expect(styled([{ type: "film" }], { grain: 0.03 }).errors).toEqual(['grain: must be 0 when a style stage adds noise (style[0] `film`): set "grain": 0'])
    expect(styled([{ type: "quantize", roles: ["ink", "paper"], dither: "blue" }, grainOnly]).errors).toEqual(["style[1]: `film` adds noise, and so does style[0] `quantize`: keep one (two noise sources double the grain)"])
    expect(styled([lensOnly], { grain: 0.03 }).errors).toEqual([])
  })
})

describe("passes, cost and memory", () => {
  it("draws a half-scale bright pass and blur, a quarter-scale wide blur and a full-scale composite", () => {
    expect(plan([lensOnly]).passes.map((p) => p.scale)).toEqual([0.5, 0.5, 0.5, 0.25, 0.25, 1])
  })
  it("is one full-scale pass without bloom and halation", () => {
    expect(plan([grainOnly]).passes.map((p) => p.scale)).toEqual([1])
    expect(plan([{ ...grainOnly, grain: 0, vignette: 0.2 }]).passes).toHaveLength(1)
  })
  it("keeps its pass count at every output size, whatever its radius", () => {
    for (const radius of [0, 0.6, 1]) for (const k of [0.25, 1, 4 / 3, 2]) expect(plan([{ ...lensOnly, radius }], k).passes).toHaveLength(6)
  })
  it("takes more taps at a wider radius and a larger output, up to its cap", () => {
    const taps = (radius: number, k: number) => plan([{ ...lensOnly, radius }], k).passes.reduce((s, p) => s + p.taps, 0)
    expect(taps(1, 1)).toBeGreaterThan(taps(0, 1))
    expect(taps(0.6, 2)).toBeGreaterThan(taps(0.6, 1))
    const most = plan([{ ...lensOnly, radius: 1 }], 8).passes
    for (const p of most.slice(1, 5)) expect(p.taps).toBeLessThanOrEqual(LOOP_TAP * (1 + 2 * MAX_PAIRS) + 2)
  })
  it("fits the raster budget with room for the scene, and two lens films fill the pass budget", () => {
    const v = styled([{ type: "film", radius: 1 }])
    expect(v.errors).toEqual([])
    // The widest film leaves about half the raster budget to the scene (sky included).
    expect(v.raster).toBeLessThan(LIMITS.raster * 0.55)
    expect(styled([lensOnly, lensOnly]).errors).toEqual([])
    expect(plan([lensOnly, lensOnly]).passes).toHaveLength(STYLE_LIMITS.stylePasses)
    expect(styled([lensOnly, lensOnly, { type: "boxblur" }]).errors[0]).toMatch(/shader passes after merging, the budget is 12/)
  })
  it("holds its half- and quarter-scale targets at their own size", () => {
    const [w, h] = [3840, 2160]
    const px = peakTargetPixels(plan([lensOnly], 2), w, h)
    // Two half-size targets live at once (the bright pass and a blur), two quarter-size, one full.
    expect(px).toBe(2 * (w / 2) * (h / 2) + 2 * (w / 4) * (h / 4) + w * h)
  })
  it("is described in the catalog with its class span", () => {
    const entry = (describeCatalog() as { styleChain: { stages: { type: string; class: { n: number; through?: { n: number } } }[] } }).styleChain.stages.find((s) => s.type === "film")!
    expect(entry.class.n).toBe(5)
    expect(entry.class.through?.n).toBe(7)
  })
})

describe("uniforms", () => {
  it("gives the halation role as sRGB and the vignette's center at the focus", () => {
    const u = job([{ type: "film", halationColor: "red" }]).stages[0]!.uniforms
    expect(u.halo).toEqual([0xd0 / 255, 0x40 / 255, 0x40 / 255])
    expect(u.focus).toEqual([FOCUS.x, FOCUS.y])
    // The farthest corner from the focus is (0, 0): the vignette reaches its full strength there.
    expect(u.far).toBeCloseTo(Math.hypot(FOCUS.x, FOCUS.y), 9)
  })
  it("normalizes each blur: its center weight and both sides of every pair sum to 1", () => {
    for (const sigma of [0.3, 1, 3.2, 12, 60]) {
      const k = filmKernel(sigma)
      expect(k.n).toBeGreaterThanOrEqual(1)
      expect(k.n).toBeLessThanOrEqual(MAX_PAIRS)
      expect(k.w[0]! + 2 * k.w.slice(1, k.n + 1).reduce((a, b) => a + b, 0)).toBeCloseTo(1, 12)
      // Offsets run outward, and a pair's offset lies between its two texels.
      for (let i = 1; i <= k.n; i++) expect(k.off[i]!).toBeGreaterThan(k.off[i - 1]!)
    }
    // A pair's taps merge two texels in one bilinear read: offset 1..2 for the first.
    const k = filmKernel(3)
    expect(k.off[1]).toBeGreaterThan(1)
    expect(k.off[1]).toBeLessThan(2)
  })
  it("sizes its blurs and grain in design px, so a 2560 and a 3840 bake are the same picture", () => {
    const at = (w: number) => job([lensOnly], w, (w * 9) / 16).stages[0]!.uniforms
    for (const [w, k] of [
      [2560, 4 / 3],
      [3840, 2],
    ] as const) {
      const u = at(w)
      // Level A's sigma in half-scale texels, B's in quarter-scale ones: the design-px sigma times k times the scale.
      const a = filmKernel(sigmaA(0.6) * k * 0.5)
      const b = filmKernel(sigmaB(0.6) * k * 0.25)
      expect(u.nA).toBe(a.n)
      expect((u.offA as number[]).slice(0, a.n + 1)).toEqual(a.off.slice(0, a.n + 1))
      expect(u.nB).toBe(b.n)
      expect((u.wB as number[]).slice(0, b.n + 1)).toEqual(b.w.slice(0, b.n + 1))
    }
    // The grain's cell is in design px, not rounded to output px: the same cells at 1920, 2560 and 3840.
    for (const w of [1920, 2560, 3840]) expect(job([{ type: "film", grainSize: 1.2 }], w, (w * 9) / 16).stages[0]!.uniforms.size).toBe(1.2)
  })
  it("widens both levels with its radius", () => {
    expect(sigmaA(1)).toBeGreaterThan(sigmaA(0))
    expect(sigmaB(1)).toBeGreaterThan(sigmaB(0))
    expect(sigmaB(0)).toBeGreaterThan(sigmaA(1))
  })
  it("gives a one-pass film only the uniforms its pass declares", () => {
    const u = job([grainOnly]).stages[0]!.uniforms
    expect(Object.keys(u).sort()).toEqual(["bloom", "far", "focus", "grain", "halation", "halo", "mixB", "size", "threshold", "vignette"])
  })
})
