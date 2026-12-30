// The wallpaper generator: the scene spec's schema and validator (hostile
// input refused fast, never a throw), palette roles, the renderer, and a
// round trip spec → render → look.toml export → import.
import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs"
import { resolve } from "node:path"
import { describe, expect, it } from "vitest"
import { CATALOG, CHARS_PER_ELEMENT } from "../src/wallpaper/catalog"
import { derivePalette, ROLES } from "../src/wallpaper/palette"
import { composition, defaultGeometry, focusSpan, RENDER_LIMITS, renderSpec } from "../src/wallpaper/render"
import { describeCatalog, legacySpecFile, LIMITS, rasterCost, sceneJsonSchema, specFile, specHash, validateSpec } from "../src/wallpaper/spec"
import { canonicalJson } from "../src/wallpaper/grain"
import { COST } from "../src/wallpaper/cost"
import { bundleOf } from "../src/design"
import { presetByName, PRESETS } from "../src/tokens/presets"
import { addSceneLook, SCENE_LOOK } from "./scene-look"
import { exportLook, importLook } from "../src/tokens/toml"

// The shipped looks wear photos: the scene tests use a catalog look that wears one.
addSceneLook()

/** A scene with composition said explicitly, for the file-name and stand-in tests. */
const STAND_IN_SCENE: Record<string, unknown> = {
  version: 1,
  seed: 8,
  composition: "right",
  layers: [
    { type: "sky", stops: [[0, "sky-top"], [0.6, { mix: ["sky-mid", "glow"], t: 0.4 }], [1, "horizon"]] },
    { type: "sun", x: "focus", y: { at: "horizon", d: -0.1 }, r: 120 },
    { type: "waves", top: 0.8, bottom: 0.96 },
  ],
}

const dark = derivePalette({ background: "#1c1b1a", foreground: "#ece8e1", accent: "#d97a54", polarity: "dark" })
const light = derivePalette({ background: "#f7f2ea", foreground: "#1d2433", accent: "#2f5596", polarity: "light", terminal: ["#3b3833", "#c4462f", "#4f7a3a", "#a26f17", "#2f62a8", "#8e4d93", "#2b7a75"] })
const minimal = (layers: unknown[]) => ({ version: 1, seed: 1, layers })

describe("palette roles", () => {
  it("derives every role as a hex color, dark and light", () => {
    for (const p of [dark, light]) for (const r of ROLES) expect(p[r], r).toMatch(/^#[0-9a-f]{6}$/)
  })
  it("takes terminal hues when the look has them, synthesizes them otherwise", () => {
    expect(light.red).toBe("#c4462f")
    expect(light.cyan).toBe("#2b7a75")
    expect(dark.green).not.toBe(dark.red)
  })
})

describe("scene spec validator", () => {
  it("accepts every lab look's scene and fills defaults", () => {
    for (const p of PRESETS.filter((x) => x.look.lab?.["wallpaper-scene"])) {
      const r = validateSpec(p.look.lab!["wallpaper-scene"])
      expect(r.errors, p.name).toEqual([])
      expect(r.elements).toBeLessThanOrEqual(LIMITS.elements)
    }
    const r = validateSpec(minimal([{ type: "sun" }]))
    expect(r.spec!.layers[0]).toMatchObject({ type: "sun", r: 180, x: "focus" })
    expect(r.spec!.grain).toBe(0.04)
  })

  it("accepts every catalog example", () => {
    for (const p of CATALOG) expect(validateSpec(minimal([p.example])).errors, p.type).toEqual([])
  })

  it("refuses bad values with a path, never throws", () => {
    const bad: [unknown, string][] = [
      [null, "spec: must be an object"],
      ["{", "spec: not JSON"],
      [[], "spec: must be an object"],
      [{ version: 2, layers: [{ type: "sky" }] }, "version: must be 1"],
      [minimal([]), "layers: must be a non-empty array"],
      [minimal([{ type: "volcano" }]), "layers[0].type: must be one of"],
      [minimal([{ type: "stars", count: 1e6 }]), "layers[0].count: must be 0 to 600"],
      [minimal([{ type: "stars", count: 1.5 }]), "layers[0].count: must be a whole number"],
      [minimal([{ type: "sun", r: Number.NaN }]), "layers[0].r: must be a finite number"],
      [minimal([{ type: "sun", r: Infinity }]), "layers[0].r: must be a finite number"],
      [minimal([{ type: "sun", top: "#ff0000" }]), "layers[0].top: must be a role"],
      [minimal([{ type: "sun", top: { mix: ["sun", "nope"], t: 0.5 } }]), "layers[0].top: must be a role or"],
      [minimal([{ type: "sun", x: "left" }]), "layers[0].x: must be a number, one of"],
      [minimal([{ type: "sun", x: { at: "focus", d: 9 } }]), "layers[0].x: must be a fraction"],
      [minimal([{ type: "sun", wobble: 1 }]), "layers[0].wobble: unknown param for sun"],
      [minimal([{ type: "sky", stops: [[0.5, "sky-top"], [0.2, "horizon"]] }]), "stop offsets must not decrease"],
      [{ ...minimal([{ type: "sky" }]), pin: { "sky-top": "red" } }, "pin.sky-top: must be #rrggbb"],
      [{ ...minimal([{ type: "sky" }]), extra: 1 }, "extra: unknown key"],
      [{ ...minimal([{ type: "sky" }]), seed: -1 }, "seed: must be a whole number"],
      [{ ...minimal([{ type: "sky" }]), composition: "top" }, 'composition: must be "left", "center" or "right" (got "top"; absent means "right")'],
      [{ ...minimal([{ type: "sky" }]), composition: "Left" }, 'composition: must be "left", "center" or "right" (got "Left"'],
      [{ ...minimal([{ type: "sky" }]), composition: 1 }, 'composition: must be "left", "center" or "right" (got number'],
      [{ ...minimal([{ type: "sky" }]), composition: null }, 'composition: must be "left", "center" or "right" (got null'],
      [{ ...minimal([{ type: "sky" }]), composition: ["left"] }, 'composition: must be "left", "center" or "right" (got object'],
      [{ ...minimal([{ type: "sky" }]), composition: "x".repeat(5000) }, "composition: must be"],
    ]
    for (const [input, msg] of bad) {
      let r: ReturnType<typeof validateSpec> | undefined
      expect(() => (r = validateSpec(input))).not.toThrow()
      expect(r!.spec, msg).toBeNull()
      expect(r!.errors.join("\n"), msg).toContain(msg)
    }
  })

  it("refuses prototype keys at every level it reads", () => {
    for (const text of [
      '{"version":1,"layers":[{"type":"sky"}],"__proto__":{"x":1}}',
      '{"version":1,"layers":[{"type":"sky","__proto__":{"stops":1}}]}',
      '{"version":1,"layers":[{"type":"sky"}],"pin":{"__proto__":"#ffffff"}}',
      '{"version":1,"layers":[{"type":"sky","constructor":1}]}',
    ]) {
      const r = validateSpec(text)
      expect(r.spec, text).toBeNull()
      expect(r.errors.join(), text).toContain("refused key")
    }
    expect(({} as Record<string, unknown>).x).toBeUndefined()
  })

  it("refuses hostile sizes fast", () => {
    const t0 = performance.now()
    // Deep nesting in a param: refused by shape, without walking it.
    let deep: unknown = 1
    for (let i = 0; i < 100_000; i++) deep = { at: deep }
    expect(validateSpec(minimal([{ type: "sun", x: deep }])).spec).toBeNull()
    // Too many layers, too long, too heavy, too many filters.
    expect(validateSpec(minimal(Array.from({ length: LIMITS.layers + 1 }, () => ({ type: "sky" })))).errors[0]).toContain(`at most ${LIMITS.layers} layers`)
    expect(validateSpec("x".repeat(LIMITS.textChars + 1)).errors[0]).toContain("longer than")
    const heavy = validateSpec(minimal(Array.from({ length: 12 }, () => ({ type: "halftone", step: 6 }))))
    expect(heavy.errors.join()).toContain("too heavy")
    const blurry = validateSpec(minimal(Array.from({ length: LIMITS.filtered + 1 }, () => ({ type: "blob" }))))
    expect(blurry.errors.join()).toContain("blob, columns, aurora or shadowed")
    // A huge array where a stops list belongs.
    expect(validateSpec(minimal([{ type: "sky", stops: Array.from({ length: 1e5 }, () => [0, "sky-top"]) }])).spec).toBeNull()
    expect(performance.now() - t0).toBeLessThan(2000)
  })
})

describe("the raster budget", () => {
  // The reviewer's repros on PR #994: within every other limit, they stalled
  // the page 6 to 65 s per workspace switch under software raster.
  const big = (x = 0.5) => ({ type: "blob", x, y: 0.5, rx: 2400, ry: 2400, blur: 300 })
  const water = { type: "water", y: 0.3, mirror: 1, ripple: 2 }
  const raster = (layers: unknown[]) => validateSpec(minimal(layers))

  it("refuses twelve canvas-sized blobs, with or without water, saying why", () => {
    for (const layers of [Array.from({ length: 12 }, (_, i) => big(i / 12)), [...Array.from({ length: 12 }, (_, i) => big(i / 12)), water, water]]) {
      const r = raster(layers)
      expect(r.spec).toBeNull()
      expect(r.errors.join()).toContain("too slow to rasterize")
      expect(r.errors.join()).toContain(`the budget is ${LIMITS.raster}`)
    }
    expect(raster([...Array.from({ length: 12 }, () => big()), water, water]).raster).toBeGreaterThan(48)
  })
  // A layer's own cost: the spec's total less the canvas (the model is linear in its terms).
  const own = (layers: unknown[]) => {
    // Normalized layer by layer (an over-budget stack still has a cost).
    const full = layers.map((l) => validateSpec(minimal([l])).spec?.layers[0] ?? l) as Record<string, unknown>[]
    return rasterCost(full) - COST.base
  }
  const close = (v: number, want: number) => expect(Math.abs(v - want), `${v} vs ${want}`).toBeLessThan(0.011)

  it("weighs a blob by its blurred box, so size and blur count, capped at one canvas", () => {
    const one = (b: object) => own([{ type: "blob", x: 0.5, y: 0.5, ...b }])
    close(one({ rx: 2400, ry: 2400, blur: 300 }), COST.blur + COST.fill)
    expect(one({ rx: 20, ry: 20, blur: 10 })).toBeLessThan(0.01)
    expect(one({ rx: 300, ry: 300, blur: 50 })).toBeLessThan(one({ rx: 300, ry: 300, blur: 150 }))
    expect(one({ rx: 300, ry: 300, blur: 50 })).toBeLessThan(one({ rx: 600, ry: 600, blur: 50 }))
  })
  it("costs every primitive by what it paints, not only the filtered ones", () => {
    for (const p of CATALOG) {
      const layers = p.type === "shadowed" ? [{ type: "sky" }, { type: "shadowed" }] : [{ type: p.type }]
      const base = p.type === "shadowed" ? own([{ type: "sky" }]) : 0
      expect(own(layers) - base, p.type).toBeGreaterThan(0)
    }
    // Full-canvas paints, by kind.
    close(own([{ type: "sky" }]), COST.gradient)
    close(own([{ type: "glow", rx: 2400, ry: 2400 }]), COST.gradient)
    close(own([{ type: "pattern", fade: "none" }]), COST.pattern)
    close(own([{ type: "texture" }]), COST.noise)
  })
  it("counts a pattern's fade as a mask over the whole canvas, holding a gradient", () => {
    const plain = own([{ type: "pattern", fade: "none" }])
    for (const fade of ["up", "down", "center"]) close(own([{ type: "pattern", fade }]) - plain, COST.mask + COST.gradient)
    // Below a height: the pattern costs its share, the mask the whole canvas.
    close(own([{ type: "pattern", fade: "none", below: 0.5 }]), COST.pattern / 2)
    close(own([{ type: "pattern", fade: "up", below: 0.5 }]), COST.pattern / 2 + COST.mask + COST.gradient)
  })
  it("counts a sun's halo, bands (a canvas mask) and halftone (a clipped, faded group of dots)", () => {
    const sun = (o: object) => own([{ type: "sun", r: 600, halo: 0, bands: 0, halftone: "none", ...o }])
    const disc = sun({})
    close(disc, COST.gradient * (1200 / 1920))
    close(sun({ halo: 6 }) - disc, COST.gradient)
    expect(sun({ bands: 14 }) - disc).toBeGreaterThanOrEqual(COST.mask - 1e-9)
    expect(sun({ halftone: "accent" }) - disc).toBeGreaterThanOrEqual(2 * COST.layer * (1200 / 1920))
    // A small sun's bands still mask the whole canvas: what was measured.
    expect(own([{ type: "sun", r: 40, halo: 0, bands: 6 }])).toBeGreaterThanOrEqual(COST.mask - 1e-9)
  })
  it("counts ridges as land fills plus a mist gradient between each pair", () => {
    const ridges = (o: object) => own([{ type: "ridges", count: 8, top: 0, amp: 500, ...o }])
    close(ridges({ mist: 0 }), 8 * COST.fill)
    close(ridges({ mist: 1 }), 8 * COST.fill + 7 * COST.gradient)
    // Low ridges cover less of the canvas.
    expect(ridges({ top: 0.8, amp: 10, mist: 1 })).toBeLessThan(ridges({ mist: 1 }) / 3)
  })
  it("costs a glow by its box, a halftone by its dots, rings by their strokes", () => {
    expect(own([{ type: "glow", rx: 100, ry: 100 }])).toBeLessThan(own([{ type: "glow", rx: 1000, ry: 600 }]))
    // Dense dots cost more than sparse ones, and big dots more than small ones.
    expect(own([{ type: "halftone", step: 6, dot: 3 }])).toBeGreaterThan(own([{ type: "halftone", step: 40, dot: 3 }]))
    expect(own([{ type: "halftone", step: 80, dot: 40 }])).toBeGreaterThan(own([{ type: "halftone", step: 80, dot: 2 }]))
    expect(own([{ type: "halftone", step: 6, dot: 3 }])).toBeGreaterThan(1.5)
    expect(own([{ type: "rings", r: 1600, step: 2, count: 40, width: 20 }])).toBeGreaterThan(own([{ type: "rings", r: 40, step: 2, count: 40, width: 1 }]))
  })
  it("counts a texture's noise over the whole canvas even when clipped below a height", () => {
    expect(own([{ type: "texture", below: 0.5 }])).toBeGreaterThanOrEqual(own([{ type: "texture" }]))
  })
  it("costs a drop shadow by the box of the layer it shadows", () => {
    const shadow = (prev: object) => own([prev, { type: "shadowed", blur: 20, dy: 10 }]) - own([prev])
    close(shadow({ type: "ridges" }), COST.shadow)
    expect(shadow({ type: "birds" })).toBeLessThan(COST.shadow / 10)
    expect(shadow({ type: "spires", count: 7, spread: 1200, width: 400, height: 900 })).toBeGreaterThan(shadow({ type: "spires", count: 2, spread: 100, width: 40, height: 100 }))
    // A shadow of a shadow covers the whole canvas.
    close(own([{ type: "birds" }, { type: "shadowed" }, { type: "shadowed" }]) - own([{ type: "birds" }, { type: "shadowed" }]), COST.shadow)
  })
  it("doubles the whole running total at a mirror, every term, and adds the mirror's own", () => {
    const mirror = own([water]) - own([{ ...water, mirror: 0 }])
    expect(mirror).toBeGreaterThan(COST.mask * 0.7)
    for (const layer of [big(), { type: "pattern", fade: "center" }, { type: "sun", halo: 6, bands: 14, halftone: "accent" }, { type: "ridges", count: 8, mist: 1 }, { type: "glow", rx: 2400, ry: 2400 }, { type: "sky" }, { type: "texture" }]) {
      const b = own([layer])
      const w = own([water])
      close(own([layer, water]), 2 * b + w)
      close(own([layer, water, water]), 2 * (2 * b + w) + w)
      // No mirror, no copy; water first, nothing to copy.
      close(own([layer, { ...water, mirror: 0 }]), b + own([{ ...water, mirror: 0 }]))
      close(own([water, layer]), w + b)
    }
    // So filters that fit alone are refused once mirrored twice.
    const four = Array.from({ length: 4 }, (_, i) => big(i / 4))
    expect(raster(four).spec).not.toBeNull()
    expect(raster([...four, water, water]).spec).toBeNull()
  })
  it("refuses the reviewer's specs that froze the page (B-2b)", () => {
    const rep = (n: number, f: (i: number) => object) => Array.from({ length: n }, (_, i) => f(i))
    const W = water
    const specs = {
      pattern22_w2: [...rep(22, (i) => ({ type: "pattern", kind: i % 2 ? "hatch" : "dots", step: 4, size: 30, angle: 17 + i, opacity: 0.3, fade: "center" })), W, W],
      pattern24: rep(24, (i) => ({ type: "pattern", kind: i % 2 ? "hatch" : "dots", step: 4, size: 30, angle: 17 + i, opacity: 0.3, fade: "center" })),
      sun22_w2: [...rep(22, (i) => ({ type: "sun", x: i / 22, y: 0.5, r: 600, halo: 6, bands: 14, halftone: "accent" })), W, W],
      sun22_nohalf_w2: [...rep(22, (i) => ({ type: "sun", x: i / 22, y: 0.5, r: 600, halo: 6, bands: 14 })), W, W],
      ridges22_w2: [...rep(22, () => ({ type: "ridges", count: 8, amp: 500, mist: 1, roughness: 1, top: 0.1, bottom: 1 })), W, W],
      glow22_w2: [...rep(22, (i) => ({ type: "glow", x: i / 22, y: 0.5, rx: 2400, ry: 2400, opacity: 0.3 })), W, W],
      ridges_shadow7: [{ type: "ridges", count: 8, amp: 500, mist: 1, top: 0.1, bottom: 1 }, ...rep(7, () => ({ type: "shadowed", blur: 60, dy: 80, opacity: 1 }))],
    }
    for (const [name, layers] of Object.entries(specs)) {
      const r = raster(layers)
      expect(r.spec, name).toBeNull()
      expect(r.errors.join(), name).toContain("too slow to rasterize")
    }
  })
  it("passes right at the budget and refuses just past it", () => {
    expect(raster(Array.from({ length: 8 }, (_, i) => big(i / 8))).spec).not.toBeNull()
    expect(raster(Array.from({ length: 9 }, (_, i) => big(i / 9))).spec).toBeNull()
    expect(raster(Array.from({ length: 8 }, () => ({ type: "texture" }))).spec).not.toBeNull()
    expect(raster(Array.from({ length: 9 }, () => ({ type: "texture" }))).errors.join()).toContain("too slow to rasterize")
  })
  it("leaves every lab look inside it, at the same score as rasterCost", () => {
    for (const p of PRESETS.filter((x) => x.look.lab?.["wallpaper-scene"])) {
      const v = validateSpec(p.look.lab!["wallpaper-scene"])
      expect(v.raster, p.name).toBeLessThanOrEqual(LIMITS.raster / 2)
      close(v.raster, rasterCost(v.spec!.layers))
    }
  })
})

describe("the markup estimate", () => {
  it("bounds every primitive's markup at its params' extremes, so validate and render agree", () => {
    expect(LIMITS.chars).toBeLessThan(RENDER_LIMITS.chars)
    const refused: string[] = []
    for (const p of CATALOG)
      for (const variant of ["min", "max", "default"] as const) {
        const l: Record<string, unknown> = { type: p.type }
        for (const [k, d] of Object.entries(p.params)) if (d.kind === "number" || d.kind === "int") l[k] = variant === "min" ? d.min : variant === "max" ? d.max : d.default
        const v = validateSpec(minimal(p.type === "shadowed" ? [{ type: "sky" }, l] : [l]))
        if (!v.spec) {
          refused.push(`${p.type} ${variant}`)
          continue
        }
        const r = renderSpec(v.spec, dark, defaultGeometry())
        expect(r.errors, `${p.type} ${variant}`).toEqual([])
        // The document wrapper and a shadowed spec's sky are outside the estimate.
        expect(r.svg.length - 2000, `${p.type} ${variant}`).toBeLessThanOrEqual(v.elements * (p.chars ?? CHARS_PER_ELEMENT))
      }
    // What the validator refuses at an extreme (too heavy alone, or for want of what has no number) is not drawn: these, and no more.
    const never = ["building", "shader", "terrain3d"].flatMap((t) => ["min", "max", "default"].map((v) => `${t} ${v}`))
    expect(refused.sort()).toEqual([...["crescent", "emblem", "rings", "spires", "sun"].map((t) => `${t} max`), ...never].sort())
  })
  it("refuses the forest stack that passed the renderer's character limit, and renders the densest one it accepts", () => {
    const mid = { type: "forest", from: -0.5, to: 1.5, on: "y", y: 0.95, min: 6, max: 60, density: 3 }
    const r = validateSpec(minimal(Array.from({ length: 20 }, () => mid)))
    expect(r.spec).toBeNull()
    expect(r.errors.join()).toContain("MB of markup")
    const dense = { type: "forest", from: -0.5, to: 1.5, on: "y", min: 6, max: 6, density: 3 }
    expect(validateSpec(minimal([dense, dense])).spec).toBeNull()
    const one = validateSpec(minimal([dense]))
    expect(one.errors).toEqual([])
    expect(renderSpec(one.spec!, dark, defaultGeometry()).errors).toEqual([])
  })
})

describe("a scene's hash", () => {
  it("is of the normalized spec: defaults left out or filled in name one scene", () => {
    const bare = minimal([{ type: "sky" }])
    const full = validateSpec(bare).spec!
    expect(specHash(bare)).toBe(specHash(full))
    expect(specFile(bare)).toBe(specFile(full))
    expect(specHash(minimal([{ type: "sky" }, { type: "sun" }]))).not.toBe(specHash(bare))
  })
})

describe("water and the render budget", () => {
  const heavy = { type: "halftone", step: 10 }
  it("counts a mirror as doubling everything before it", () => {
    const one = validateSpec(minimal([heavy])).elements
    const mirrored = validateSpec(minimal([heavy, { type: "water", mirror: 0.4 }])).elements
    expect(mirrored).toBeGreaterThanOrEqual(2 * one)
    // No mirror, no copy.
    expect(validateSpec(minimal([heavy, { type: "water", mirror: 0 }])).elements).toBeLessThan(2 * one)
  })
  it("refuses a heavy layer under many water layers, fast", () => {
    const t0 = performance.now()
    const r = validateSpec(minimal([heavy, ...Array.from({ length: 12 }, () => ({ type: "water" }))]))
    expect(r.spec).toBeNull()
    expect(r.errors.join()).toContain(`at most ${LIMITS.water} water layers`)
    expect(r.errors.join()).toContain("too heavy")
    // Two mirrors over a heavy layer pass the water cap but not the budget.
    const two = validateSpec(minimal([heavy, { type: "water" }, { type: "water" }]))
    expect(two.spec).toBeNull()
    expect(two.errors.join()).toContain("too heavy")
    expect(performance.now() - t0).toBeLessThan(2000)
  })
  it("counts the ripple mask at its densest", () => {
    const spec = validateSpec(minimal([{ type: "sky" }, { type: "water", y: 0, ripple: 2 }])).spec!
    const est = validateSpec(spec).elements
    const svg = renderSpec(spec, dark, { w: 1280, h: 800, barBottom: 0 }).svg
    const rects = svg.match(/<rect /g)!.length
    expect(est).toBeGreaterThanOrEqual(rects)
  })
  it("renders the heaviest spec the validator accepts within the render limits", () => {
    // Just under the element budget, with both mirrors.
    const spec = validateSpec(minimal([{ type: "halftone", step: 12 }, { type: "stars", count: 600 }, { type: "water", ripple: 2 }, { type: "water", y: 0.9, ripple: 2 }]))
    expect(spec.errors).toEqual([])
    const t0 = performance.now()
    const r = renderSpec(spec.spec!, dark, defaultGeometry())
    expect(r.errors).toEqual([])
    expect(r.svg.length).toBeLessThan(RENDER_LIMITS.chars)
    expect(performance.now() - t0).toBeLessThan(RENDER_LIMITS.ms)
  })
  it("stops a render past its limits with an error, never a throw", () => {
    // A spec built by hand, bypassing the validator: twelve mirrors.
    const spec = { ...validateSpec(minimal([heavy])).spec!, layers: [validateSpec(minimal([heavy])).spec!.layers[0]!, ...Array.from({ length: 12 }, () => validateSpec(minimal([{ type: "water" }])).spec!.layers[0]!)] }
    const t0 = performance.now()
    let r: ReturnType<typeof renderSpec> | undefined
    expect(() => (r = renderSpec(spec, dark, defaultGeometry()))).not.toThrow()
    expect(r!.errors.join()).toContain("render limit")
    expect(r!.svg.length).toBeLessThan(RENDER_LIMITS.chars + 100_000)
    expect(performance.now() - t0).toBeLessThan(3000)
    // A tight limit stops a normal scene too, keeping the layers that fit.
    const dotted = validateSpec(minimal([{ type: "sky" }, { type: "sun", x: "focus", y: 0.5, r: 120 }, { type: "halftone", x: "focus", y: 0.6, reach: 1400, step: 16, dot: 5 }])).spec!
    expect(renderSpec(dotted, dark, defaultGeometry()).svg.length).toBeGreaterThan(40_000)
    const small = renderSpec(dotted, dark, defaultGeometry(), undefined, { chars: 20_000, ms: 10_000 })
    expect(small.errors.join()).toContain("render limit")
    expect(small.svg.length).toBeLessThan(40_000)
  })
})

describe("inherited names are not params (B2)", () => {
  it("refuses Object.prototype members as layer params", () => {
    for (const k of ["toString", "hasOwnProperty", "valueOf", "__defineGetter__", "isPrototypeOf", "propertyIsEnumerable", "toLocaleString"]) {
      const r = validateSpec(minimal([{ type: "sun", [k]: 1 }]))
      expect(r.spec, k).toBeNull()
      expect(r.errors.join(), k).toContain(`layers[0].${k}: unknown param`)
    }
  })
  it("refuses inherited names as layer types, roles, anchors and enum values", () => {
    expect(validateSpec(minimal([{ type: "toString" }])).spec).toBeNull()
    expect(validateSpec(minimal([{ type: "constructor" }])).spec).toBeNull()
    expect(validateSpec(minimal([{ type: "sun", top: "toString" }])).spec).toBeNull()
    expect(validateSpec(minimal([{ type: "sun", x: "valueOf" }])).spec).toBeNull()
    expect(validateSpec(minimal([{ type: "peak", light: "toString" }])).spec).toBeNull()
    expect(validateSpec({ ...minimal([{ type: "sky" }]), pin: { toString: "#ffffff" } }).spec).toBeNull()
  })
})

describe("JSON Schema and catalog", () => {
  const schema = sceneJsonSchema() as { properties: { layers: { items: { oneOf: { properties: Record<string, { minimum?: number; maximum?: number; enum?: unknown[]; anyOf?: unknown[] }> }[] } } } }
  it("has one branch per primitive, every param bounded", () => {
    const branches = schema.properties.layers.items.oneOf
    expect(branches).toHaveLength(CATALOG.length)
    for (const b of branches)
      for (const [k, p] of Object.entries(b.properties)) {
        // The id is a name, bounded by its pattern; it decides no pixel.
        if (k === "type" || k === "note" || k === "id") continue
        // A nested object is bounded when it allows no other keys (its own fields are bounded in turn).
        const bounded = p.minimum !== undefined || p.enum !== undefined || p.anyOf !== undefined || (p as { type?: string }).type === "boolean" || (p as { maxItems?: number }).maxItems !== undefined || (p as { additionalProperties?: boolean }).additionalProperties === false
        expect(bounded, k).toBe(true)
      }
  })
  it("is published as src/wallpaper/scene.schema.json, kept current", () => {
    const file = resolve(__dirname, "../src/wallpaper/scene.schema.json")
    const text = JSON.stringify(sceneJsonSchema(), null, 2) + "\n"
    if (process.env.UPDATE_SCHEMA === "1") writeFileSync(file, text)
    expect(readFileSync(file, "utf8")).toBe(text)
  })
  it("describes every primitive with params, cost and an example", () => {
    const c = describeCatalog()
    expect(c.primitives.map((p) => p.type)).toEqual(CATALOG.map((p) => p.type))
    for (const p of c.primitives) {
      expect(p.help.length).toBeGreaterThan(10)
      expect(["free", "cheap", "moderate", "expensive"]).toContain(p.cost)
      expect(p.example.type).toBe(p.type)
    }
    expect(c.roles).toEqual(ROLES)
  })
})

describe("renderer", () => {
  it("renders every lab scene with no layer errors, a subject in its composition's third", () => {
    for (const p of PRESETS.filter((x) => x.look.lab?.["wallpaper-scene"])) {
      const spec = validateSpec(p.look.lab!["wallpaper-scene"]).spec!
      const pal = derivePalette({ background: p.look.palette.background!, foreground: p.look.palette.foreground!, accent: p.look.palette.accent!, polarity: p.look.polarity!, terminal: p.look.terminal?.colors })
      const r = renderSpec(spec, pal, defaultGeometry())
      expect(r.errors, p.name).toEqual([])
      expect(r.svg.startsWith("<svg")).toBe(true)
      // A subject sits in the third its composition names.
      expect(r.subjects.some((s) => s.x >= r.comp.open.x0 && s.x <= r.comp.open.x1), p.name).toBe(true)
    }
  })
  it("is resolution independent: the same SVG body at 1080p and 4K", () => {
    const spec = validateSpec(presetByName(SCENE_LOOK)!.look.lab!["wallpaper-scene"]).spec!
    const a = renderSpec(spec, light, defaultGeometry(), { w: 1920, h: 1080 }).svg
    const b = renderSpec(spec, light, defaultGeometry(), { w: 3840, h: 2160 }).svg
    expect(a.replace(/width="\d+" height="\d+"/, "")).toBe(b.replace(/width="\d+" height="\d+"/, ""))
  })
  it("moves the subject with the composition", () => {
    const at = (c?: string) => renderSpec(validateSpec({ ...minimal([{ type: "sun" }]), ...(c ? { composition: c } : {}) }).spec!, dark, defaultGeometry()).subjects[0]!.x
    // Absent is the right third, the same as "right".
    expect(at()).toBeCloseTo(1600.5, 5)
    expect(at("right")).toBe(at())
    // The left third mirrors the right: 1920 - 1600.5.
    expect(at("left")).toBeCloseTo(319.5, 5)
    expect(at("center")).toBeCloseTo(960, 5)
    // An offset from focus moves with it.
    const off = (c: string) => renderSpec(validateSpec({ ...minimal([{ type: "sun", x: { at: "focus", d: -0.1 } }]), composition: c }).spec!, dark, defaultGeometry()).subjects[0]!.x
    expect(off("left")).toBeCloseTo(319.5 - 192, 5)
  })
  it("resolves focus to the middle of the composition's third at any output size", () => {
    for (const [w, h] of [[1920, 1080], [1280, 800], [2560, 1440], [3840, 2160], [640, 480]] as const) {
      const right = focusSpan(w)
      expect(right).toEqual({ x0: Math.round(w * 0.667), x1: w })
      expect(focusSpan(w, "right")).toEqual(right)
      expect(focusSpan(w, "left")).toEqual({ x0: 0, x1: Math.round(w * 0.333) })
      expect(focusSpan(w, "center")).toEqual({ x0: Math.round(w * 0.333), x1: Math.round(w * 0.667) })
      for (const side of ["left", "center", "right"] as const) {
        const c = composition({ w, h, barBottom: 0 }, 0.72, side)
        // Never an empty span, focus inside it, on the canvas.
        expect(c.open.x1).toBeGreaterThan(c.open.x0)
        expect(c.focus.x).toBeGreaterThanOrEqual(c.open.x0)
        expect(c.focus.x).toBeLessThanOrEqual(c.open.x1)
        expect(c.focus.x).toBeGreaterThanOrEqual(0)
        expect(c.focus.x).toBeLessThanOrEqual(c.W)
      }
    }
  })
  it("renders a spec without composition byte for byte as one that says right, and keeps its hash", () => {
    for (const p of PRESETS.filter((x) => x.look.lab?.["wallpaper-scene"])) {
      const raw = JSON.parse(JSON.stringify(p.look.lab!["wallpaper-scene"])) as Record<string, unknown>
      delete raw.composition
      const bare = validateSpec(raw).spec!
      expect("composition" in bare, p.name).toBe(false)
      const right = validateSpec({ ...raw, composition: "right" }).spec!
      expect(right.composition).toBe("right")
      expect(renderSpec(right, dark, defaultGeometry()).svg, p.name).toBe(renderSpec(bare, dark, defaultGeometry()).svg)
    }
    // Absent stays absent through normalization, so a spec written before
    // composition existed keeps its hash and its wallpaper-<hash>.webp name.
    const old = minimal([{ type: "sun" }])
    expect(specHash(old)).toBe(specHash(validateSpec(old).spec))
    expect(specFile({ ...old, composition: "left" })).not.toBe(specFile(old))
    // The default said explicitly is the same scene: same hash, same file.
    expect(specHash({ ...old, composition: "right" })).toBe(specHash(old))
    expect(specFile({ ...old, composition: "center" })).not.toBe(specFile(old))
  })
  it("names a scene's wallpaper file the same with or without an explicit right, and still knows its name from before key order was canonical", () => {
    const shipped: Record<string, unknown> = { ...STAND_IN_SCENE }
    expect(shipped.composition).toBe("right")
    const bare = { ...shipped }
    delete bare.composition
    expect(specFile(bare)).toBe("wallpaper-79fb602a.webp")
    expect(specFile(shipped)).toBe("wallpaper-79fb602a.webp")
    expect(specHash(validateSpec(shipped).spec)).toBe("79fb602a")
    // The name a look saved before the hash ignored key order: still this scene's own file.
    expect(legacySpecFile(bare)).toBe("wallpaper-2962e0f6.webp")
    expect(legacySpecFile(shipped)).toBe("wallpaper-2962e0f6.webp")
    // The normalized spec keeps the explicit field for export.
    expect(validateSpec(shipped).spec!.composition).toBe("right")
  })
  it("takes a look naming its scene's file by today's name or the name saved before key order was canonical as that scene's stand-in, and nothing else", async () => {
    const { isStandIn } = await import("../src/scene/wallpaper")
    const scene = validateSpec(STAND_IN_SCENE).spec!
    const theme = (image: string | null, color: string | null = null) => ({ r: { wallpaper: { image, color } } }) as unknown as Parameters<typeof isStandIn>[0]
    expect(isStandIn(theme("wallpaper-79fb602a.webp"), scene)).toBe(true)
    expect(isStandIn(theme("wallpaper-2962e0f6.webp"), scene)).toBe(true)
    expect(isStandIn(theme("wallpaper-00000000.webp"), scene)).toBe(false)
    expect(isStandIn(theme("wallpaper.webp"), scene)).toBe(false)
    expect(isStandIn(theme(null), scene)).toBe(false)
    expect(isStandIn(theme("wallpaper-79fb602a.webp", "#000000"), scene)).toBe(false)
    expect(isStandIn(theme("wallpaper-79fb602a.webp"), null)).toBe(false)
  })
  it("hashes a scene the same whatever order its keys are written in, at every depth", () => {
    const reverse = (v: unknown): unknown =>
      Array.isArray(v) ? v.map(reverse) : v && typeof v === "object" ? Object.fromEntries(Object.entries(v).reverse().map(([k, x]) => [k, reverse(x)])) : v
    // Nested keys at every depth: sky stops with a mix, a { at, d } position, pins, a scene3d's set and nodes, a style stage.
    const scenes: [string, Record<string, unknown>][] = [
      ["stand-in", STAND_IN_SCENE],
      ["pinned", { version: 1, seed: 4, grain: 0, pin: { glow: "#ff8800", haze: "#112233" }, keepClear: { bar: true, margin: 0.02 }, layers: [{ type: "sky" }, { type: "ridges", count: 2, peakAt: { at: "focus", d: -0.05 } }], style: [{ type: "quantize", ramp: ["ink", "paper"], steps: 2, dither: "none" }] }],
      ["room", { version: 1, layers: [{ type: "scene3d", set: { desk: { w: 2, y: 0.75 }, wall: { z: -0.5 }, window: { x: 0.1, y: 1.4, w: 1, h: 0.9 } }, nodes: [{ kind: "records", at: [0.2, 0, 0], params: { mode: "stack", count: 3 } }] }] }],
      ...readdirSync(resolve(__dirname, "../../looks"))
        .map((l) => resolve(__dirname, "../../looks", l, "wallpaper.scene.json"))
        .filter((f) => existsSync(f))
        .map((f): [string, Record<string, unknown>] => [f, JSON.parse(readFileSync(f, "utf8")) as Record<string, unknown>]),
    ]
    for (const [f, raw] of scenes) {
      expect(validateSpec(raw).errors, f).toEqual([])
      const flipped = reverse(raw)
      expect(JSON.stringify(flipped), f).not.toBe(JSON.stringify(raw))
      expect(specHash(flipped), f).toBe(specHash(raw))
      expect(specFile(flipped), f).toBe(specFile(raw))
    }
    // Pins and layer params written in another order: one scene.
    const a = { version: 1, seed: 4, pin: { glow: "#ff8800", haze: "#112233" }, layers: [{ type: "sun", x: 0.7, r: 90 }] }
    const b = { layers: [{ r: 90, x: 0.7, type: "sun" }], pin: { haze: "#112233", glow: "#ff8800" }, seed: 4, version: 1 }
    expect(specHash(b)).toBe(specHash(a))
    // Array order still counts: it is the layers' z-order.
    expect(specHash({ ...a, layers: [{ type: "sky" }, { type: "sun" }] })).not.toBe(specHash({ ...a, layers: [{ type: "sun" }, { type: "sky" }] }))
  })
  it("canonicalJson sorts keys at every depth and otherwise writes what JSON.stringify writes", () => {
    expect(canonicalJson({ b: 1, a: [{ d: 2, c: null }, undefined, Infinity], e: undefined, f: () => 0 })).toBe('{"a":[{"c":null,"d":2},null,null],"b":1}')
    for (const v of [null, 0, -0, 1.5e-7, "x\n\"y", true, [], {}, [1, "2", [3]], { k: "ü" }]) expect(JSON.parse(canonicalJson(v))).toEqual(JSON.parse(JSON.stringify(v)))
    expect(canonicalJson(undefined)).toBe("null")
    expect(canonicalJson({ toJSON: () => ({ z: 1, y: 2 }) })).toBe('{"y":2,"z":1}')
  })
  it("re-themes: the same spec under two palettes differs only in color", () => {
    const spec = validateSpec(presetByName(SCENE_LOOK)!.look.lab!["wallpaper-scene"]).spec!
    const a = renderSpec(spec, dark, defaultGeometry()).svg
    const b = renderSpec(spec, light, defaultGeometry()).svg
    expect(a).not.toBe(b)
    expect(a.replace(/#[0-9a-f]{6}/g, "#")).toBe(b.replace(/#[0-9a-f]{6}/g, "#"))
  })
})

describe("round trip", () => {
  it("spec → render → look.toml export → import → bundle", () => {
    const p = addSceneLook()
    const spec = validateSpec(p.look.lab!["wallpaper-scene"]).spec!
    expect(renderSpec(spec, dark, defaultGeometry()).errors).toEqual([])
    const text = exportLook(p.look)
    expect(text).toContain("# lab.wallpaper-scene = ")
    const back = importLook(text)
    expect(back.errors).toEqual([])
    expect(back.look!.lab!["wallpaper-scene"]).toEqual(spec)
    // The fixture's file names its composition explicitly (the default, "right").
    expect(back.look!.lab!["wallpaper-scene"]!.composition).toBe("right")
    const b = bundleOf(back.look!, p.desktop)
    // composition sits after horizon, before pin and layers, as in the shipped files.
    const keys = Object.keys(JSON.parse(b.scene!) as object)
    expect(keys.indexOf("composition")).toBe(keys.indexOf("horizon") + 1)
    expect(keys.indexOf("composition")).toBeLessThan(keys.indexOf("layers"))
    // Named after the look it exports with, its old description dropped; the picture is the same.
    const { description: _d, ...picture } = spec
    expect(JSON.parse(b.scene!)).toEqual({ ...picture, name: back.look!.title })
    expect(b.nix).toContain('programs.scoot.look = lib.mkDefault "dusk";')
  })
})

describe("an exported look's aspects", () => {
  // The export bakes one file, at the lab output's shape, never the aspect
  // files beside it: a look that bundles its rendered scene drops
  // `aspects`, so scootbg never looks for files the bundle lacks or takes
  // a 21:9 export for a 16:9 picture.
  it("are dropped where the bundle renders the scene's one file", () => {
    const p = presetByName(SCENE_LOOK)!
    const look = { ...p.look, wallpaper: { ...p.look.wallpaper!, aspects: "16:9,16:10,21:9,9:16" } }
    for (const output of [{ w: 1920, h: 1080 }, { w: 2560, h: 1080 }]) {
      const b = bundleOf(look, p.desktop, output)
      expect(b.wallpaperFile, `${output.w}x${output.h}`).not.toBeNull()
      expect(importLook(b.toml).look!.wallpaper?.aspects, `${output.w}x${output.h}`).toBeUndefined()
    }
  })

  it("are kept where the look names its own image files", () => {
    const p = presetByName("afterglow")!
    const look = { ...p.look, lab: {}, wallpaper: { ...p.look.wallpaper!, image: "hills.jpg" } }
    const b = bundleOf(look, p.desktop)
    expect(b.wallpaperFile).toBeNull()
    expect(importLook(b.toml).look!.wallpaper?.aspects).toBe("16:9,16:10,21:9,9:16")
  })
})
