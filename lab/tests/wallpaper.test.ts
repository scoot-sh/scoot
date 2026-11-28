// The wallpaper generator: the scene spec's schema and validator (hostile
// input refused fast, never a throw), palette roles, the renderer, and a
// round trip spec → render → look.toml export → import.
import { readFileSync, writeFileSync } from "node:fs"
import { resolve } from "node:path"
import { describe, expect, it } from "vitest"
import { CATALOG } from "../src/wallpaper/catalog"
import { derivePalette, ROLES } from "../src/wallpaper/palette"
import { defaultGeometry, RENDER_LIMITS, renderSpec } from "../src/wallpaper/render"
import { describeCatalog, LIMITS, RASTER, sceneJsonSchema, validateSpec } from "../src/wallpaper/spec"
import { bundleOf } from "../src/design"
import { presetByName, PRESETS } from "../src/tokens/presets"
import { exportLook, importLook } from "../src/tokens/toml"
import afterglow from "../src/looks/afterglow/gradient.json"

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
      [minimal([{ type: "sun", x: "left" }]), "layers[0].x: must be a number or one of"],
      [minimal([{ type: "sun", x: { at: "focus", d: 9 } }]), "layers[0].x: must be a fraction"],
      [minimal([{ type: "sun", wobble: 1 }]), "layers[0].wobble: unknown param for sun"],
      [minimal([{ type: "sky", stops: [[0.5, "sky-top"], [0.2, "horizon"]] }]), "stop offsets must not decrease"],
      [{ ...minimal([{ type: "sky" }]), pin: { "sky-top": "red" } }, "pin.sky-top: must be #rrggbb"],
      [{ ...minimal([{ type: "sky" }]), extra: 1 }, "extra: unknown key"],
      [{ ...minimal([{ type: "sky" }]), seed: -1 }, "seed: must be a whole number"],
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
    expect(performance.now() - t0).toBeLessThan(500)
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
  it("weighs a blob by its blurred box, so size and blur count, capped at one canvas", () => {
    const one = (b: object) => raster([{ type: "blob", x: 0.5, y: 0.5, ...b }]).raster
    expect(one({ rx: 2400, ry: 2400, blur: 300 })).toBe(1)
    expect(one({ rx: 20, ry: 20, blur: 10 })).toBeLessThan(0.01)
    expect(one({ rx: 300, ry: 300, blur: 50 })).toBeLessThan(one({ rx: 300, ry: 300, blur: 150 }))
    expect(one({ rx: 300, ry: 300, blur: 50 })).toBeLessThan(one({ rx: 600, ry: 600, blur: 50 }))
  })
  it("multiplies every filter before a mirror, and adds its mask", () => {
    const b = raster([big()]).raster
    // Plus the ripple mask's elements (under 0.1 pass for two dense masks).
    const near = (v: number, want: number) => {
      expect(v - want).toBeGreaterThanOrEqual(0)
      expect(v - want).toBeLessThan(0.1)
    }
    near(raster([big(), water]).raster, 2 * b + RASTER.mirrorMask)
    near(raster([big(), water, water]).raster, 2 * (2 * b + RASTER.mirrorMask) + RASTER.mirrorMask)
    // No mirror, no copy; water first, nothing to copy.
    near(raster([big(), { ...water, mirror: 0 }]).raster, b)
    expect(raster([water, big()]).raster).toBeLessThan(2)
    // So filters that fit alone are refused once mirrored twice.
    const four = Array.from({ length: 4 }, (_, i) => big(i / 4))
    expect(raster(four).spec).not.toBeNull()
    expect(raster([...four, water, water]).spec).toBeNull()
  })
  it("counts every filtered primitive, texture included, and elements", () => {
    for (const type of ["columns", "aurora", "texture", "shadowed"]) expect(raster([{ type }]).raster, type).toBeGreaterThan(0.1)
    expect(raster(Array.from({ length: LIMITS.raster + 1 }, () => ({ type: "texture" }))).errors.join()).toContain("too slow to rasterize")
    expect(raster([{ type: "halftone", step: 6, dot: 3 }]).raster).toBeGreaterThan(0.8)
  })
  it("passes right at the budget and refuses just past it", () => {
    expect(raster(Array.from({ length: LIMITS.raster }, (_, i) => big(i / 8))).spec).not.toBeNull()
    expect(raster(Array.from({ length: LIMITS.raster + 1 }, (_, i) => big(i / 9))).spec).toBeNull()
  })
  it("leaves every lab look well inside it", () => {
    for (const p of PRESETS.filter((x) => x.look.lab?.["wallpaper-scene"])) expect(validateSpec(p.look.lab!["wallpaper-scene"]).raster, p.name).toBeLessThanOrEqual(LIMITS.raster / 3)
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
    expect(performance.now() - t0).toBeLessThan(200)
  })
  it("counts the ripple mask at its densest", () => {
    const spec = validateSpec(minimal([{ type: "sky" }, { type: "water", y: 0, ripple: 2 }])).spec!
    const est = validateSpec(spec).elements
    const svg = renderSpec(spec, dark, { w: 1280, h: 800, barBottom: 0, open: { x0: 860, x1: 1280 } }).svg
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
    const small = renderSpec(validateSpec(presetByName("hearth")!.look.lab!["wallpaper-scene"]).spec!, dark, defaultGeometry(), undefined, { chars: 20_000, ms: 10_000 })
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
        if (k === "type" || k === "note") continue
        const bounded = p.minimum !== undefined || p.enum !== undefined || p.anyOf !== undefined || (p as { type?: string }).type === "boolean" || (p as { maxItems?: number }).maxItems !== undefined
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
  it("renders every lab scene with no layer errors, a subject in the open region", () => {
    for (const p of PRESETS.filter((x) => x.look.lab?.["wallpaper-scene"])) {
      const spec = validateSpec(p.look.lab!["wallpaper-scene"]).spec!
      const pal = derivePalette({ background: p.look.palette.background!, foreground: p.look.palette.foreground!, accent: p.look.palette.accent!, polarity: p.look.polarity!, terminal: p.look.terminal?.colors })
      const r = renderSpec(spec, pal, defaultGeometry())
      expect(r.errors, p.name).toEqual([])
      expect(r.svg.startsWith("<svg")).toBe(true)
      // The flagships' subjects sit in the right third the default strip leaves open.
      if (!["matte-ink", "graphite"].includes(p.name)) expect(r.subjects.some((s) => s.x > r.comp.open.x0), p.name).toBe(true)
    }
  })
  it("is resolution independent: the same SVG body at 1080p and 4K", () => {
    const spec = validateSpec(presetByName("linen")!.look.lab!["wallpaper-scene"]).spec!
    const a = renderSpec(spec, light, defaultGeometry(), { w: 1920, h: 1080 }).svg
    const b = renderSpec(spec, light, defaultGeometry(), { w: 3840, h: 2160 }).svg
    expect(a.replace(/width="\d+" height="\d+"/, "")).toBe(b.replace(/width="\d+" height="\d+"/, ""))
  })
  it("moves the subject with the composition", () => {
    const spec = validateSpec(minimal([{ type: "sun" }])).spec!
    const right = renderSpec(spec, dark, defaultGeometry()).subjects[0]!.x
    const left = renderSpec(spec, dark, { ...defaultGeometry(), open: { x0: 0, x1: 640 } }).subjects[0]!.x
    expect(right).toBeGreaterThan(1500)
    expect(left).toBeLessThan(400)
  })
  it("re-themes: the same spec under two palettes differs only in color", () => {
    const spec = validateSpec(presetByName("hearth")!.look.lab!["wallpaper-scene"]).spec!
    const a = renderSpec(spec, dark, defaultGeometry()).svg
    const b = renderSpec(spec, light, defaultGeometry()).svg
    expect(a).not.toBe(b)
    expect(a.replace(/#[0-9a-f]{6}/g, "#")).toBe(b.replace(/#[0-9a-f]{6}/g, "#"))
  })
  it("afterglow's scene pins exactly its gradient.json stops", () => {
    const spec = presetByName("afterglow")!.look.lab!["wallpaper-scene"]!
    expect(Object.values(spec.pin)).toEqual(afterglow.stops.map(([, c]) => c))
  })
})

describe("round trip", () => {
  it("spec → render → look.toml export → import → bundle", () => {
    const p = presetByName("nocturne")!
    const spec = validateSpec(p.look.lab!["wallpaper-scene"]).spec!
    expect(renderSpec(spec, dark, defaultGeometry()).errors).toEqual([])
    const text = exportLook(p.look)
    expect(text).toContain("# lab.wallpaper-scene = ")
    const back = importLook(text)
    expect(back.errors).toEqual([])
    expect(back.look!.lab!["wallpaper-scene"]).toEqual(spec)
    const b = bundleOf(back.look!, p.desktop)
    expect(JSON.parse(b.scene!)).toEqual(spec)
    expect(b.nix).toContain('programs.scoot.look = lib.mkDefault "nocturne";')
  })
})
