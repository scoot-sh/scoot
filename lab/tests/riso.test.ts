// The riso style stage (chain/stages/riso.ts): its params, its class and
// what the validator makes of it in a chain, its passes and cost, its
// uniforms (lengths in design px, colors as roles), and the CPU mirror of its
// separation and composite (a print in the inks separates back to its
// coverages; Kubelka-Munk overprints mix subtractively). What it does to
// pixels in the browser (misregistration, the screens, grain, quiet, the
// same picture at two sizes, determinism, GPU against this mirror) is
// checked in the bake's browser by scripts/riso-check.cjs.
import { readFileSync } from "node:fs"
import { afterAll, beforeAll, describe, expect, it } from "vitest"
import { describeCatalog, validateSpec } from "../src/wallpaper/spec"
import { COST } from "../src/wallpaper/cost"
import { styleJob, chainReadsGbuffer } from "../src/wallpaper/chain/job"
import { classOf, stageByType } from "../src/wallpaper/chain/registry"
import { planChain, planCost, PASS_TAPS } from "../src/wallpaper/chain/plan"
import { planStage } from "../src/wallpaper/chain/validate"
import { declaredUniforms, renamed } from "../src/wallpaper/chain/glsl"
import { MAX_PRIMS, fitTone, mergeInks, primaries, print, printTaps, riso, separate, separationTaps } from "../src/wallpaper/chain/stages/riso"
import { registerFixtureStages } from "./chain/fixture-stages"

let off: () => void
beforeAll(() => (off = registerFixtureStages()))
afterAll(() => off())

const base = { version: 1, seed: 3, grain: 0, layers: [{ type: "sky" }, { type: "ridges" }] }
const styled = (style: unknown, extra: object = {}) => validateSpec({ ...base, ...extra, style })
const plan = (style: unknown, k = 1) => planChain(styled(style).spec!.style!.map(planStage), k)
const DUOTONE = { offset: 0, rotate: 0, grain: 0, screen: "none" }
const ROLES: Record<string, string> = { paper: "#f4efe4", blue: "#2a5bd7", accent: "#ff6b5a", yellow: "#f2c230", ink: "#1b2330", ground: "#141615", red: "#e0533f" }
const rgb = (h: string) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255) as [number, number, number]
const job = (style: unknown, w = 1920, h = 1080) => {
  const v = styled(style)
  if (!v.spec) throw new Error(v.errors.join("; "))
  return styleJob(v.spec.style!, {
    color: (c) => ROLES[c as string] ?? "#808080",
    x: () => 960,
    y: () => 540,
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
    gbuffer: null,
  })
}

describe("params", () => {
  it("is shipped, with its example valid", () => {
    expect(stageByType("riso")).toBe(riso)
    expect(styled([riso.example]).errors).toEqual([])
  })
  it("fills its defaults: the research's, in the land's dark ink and red, fitted to the inks' range", () => {
    expect(styled([{ type: "riso" }]).spec!.style![0]).toEqual({
      type: "riso",
      inks: ["ground", "red"],
      paper: "paper",
      offset: 2.5,
      rotate: 0.15,
      grain: 0.5,
      screen: "grain",
      cell: 1.5,
      tone: "fit",
      mixing: "km",
      mix: 1,
      quiet: 0.6,
    })
  })
  it("takes the research's example as written", () => {
    expect(styled([{ type: "riso", inks: ["blue", "accent"], paper: "paper", offset: 2.5, rotate: 0.15, grain: 0.5, screen: "grain", mixing: "km" }]).errors).toEqual([])
  })
  it("refuses params out of range, a fourth ink, no ink, an unknown screen and a hex color", () => {
    expect(styled([{ type: "riso", offset: 9 }]).errors[0]).toMatch(/^style\[0\]\.offset: /)
    expect(styled([{ type: "riso", rotate: 1.5 }]).errors[0]).toMatch(/^style\[0\]\.rotate: /)
    expect(styled([{ type: "riso", grain: -0.1 }]).errors[0]).toMatch(/^style\[0\]\.grain: /)
    expect(styled([{ type: "riso", cell: 0.5 }]).errors[0]).toMatch(/^style\[0\]\.cell: /)
    expect(styled([{ type: "riso", inks: ["blue", "accent", "yellow", "red"] }]).errors[0]).toMatch(/^style\[0\]\.inks: /)
    expect(styled([{ type: "riso", inks: [] }]).errors[0]).toMatch(/^style\[0\]\.inks: /)
    expect(styled([{ type: "riso", screen: "lines" }]).errors[0]).toMatch(/^style\[0\]\.screen: /)
    expect(styled([{ type: "riso", mixing: "add" }]).errors[0]).toMatch(/^style\[0\]\.mixing: /)
    expect(styled([{ type: "riso", inks: ["#0000ff"] }]).errors[0]).toMatch(/^style\[0\]\.inks: /)
    expect(styled([{ type: "riso", paper: "#ffffff" }]).errors[0]).toMatch(/^style\[0\]\.paper: /)
  })
  it("takes one ink (a mono plate), a mix of roles, and a layer scope", () => {
    expect(styled([{ type: "riso", inks: ["ink"] }]).errors).toEqual([])
    expect(styled([{ type: "riso", inks: [{ mix: ["blue", "ink"], t: 0.3 }, "accent"] }]).errors).toEqual([])
    expect(styled([{ type: "riso", layers: ["ridges"] }]).errors).toEqual([])
  })
})

describe("class: print, 6", () => {
  it("sits at class 6 at any params", () => {
    for (const p of [riso.example, { ...riso.example, ...DUOTONE }]) expect(classOf(riso, p as never)).toBe(6)
  })
  it("adds noise with a screen or grain, and none as a duotone", () => {
    const filled = (p: object) => styled([{ type: "riso", ...p }]).spec!.style![0]!
    expect(riso.addsNoise!(filled({}))).toBe(true)
    expect(riso.addsNoise!(filled({ screen: "none" }))).toBe(true)
    expect(riso.addsNoise!(filled({ grain: 0 }))).toBe(true)
    expect(riso.addsNoise!(filled(DUOTONE))).toBe(false)
  })
  it("follows tone, line, material and lens stages", () => {
    // Each at its cheapest, so the chain is about order, not the raster budget.
    expect(styled([{ type: "quantize", roles: ["ink", "paper"], dither: "none" }, { type: "idedge" }, { type: "paper", shadow: 0, edge: 0, fiber: 0 }, { type: "film", bloom: 0, halation: 0, grain: 0 }, { type: "riso", ...DUOTONE }]).errors).toEqual([])
  })
  it("refuses a second print stage", () => {
    expect(styled([{ type: "riso" }, { type: "quantize", roles: ["ink", "paper"], dither: "blue" }]).errors).toContain(
      "style[1]: `quantize` is a second print stage after style[0] `riso`: a chain takes one (two screens moiré)",
    )
  })
  it("refuses a stage of an earlier class after it, naming the move", () => {
    expect(styled([{ type: "riso" }, { type: "paper" }]).errors).toEqual([
      "style[1]: `paper` (material) comes after style[0] `riso` (print): the order is paint, tone, line, material, lens, print, grain; move `paper` before `riso`",
    ])
  })
  it("keeps one noise source: refused beside film grain or the spec's grain, unless it is a duotone", () => {
    expect(styled([{ type: "riso" }, { type: "film", bloom: 0, halation: 0, vignette: 0, grain: 0.05 }]).errors.some((e) => /adds noise, and so does/.test(e))).toBe(true)
    expect(styled([{ type: "riso", ...DUOTONE }, { type: "film", bloom: 0, halation: 0, vignette: 0, grain: 0.05 }]).errors).toEqual([])
    expect(styled([{ type: "riso" }], { grain: 0.02 }).errors).toEqual(['grain: must be 0 when a style stage adds noise (style[0] `riso`): set "grain": 0'])
    expect(styled([{ type: "riso", ...DUOTONE }], { grain: 0.02 }).errors).toEqual([])
  })
  it("fits over the example scene, and after a vignette-only film, in order and in budget", () => {
    const scene = JSON.parse(readFileSync(new URL("../src/scenes/riso-hills.scene.json", import.meta.url), "utf8"))
    expect(validateSpec(scene).errors).toEqual([])
    expect(validateSpec({ ...scene, style: [{ type: "film", bloom: 0, halation: 0, grain: 0, vignette: 0.1 }, ...scene.style] }).errors).toEqual([])
  })
  it("with paper and a blooming film over the example scene, is over the raster budget (and says so)", () => {
    const scene = JSON.parse(readFileSync(new URL("../src/scenes/riso-hills.scene.json", import.meta.url), "utf8"))
    const errors = validateSpec({ ...scene, style: [{ type: "paper" }, { type: "film", grain: 0 }, ...scene.style] }).errors
    expect(errors).toEqual([expect.stringMatching(/^layers: too slow to rasterize: .*the style chain/)])
  })
})

describe("passes and cost", () => {
  it("reads no G-buffer unless scoped", () => {
    expect(riso.gbuffer).toBeUndefined()
    expect(chainReadsGbuffer(styled([{ type: "riso" }]).spec!.style!)).toBe(false)
    expect(plan([{ type: "riso" }]).gbuffer).toBe(false)
    expect(plan([{ type: "riso", layers: "solid" }]).gbuffer).toBe(true)
  })
  it("draws two full-scale passes, a separation and a print, the same count at every size", () => {
    expect(plan([{ type: "riso" }]).passes.map((p) => p.scale)).toEqual([1, 1])
    expect(plan([{ type: "riso" }], 2).passes).toHaveLength(2)
    // A point stage before it is a pass of its own; riso's passes follow.
    expect(plan([{ type: "quantize", roles: ["ink", "paper"], dither: "none" }, { type: "riso" }]).passes).toHaveLength(3)
  })
  it("prices its taps by inks, grain and screen", () => {
    const p = (o: object) => styled([{ type: "riso", ...o }]).spec!.style![0]! as never
    expect(separationTaps(3)).toBeGreaterThan(separationTaps(1))
    expect(printTaps(p({ inks: ["blue", "accent", "yellow"] }), 3)).toBeGreaterThan(printTaps(p({}), 2))
    expect(printTaps(p({ grain: 0 }), 2)).toBeLessThan(printTaps(p({}), 2))
    expect(printTaps(p({ screen: "none" }), 2)).toBeLessThan(printTaps(p({}), 2))
    // The primaries are mixed once per job, on the CPU: km costs the shader nothing more than multiply.
    expect(printTaps(p({ mixing: "multiply" }), 2)).toBe(printTaps(p({}), 2))
    const passes = plan([{ type: "riso" }]).passes
    expect(passes[0]!.taps).toBe(separationTaps(2) + PASS_TAPS)
    expect(passes[1]!.taps).toBe(printTaps(p({}), 2) + PASS_TAPS + 1)
  })
  it("costs its passes in the raster budget", () => {
    const cost = planCost(plan([{ type: "riso" }]))
    const taps = plan([{ type: "riso" }]).passes.reduce((a, x) => a + x.taps, 0)
    expect(cost).toBeCloseTo(COST.styleBase + taps * COST.styleTap, 6)
    expect(styled([{ type: "riso" }]).raster - styled([]).raster).toBeCloseTo(cost, 6)
  })
  it("is described in the catalog as print", () => {
    const entry = (describeCatalog() as { styleChain: { stages: { type: string; class: { n: number } }[] } }).styleChain.stages.find((s) => s.type === "riso")!
    expect(entry.class.n).toBe(6)
  })
})

describe("uniforms", () => {
  it("passes lengths in design px at every output size (the shader scales them by uK)", () => {
    for (const [w, h] of [
      [1920, 1080],
      [2560, 1440],
      [3840, 2160],
    ]) {
      const u = job([{ type: "riso", offset: 4, cell: 3 }], w, h).stages[0]!.uniforms
      expect([u.offset, u.cell, u.center]).toEqual([4, 3, [960, 540]])
    }
  })
  it("turns rotate from degrees to radians, and names the screen by index", () => {
    const u = job([{ type: "riso", rotate: 0.5, screen: "dots" }]).stages[0]!.uniforms
    expect(u.rotate).toBeCloseTo((0.5 * Math.PI) / 180, 12)
    expect(u.screen).toBe(1)
  })
  it("resolves the inks and the paper to the print's primaries (paper, each ink, every overprint), padded to the GLSL's eight corners", () => {
    const u = job([{ type: "riso", inks: ["ink"], mixing: "multiply" }]).stages[0]!.uniforms
    expect(u.n).toBe(1)
    const prim = u.prim as number[]
    expect(prim.length).toBe(MAX_PRIMS * 3)
    const lin = (v: number) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)
    expect(prim.slice(0, 3).map((v, i) => v - lin(rgb(ROLES.paper!)[i]!)).every((d) => Math.abs(d) < 1e-9)).toBe(true)
    expect(prim.slice(3, 6).map((v, i) => v - lin(rgb(ROLES.ink!)[i]!)).every((d) => Math.abs(d) < 1e-9)).toBe(true)
    // Corners naming an ink past the first repeat the primary without it (the GLSL's model is trilinear over all eight).
    for (let m = 2; m < MAX_PRIMS; m++) expect(prim.slice(m * 3, m * 3 + 3)).toEqual(prim.slice((m & 1) * 3, (m & 1) * 3 + 3))
    expect((job([{ type: "riso", inks: ["blue", "accent", "yellow"] }]).stages[0]!.uniforms.prim as number[]).every((v) => Number.isFinite(v) && v >= 0 && v <= 1)).toBe(true)
  })
  it("gives exactly the uniforms its GLSL declares, across its two passes", () => {
    const u = job([{ type: "riso" }]).stages[0]!.uniforms
    const passes = riso.passes(styled([{ type: "riso" }]).spec!.style![0]! as never, 1)
    const declared = new Set(passes.flatMap((p) => declaredUniforms(renamed(p.glsl, "s0_")).map((n) => n.slice(3))))
    // The sources, and the blue-noise screen (a table the runner uploads once, not a uniform value).
    for (const n of ["src", "in", "blue"]) declared.delete(n)
    expect(Object.keys(u).sort()).toEqual([...declared].sort())
  })
})

describe("the separation and the composite (CPU mirror)", () => {
  const paper = rgb(ROLES.paper!)
  const blue = rgb(ROLES.blue!)
  const coral = rgb(ROLES.accent!)
  const yellow = rgb(ROLES.yellow!)
  const close = (a: readonly number[], b: readonly number[], tol: number) => a.every((v, i) => Math.abs(v - b[i]!) <= tol)
  it("prints the paper where there is no ink, and each ink solid where it is alone (both mixings)", () => {
    for (const m of ["multiply", "km"] as const) {
      expect(close(print(paper, [blue, coral], [0, 0], m), paper, 2 / 255)).toBe(true)
      expect(close(print(paper, [blue, coral], [1, 0], m), blue, 2 / 255)).toBe(true)
      expect(close(print(paper, [blue, coral], [0, 1], m), coral, 2 / 255)).toBe(true)
    }
  })
  it("separates a print in the inks back to its coverages (the duotone round trip), in both mixings", () => {
    for (const m of ["multiply", "km"] as const)
      for (const cov of [
        [0, 0],
        [1, 0],
        [0, 1],
        [1, 1],
        [0.5, 0.25],
        [0.2, 0.8],
      ]) {
        const back = separate(print(paper, [blue, coral], cov, m), paper, [blue, coral], m)
        expect(close(back, cov, 0.02), `${m} ${cov} -> ${back}`).toBe(true)
      }
  })
  it("separates three inks back too", () => {
    const cov = [0.3, 0.6, 0.1]
    expect(close(separate(print(paper, [blue, coral, yellow], cov, "km"), paper, [blue, coral, yellow], "km"), cov, 0.03)).toBe(true)
  })
  it("overprints subtractively: blue over coral is darker than either, blue over yellow reads green in km", () => {
    const lum = (c: readonly number[]) => 0.2126 * c[0]! + 0.7152 * c[1]! + 0.0722 * c[2]!
    for (const m of ["multiply", "km"] as const) {
      const over = print(paper, [blue, coral], [1, 1], m)
      expect(lum(over)).toBeLessThan(Math.min(lum(blue), lum(coral)))
    }
    const green = print(paper, [blue, yellow], [1, 1], "km")
    expect(green[1]).toBeGreaterThan(green[0]! + 0.2)
    expect(green[1]).toBeGreaterThan(green[2]! + 0.05)
    // The spectra are not the RGB product.
    expect(close(green, print(paper, [blue, yellow], [1, 1], "multiply"), 0.02)).toBe(false)
  })
  it("averages its primaries by area: half of one ink is half way, in linear light, from the paper to the ink", () => {
    for (const m of ["multiply", "km"] as const) {
      const pr = primaries(paper, [blue], m)
      const lin = (v: number) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)
      const half = print(paper, [blue], [0.5], m).map(lin)
      expect(close(half, [0, 1, 2].map((c) => (pr[0]![c]! + pr[1]![c]!) / 2), 0.01)).toBe(true)
    }
  })
  it("fits the scene's range to the inks' with tone fit: black lands on the darkest overprint, white on the paper, grey in between", () => {
    const prims = primaries(paper, [blue, coral], "km")
    const dark = fitTone([0, 0, 0], prims, paper)
    expect(close(fitTone([1, 1, 1], prims, paper), paper, 1e-9)).toBe(true)
    // Black separates to solid ink on both plates (the darkest the inks print), white to none.
    expect(close(separate([0, 0, 0], paper, [blue, coral], "km", "fit"), [1, 1], 0.01)).toBe(true)
    expect(close(separate([1, 1, 1], paper, [blue, coral], "km", "fit"), [0, 0], 0.01)).toBe(true)
    // A dark scene keeps its steps: exact clips every near-black to the same solid print, fit tells them apart.
    const a = separate([0.05, 0.05, 0.05], paper, [blue, coral], "km", "fit")
    const b = separate([0.2, 0.2, 0.2], paper, [blue, coral], "km", "fit")
    expect(a[0]! + a[1]!).toBeGreaterThan(b[0]! + b[1]! + 0.1)
    expect(close(separate([0.05, 0.05, 0.05], paper, [blue, coral], "km"), separate([0.2, 0.2, 0.2], paper, [blue, coral], "km"), 0.02)).toBe(true)
    expect(dark.every((v) => v >= 0 && v <= 1)).toBe(true)
  })
  it("merges an ink that nearly repeats an earlier one onto its plate, and keeps distinct inks apart", () => {
    const off = (c: readonly number[], l: number) => [c[0]! + l / 255, c[1]! - l / 255, c[2]! - l / 255] as [number, number, number]
    expect(mergeInks([blue, coral, off(blue, 1)], paper).kept).toEqual([0, 1])
    expect(mergeInks([blue, coral, off(blue, 3)], paper).kept).toEqual([0, 1])
    expect(mergeInks([blue, coral, yellow], paper).kept).toEqual([0, 1, 2])
    // A lighter blue is alike (pulled toward blue's coverage), not merged.
    expect(mergeInks([blue, coral, rgb("#3366cc")], paper).kept).toEqual([0, 1, 2])
    // Near-blacks merge against a light paper (afterglow's ground, black and near); its accent and red do not.
    const ag = { paper: rgb("#f7f5f2"), ground: rgb("#010202"), black: rgb("#000000"), near: rgb("#050605"), red: rgb("#ff7a6b"), accent: rgb("#fd8c60") }
    expect(mergeInks([ag.ground, ag.red, ag.black], ag.paper).kept).toEqual([0, 1])
    expect(mergeInks([ag.near, ag.red, ag.ground], ag.paper).kept).toEqual([0, 1])
    expect(mergeInks([ag.accent, ag.red], ag.paper).kept).toEqual([0, 1])
    let s = 7
    const rnd = () => (s = (s * 1103515245 + 12345) % 2147483648) / 2147483648
    for (let i = 0; i < 50; i++) {
      const px: [number, number, number] = [rnd(), rnd(), rnd()]
      for (const tone of ["fit", "exact"] as const) {
        expect(separate(px, paper, [blue, coral, blue], "km", tone)).toEqual([...separate(px, paper, [blue, coral], "km", tone), 0])
        expect(separate(px, paper, [blue, blue, blue], "km", tone)).toEqual([...separate(px, paper, [blue], "km", tone), 0, 0])
      }
    }
    // A repeat does not print darker: a mid grey through three blues prints as one blue would.
    expect(separate([0.5, 0.5, 0.5], paper, [blue, off(blue, 1), off(blue, 1)], "km")).toEqual([...separate([0.5, 0.5, 0.5], paper, [blue], "km"), 0, 0])
    // The uniforms print the merged set: two plates.
    expect(job([{ type: "riso", inks: ["blue", "accent", "blue"] }]).stages[0]!.uniforms.n).toBe(2)
  })
  it("splits alike inks smoothly: along a gradient no ink's coverage jumps between neighbouring pixels", () => {
    const off = (c: readonly number[], l: number) => [c[0]! + l / 255, c[1]! - l / 255, c[2]! - l / 255] as [number, number, number]
    const ag = rgb("#f7f5f2")
    const sets: [string, [number, number, number], [number, number, number][]][] = [
      ["blue, accent and blue 5 levels off", paper, [blue, coral, off(blue, 5)]],
      ["blue, accent and a lighter blue", paper, [blue, coral, rgb("#3366cc")]],
      ["afterglow's ground, red and black", ag, [rgb("#010202"), rgb("#ff7a6b"), rgb("#000000")]],
      ["an accent, a red near it and blue", paper, [coral, rgb("#e3503c"), blue]],
      ["linen's blue and accent, and a red", paper, [rgb("#2f62a8"), rgb("#2f5596"), rgb("#e0533f")]],
    ]
    for (const [name, pp, inks] of sets) {
      let jumps = 0
      for (const tone of ["fit", "exact"] as const)
        for (const u of [0.1, 0.5, 0.9]) {
          let prev: number[] | null = null
          for (let x = 0; x < 320; x++) {
            const t = x / 319
            const px = [t, 0.3 + 0.6 * u * (1 - t), 1 - 0.7 * t].map((v) => Math.round(255 * v) / 255)
            const k = separate(px, pp, inks, "km", tone)
            if (prev && k.some((v, i) => Math.abs(v - prev![i]!) > 0.04)) jumps++
            prev = k
          }
        }
      expect([name, jumps]).toEqual([name, 0])
    }
  })
  it("separates three inks to within a bounded distance of the best two of them, over random palettes", () => {
    const lin = (v: number) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)
    // The separation's own measure: distance in linear light, in levels.
    const miss = (px: readonly number[], pp: readonly number[], inks: number[][], m: "km" | "multiply") =>
      Math.hypot(...print(pp, inks, separate(px, pp, inks, m), m).map((v, c) => lin(v) - lin(px[c]!))) * 255
    let s = 11
    const rnd = () => (s = (s * 1103515245 + 12345) % 2147483648) / 2147483648
    const excess: number[] = []
    for (let p = 0; p < 100; p++) {
      const pp = [0.85 + 0.15 * rnd(), 0.85 + 0.15 * rnd(), 0.85 + 0.15 * rnd()]
      const inks = [0, 1, 2].map(() => [0.9 * rnd(), 0.9 * rnd(), 0.9 * rnd()])
      const pairs = [0, 1, 2].map((j) => inks.filter((_, i) => i !== j))
      for (const m of ["km", "multiply"] as const)
        for (let i = 0; i < 10; i++) {
          const px = [rnd(), rnd(), rnd()]
          excess.push(miss(px, pp, inks, m) - Math.min(...pairs.map((q) => miss(px, pp, q, m))))
        }
    }
    excess.sort((a, b) => a - b)
    // A fixed count of steps from no ink finds the nearest print for most pixels, not all, and the
    // pull between alike inks trades some accuracy for smoothness. Nine pixels in ten print within
    // a level of the best two inks' print (or nearer); the worst of these 2000 prints 23 levels
    // further (measured: 0.58 at the ninth tenth, 7.7 at the 99th hundredth).
    expect(excess[Math.floor(excess.length * 0.9)]).toBeLessThan(1)
    expect(excess[excess.length - 1]).toBeLessThan(30)
  })
  it("leaves a pixel the inks cannot reach at its nearest print, and prints nothing for an ink the paper's own color", () => {
    const cov = separate([0, 1, 0], paper, [blue, coral], "km")
    expect(cov.every((c) => c >= 0 && c <= 1)).toBe(true)
    expect(separate([1, 1, 1], paper, [blue, coral], "km")).toEqual([0, 0])
    const same = separate(blue, paper, [paper, blue], "multiply")
    expect(same.every(Number.isFinite)).toBe(true)
    expect(same[0]).toBe(0)
    expect(same[1]).toBeCloseTo(1, 2)
  })
})
