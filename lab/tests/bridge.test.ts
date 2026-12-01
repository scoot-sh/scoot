// The `bridge` wallpaper primitive (src/wallpaper/places/bridge.ts): every
// kind renders, deterministic, in palette roles, out of the bar band, whole
// output px for its fine marks, honest about its cost, mirrored by water,
// and reachable (and refusable) from the agent surface.
import { beforeAll, describe, expect, it } from "vitest"
import { CATALOG, PRIMITIVE_BY_TYPE } from "../src/wallpaper/catalog"
import { COST } from "../src/wallpaper/cost"
import { BAR_CLEAR, BRIDGE, KEEP_MARGIN, outputMap } from "../src/wallpaper/places/bridge"
import { BOXED, KEEP_CLEAR, layerBox, subjectHalf, subjectPoint } from "../src/wallpaper/keepclear"
import { resolvePos } from "../src/wallpaper/anchors"
import { derivePalette } from "../src/wallpaper/palette"
import { composition, defaultGeometry, renderSpec, type DesktopGeometry } from "../src/wallpaper/render"
import { describeCatalog, sceneJsonSchema, validateSpec } from "../src/wallpaper/spec"
import { makeCtx } from "../src/wallpaper/svg"
import { state } from "../src/state"

const dark = derivePalette({ background: "#1c1b1a", foreground: "#ece8e1", accent: "#d97a54", polarity: "dark" })
const light = derivePalette({ background: "#f7f2ea", foreground: "#1d2433", accent: "#2f5596", polarity: "light" })
const KINDS = ["suspension", "arch", "viaduct"] as const
const spec = (bridge: Record<string, unknown>, extra: Record<string, unknown> = {}, more: unknown[] = []) => ({ version: 1, seed: 3, ...extra, layers: [{ type: "bridge", ...bridge }, ...more] })
/** `p` without the params `kind` refuses (`sag` off a suspension bridge, `towerHeight` and `hangers` off a viaduct). */
const forKind = (kind: string, p: Record<string, unknown>) => Object.fromEntries(Object.entries(p).filter(([k]) => BRIDGE.params[k]?.only?.is.includes(kind) ?? true))

function render(s: unknown, size?: { w: number; h: number }, geo: DesktopGeometry = defaultGeometry(), palette = dark) {
  const v = validateSpec(s)
  expect(v.errors).toEqual([])
  const r = renderSpec(v.spec!, palette, geo, size)
  expect(r.errors).toEqual([])
  return { ...r, v }
}
/** The bridge layer's own markup: the document body without the wrapper. */
const body = (svg: string) => svg.slice(svg.indexOf("</defs>") + 7, -"</svg>".length)
/** Path data of the layer's paths, by fill (or stroke) attribute, in order. */
function paths(svg: string): { d: string; attrs: string }[] {
  return [...svg.matchAll(/<path d="([^"]*)"([^>]*)\/>/g)].map((m) => ({ d: m[1]!, attrs: m[2]! }))
}
/** The topmost output-px y any subpath reaches: points of M/L/h/v and the apex of a clockwise A. */
function topY(d: string): number {
  let min = Infinity
  for (const m of d.matchAll(/[ML](-?[\d.]+)[ ,](-?[\d.]+)/g)) min = Math.min(min, Number(m[2]))
  for (const m of d.matchAll(/A(-?[\d.]+) (-?[\d.]+) 0 0 1 (-?[\d.]+) (-?[\d.]+)/g)) min = Math.min(min, Number(m[4]) - Number(m[2]))
  return min
}

describe("bridge: the catalog entry", () => {
  it("is a registered, cheap focal subject with ranged, documented params", () => {
    expect(PRIMITIVE_BY_TYPE.get("bridge")).toBe(BRIDGE)
    expect(BRIDGE.subject).toBe(true)
    expect(CATALOG.filter((p) => p.type === "bridge")).toHaveLength(1)
    const d = describeCatalog().primitives.find((p) => p.type === "bridge")!
    expect(Object.keys(d.params).sort()).toEqual(["color", "deck", "glow", "hangers", "kind", "lampStep", "lamps", "sag", "span", "towerHeight", "x"].sort())
    for (const [k, def] of Object.entries(d.params)) expect(def.help.length, k).toBeGreaterThan(10)
    expect(d.params.kind).toMatchObject({ kind: "enum", options: [...KINDS] })
    expect(d.params.hangers).toMatchObject({ kind: "int", min: 0, max: 200 })
    expect(d.params.sag).toMatchObject({ min: 0, max: 1 })
    expect(d.params.towerHeight!.help).toContain("bar band")
    // Kind-specific params say which kinds take them.
    expect(d.params.sag).toMatchObject({ only: { param: "kind", is: ["suspension"] } })
    expect(d.params.towerHeight).toMatchObject({ only: { param: "kind", is: ["suspension", "arch"] } })
    expect(d.params.hangers).toMatchObject({ only: { param: "kind", is: ["suspension", "arch"] } })
    // The example is a valid spec that renders.
    render({ version: 1, layers: [d.example] })
  })

  it("is in the generated JSON Schema with every param", () => {
    const items = (sceneJsonSchema() as { properties: { layers: { items: { oneOf: { properties: Record<string, { const?: string; enum?: string[] }> }[] } } } }).properties.layers.items.oneOf
    const b = items.find((i) => i.properties.type!.const === "bridge")!
    expect(Object.keys(b.properties)).toEqual(expect.arrayContaining(["kind", "x", "deck", "span", "towerHeight", "sag", "hangers", "color", "lamps", "lampStep", "glow"]))
    expect(b.properties.kind!.enum).toEqual([...KINDS])
  })
})

describe("bridge: kind-specific params", () => {
  it("refuses sag off a suspension bridge, and towerHeight and hangers on a viaduct, naming the kinds", () => {
    const errs = (b: Record<string, unknown>) => {
      const v = validateSpec(spec(b))
      expect(v.spec, JSON.stringify(b)).toBeNull()
      return v.errors.join(" ")
    }
    expect(errs({ kind: "arch", sag: 0.5 })).toContain("layers[0].sag: only for kind suspension (this layer's kind is \"arch\")")
    expect(errs({ kind: "viaduct", sag: 0.5 })).toContain("layers[0].sag: only for kind suspension")
    expect(errs({ kind: "viaduct", hangers: 10 })).toContain("layers[0].hangers: only for kind suspension or arch (this layer's kind is \"viaduct\")")
    expect(errs({ kind: "viaduct", towerHeight: 100 })).toContain("layers[0].towerHeight: only for kind suspension or arch")
    // Absent, kind is suspension: it takes all three.
    expect(validateSpec(spec({ sag: 0.5, towerHeight: 100, hangers: 10 })).errors).toEqual([])
    expect(validateSpec(spec({ kind: "arch", towerHeight: 100, hangers: 10 })).errors).toEqual([])
  })

  it("normalizes each kind with only its own params, and a defaults-only viaduct costs a finite amount", () => {
    const layer = (kind: string) => validateSpec(spec({ kind })).spec!.layers[0]!
    expect(layer("suspension")).toMatchObject({ sag: 0.85, towerHeight: 300, hangers: 48 })
    expect(Object.keys(layer("arch"))).not.toContain("sag")
    expect(layer("arch")).toMatchObject({ towerHeight: 300, hangers: 48 })
    const via = validateSpec(spec({ kind: "viaduct" }))
    expect(via.errors).toEqual([])
    for (const k of ["sag", "towerHeight", "hangers"]) expect(Object.keys(via.spec!.layers[0]!), k).not.toContain(k)
    expect(Number.isFinite(via.raster) && via.raster > 0).toBe(true)
    expect(Number.isFinite(via.elements) && via.elements > 0).toBe(true)
    const cost = BRIDGE.raster(via.spec!.layers[0]!)
    expect(Number.isFinite(cost) && cost > 0).toBe(true)
    // Its wall runs to the bottom: costed at least as a full-height fill.
    expect(cost).toBeGreaterThanOrEqual(COST.fill * 2)
  })
})

describe("bridge: rendering", () => {
  it("draws every kind, at every param's extremes, without an error or a non-number", () => {
    const extremes = [{}, { span: 40 }, { span: 4000 }, { hangers: 0 }, { hangers: 200 }, { sag: 0 }, { sag: 1 }, { lamps: "none" }, { glow: 0 }, { lampStep: 6 }, { towerHeight: 0 }, { towerHeight: 900 }, { deck: "horizon" }, { deck: 0.97 }, { deck: "bar" }, { deck: -0.5 }, { deck: 1.5 }, { x: -0.5 }, { x: 1.5 }]
    for (const kind of KINDS)
      for (const e of extremes) {
        const r = render(spec({ kind, ...forKind(kind, e) }))
        expect(r.svg, `${kind} ${JSON.stringify(e)}`).not.toMatch(/NaN|Infinity|undefined/)
        expect(r.subjects).toHaveLength(1)
        expect(Number.isFinite(r.subjects[0]!.y) && Number.isFinite(r.subjects[0]!.half)).toBe(true)
        // The subject's middle is on the canvas (or at its very bottom edge for a deck pushed under it).
        expect(r.subjects[0]!.y).toBeLessThanOrEqual(r.comp.H + 60)
      }
  })

  it("is byte-identical for the same spec, and the seed only moves which lamps are dark", () => {
    for (const kind of KINDS) {
      const a = render(spec({ kind })).svg
      expect(render(spec({ kind })).svg).toBe(a)
      const other = render(spec({ kind }, { seed: 99 })).svg
      // Everything but the lamp dots (the last path) is seed-independent.
      expect(other).not.toBe(a)
      expect(paths(body(other)).slice(0, -1)).toEqual(paths(body(a)).slice(0, -1))
    }
  })

  it("paints only the palette roles it names, so it re-themes with the look", () => {
    const colors = (svg: string) => new Set([...body(svg).matchAll(/(?:fill|stroke)="(#[0-9a-f]{6})"/g)].map((m) => m[1]))
    const s = spec({ color: "near", lamps: "glow" })
    expect(colors(render(s).svg)).toEqual(new Set([dark.near, dark.glow]))
    expect(colors(render(s, undefined, defaultGeometry(), light).svg)).toEqual(new Set([light.near, light.glow]))
    expect(colors(render(spec({ color: { mix: ["near", "ink"], t: 0.5 }, lamps: "none" })).svg).size).toBe(1)
  })

  it("puts the main tower, crown or arch at the composition's focus, for every side", () => {
    for (const side of ["left", "center", "right"] as const) {
      const comp = composition(defaultGeometry(), 0.72, side)
      for (const kind of KINDS) {
        const r = render(spec({ kind }, { composition: side }))
        expect(r.subjects[0]!.x).toBeCloseTo(comp.focus.x, 6)
        expect(r.subjects[0]!.x).toBeGreaterThanOrEqual(comp.open.x0)
        expect(r.subjects[0]!.x).toBeLessThanOrEqual(comp.open.x1)
      }
    }
  })

  it("stands the second tower toward the wider side of the canvas, so the main span shows", () => {
    for (const side of ["left", "center", "right"] as const) {
      const r = render(spec({ span: 700, lamps: "none" }, { composition: side }))
      const comp = composition(defaultGeometry(), 0.72, side)
      // Both towers' feet (whole-px rects down to the bottom) inside the canvas.
      const feet = [...body(r.svg).matchAll(/M(-?\d+) (\d+)h(\d+)v(\d+)/g)].filter((m) => Number(m[2]) + Number(m[4]) >= 1080 && Number(m[3]) > 12).map((m) => Number(m[1]))
      const second = comp.focus.x > 960 ? comp.focus.x - 700 : comp.focus.x + 700
      expect(feet.some((x) => Math.abs(x - second) < 20), side).toBe(true)
    }
  })

  it("never reaches into the bar band: towers, crowns, beacons and the halo stop under it", () => {
    for (const geo of [defaultGeometry(), defaultGeometry(1280, 800), { w: 1920, h: 1080, barBottom: 200 }])
      for (const kind of KINDS)
        for (const deck of ["bar", 0.2, { at: "horizon", d: -0.035 }, 0.97]) {
          const r = render(spec({ kind, deck, ...forKind(kind, { towerHeight: 900, sag: 0 }) }), undefined, geo)
          const comp = r.comp
          const m = outputMap(makeCtx(comp, 1), { w: geo.w, h: geo.h })
          const ys = paths(body(r.svg)).map((p) => topY(p.d))
          // Everything, beacons included, stays under the keep-clear rule's default band (and BAR_CLEAR).
          const band = comp.barBottom + Math.max(BAR_CLEAR, KEEP_CLEAR.margin.default * comp.H)
          const top = (Math.min(...ys) - m.oy) / m.s
          expect(top, `${kind} ${JSON.stringify(deck)} bar ${geo.barBottom}`).toBeGreaterThanOrEqual(band)
          for (const f of r.svg.matchAll(/<filter id="bh\d+" filterUnits="userSpaceOnUse" x="[^"]*" y="([^"]*)"/g)) expect((Number(f[1]) - m.oy) / m.s).toBeGreaterThanOrEqual(band)
        }
  })

  it("draws hangers, posts, towers and piers in whole output px, at least 1 px wide, 2 px at 4K", () => {
    for (const [size, want] of [
      [{ w: 1280, h: 800 }, 1],
      [{ w: 1920, h: 1080 }, 1],
      [{ w: 2560, h: 1440 }, 1],
      [{ w: 3840, h: 2160 }, 2],
    ] as const)
      for (const kind of ["suspension", "arch"] as const) {
        const r = render(spec({ kind, hangers: 200 }), size)
        const comb = paths(body(r.svg)).find((p) => p.attrs.includes('opacity="0.8"'))!
        const rects = [...comb.d.matchAll(/M(-?[\d.]+) (-?[\d.]+)h(-?[\d.]+)v(-?[\d.]+)h(-?[\d.]+)z/g)]
        expect(rects.length).toBeGreaterThan(10)
        for (const m of rects) for (const v of m.slice(1, 6)) expect(Number.isInteger(Number(v)), `${kind} ${size.w}: ${m[0]}`).toBe(true)
        // Hangers are the thinnest marks.
        expect(Math.min(...rects.map((m) => Number(m[3])))).toBe(want)
        const silhouette = paths(body(r.svg))[0]!
        expect(silhouette.d.match(/M(-?\d+) (-?\d+)h(\d+)v(\d+)h(-?\d+)z/g)!.length).toBeGreaterThan(2)
      }
  })

  it("maps whole output px through the crop offset of a bake at another aspect (1280x800 from 16:9)", () => {
    const r = render(spec({ hangers: 80 }), { w: 1280, h: 800 })
    // The group undoes scale and crop; the markup itself is in output px.
    const m = outputMap(makeCtx(r.comp, 1), { w: 1280, h: 800 })
    expect(m.ox).toBeLessThan(0)
    expect(body(r.svg)).toContain(`translate(${Number((-m.ox).toFixed(6))} 0)`)
  })

  it("hangs the main cable from the tower tops (sag 0) down to the deck (sag 1)", () => {
    const cable = (sag: number) => {
      const r = render(spec({ sag, span: 800, towerHeight: 300, x: 0.3 }))
      const c = paths(body(r.svg)).find((p) => p.attrs.includes("stroke=") && !p.attrs.includes("filter"))!
      // Subpaths: left side span, main span, right side span; the main one's middle sample.
      const main = c.d.split("M")[2]!.split("L").map((q) => q.split(",").map(Number))
      return { mid: main[Math.floor(main.length / 2)]![1]!, ends: main[0]![1]! }
    }
    const deck = composition(defaultGeometry()).horizon - 0.035 * 1080
    const taut = cable(0)
    expect(taut.mid).toBeCloseTo(taut.ends, 0)
    const full = cable(1)
    // Down to the deck's top (it rises up to 16 px mid-span), less 3 px of clearance.
    expect(full.mid).toBeGreaterThan(deck - 16 - 3 - 1)
    expect(full.mid).toBeLessThan(deck)
  })

  it("draws no hanger path with hangers 0, and at most its estimate with 200", () => {
    for (const kind of ["suspension", "arch"] as const) {
      expect(paths(body(render(spec({ kind, hangers: 0 })).svg)).some((p) => p.attrs.includes('opacity="0.8"'))).toBe(false)
      const r = render(spec({ kind, hangers: 200, span: 1200 }))
      const n = (paths(body(r.svg)).find((p) => p.attrs.includes('opacity="0.8"'))!.d.match(/z/g) ?? []).length
      expect(n).toBeGreaterThan(100)
      expect(n).toBeLessThanOrEqual(kind === "suspension" ? 200 * 1.9 + 2 : 200)
    }
  })

  it("lamps: none draws no dots and no filter; glow 0 draws dots without a filter; one bounded halo otherwise", () => {
    const none = render(spec({ lamps: "none" })).svg
    expect(none).not.toContain("<filter")
    expect(paths(body(none)).some((p) => p.d.includes("a"))).toBe(false)
    const noGlow = render(spec({ glow: 0 })).svg
    expect(noGlow).not.toContain("<filter")
    expect(paths(body(noGlow)).some((p) => /a\d/.test(p.d))).toBe(true)
    for (const kind of KINDS) {
      const r = render(spec({ kind }))
      const filters = [...r.svg.matchAll(/<filter id="bh\d+"[^>]* height="([^"]*)"/g)]
      expect(filters).toHaveLength(1)
      // The halo's band: its stroke, its blur's reach and the deck's camber, not the canvas.
      expect(Number(filters[0]![1])).toBeLessThan(80)
    }
  })

  it("reflects in a later water layer: one halo filter, used again by the mirror", () => {
    const r = render(spec({}, { horizon: 0.72 }, [{ type: "water", y: "horizon", mirror: 0.5 }]))
    expect([...r.svg.matchAll(/<filter /g)]).toHaveLength(1)
    expect([...r.svg.matchAll(/filter="url\(#bh1\)"/g)]).toHaveLength(2)
    expect(r.svg).toContain("scale(1 -1)")
  })
})

describe("bridge: keep-clear rules and composition anchors", () => {
  it("is boxed for the keep-clear rules, with its clamp at the rule's default margin", () => {
    expect(BOXED).toContain("bridge")
    expect(KEEP_MARGIN).toBe(KEEP_CLEAR.margin.default)
    const comp = composition(defaultGeometry())
    const l = validateSpec(spec({ towerHeight: 900 })).spec!.layers[0]!
    const b = layerBox(l, comp)!
    // The deck runs edge to edge; the box's top is the highest beacon, under the default band.
    expect(b.x0).toBeLessThan(0)
    expect(b.x1).toBeGreaterThan(comp.W)
    expect(b.y0!).toBeGreaterThanOrEqual(comp.barBottom + KEEP_CLEAR.margin.default * comp.H)
    expect(b.cx).toBeCloseTo(comp.focus.x, 6)
    // The box agrees with what renders: its top is no lower than the drawn top.
    const r = render(spec({ towerHeight: 900, sag: 0 }))
    expect(Math.min(...paths(body(r.svg)).map((p) => topY(p.d)))).toBeGreaterThanOrEqual(b.y0! - 0.5)
  })

  it("never trips the bar rule at its defaults, every kind and the tallest towers; a wider margin refuses it with the rule's sentence", () => {
    for (const kind of KINDS)
      for (const deck of ["bar", 0.2, "horizon"]) {
        const v = validateSpec(spec({ kind, deck, ...forKind(kind, { towerHeight: 900 }) }))
        expect(v.errors, `${kind} ${deck}`).toEqual([])
      }
    const wide = validateSpec(spec({ towerHeight: 900 }, { keepClear: { bar: true, margin: 0.1 } }))
    expect(wide.spec).toBeNull()
    expect(wide.errors.join(" ")).toContain("the bridge layer reaches up to y")
    expect(validateSpec(spec({ towerHeight: 900 }, { keepClear: { bar: false, margin: 0.1 } })).errors).toEqual([])
  })

  it("warns when the one-window layout covers its main tower, not at the focus", () => {
    expect(validateSpec(spec({})).warnings).toEqual([])
    const w = validateSpec(spec({ x: 0.1 })).warnings.join(" ")
    expect(w).toContain("the bridge layer at x 192")
    expect(w).toContain("covered by")
  })

  it("reports the half-width the renderer draws, as the keep-clear box does, for a deck at the subject's mirror", () => {
    // The sun is the subject; the bridge's deck mirrors its height, and its
    // tallest towers are clamped under the bar, so the deck moves its half-width.
    const s = { version: 1, seed: 3, layers: [{ type: "sun", r: 40, y: 0.3 }, { type: "bridge", towerHeight: 900, deck: { mirror: "subject", scale: 1 } }] }
    const v = validateSpec(s)
    expect(v.errors).toEqual([])
    const r = render(s)
    const comp = r.comp
    const box = layerBox(v.spec!.layers[1]!, comp, subjectPoint(v.spec!, comp))!
    expect(r.subjects).toHaveLength(2)
    expect(r.subjects[1]!.half).toBeCloseTo(box.half, 9)
    expect(r.subjects[1]!.y).toBeCloseTo(box.cy, 9)
    // Resolved without the subject (the canvas center), the deck would give another width.
    const centered = layerBox(v.spec!.layers[1]!, comp, null)!
    expect(Math.abs(centered.half - box.half)).toBeGreaterThan(1)
    expect(subjectHalf(v.spec!.layers[1]!, comp, (y) => resolvePos(y, "y", comp, subjectPoint(v.spec!, comp)))).toBeCloseTo(box.half, 9)
  })

  it("is the subject a counterweight mirrors, and takes the new anchors", () => {
    const s = spec({}, {}, [{ type: "crescent", x: { mirror: "subject", scale: 1 }, y: 0.3 }])
    const v = validateSpec(s)
    expect(v.errors).toEqual([])
    const r = render(s)
    const comp = r.comp
    expect(r.subjects[0]!.x).toBeCloseTo(comp.focus.x, 6)
    for (const x of ["open", "golden.r", "thirds.br"]) {
      const a = render(spec({ x }))
      expect(Number.isFinite(a.subjects[0]!.x), x).toBe(true)
    }
  })
})

describe("bridge: cost and markup estimates", () => {
  it("costs a strip for its halo: cheap alone, under one blur pass mirrored", () => {
    const one = validateSpec(spec({}))
    expect(one.raster).toBeLessThan(0.5)
    // Mirrored, the bridge (halo included) is drawn twice: still well under one pass on top of the water's own cost.
    const water = validateSpec({ version: 1, layers: [{ type: "water", mirror: 1 }] })
    const mirrored = validateSpec(spec({}, {}, [{ type: "water", mirror: 1 }]))
    expect(mirrored.raster - water.raster).toBeLessThan(0.5)
    // A halo adds less than a tenth of a full-canvas blur.
    expect(BRIDGE.raster({ ...validateSpec(spec({})).spec!.layers[0]! }) - BRIDGE.raster({ ...validateSpec(spec({ glow: 0 })).spec!.layers[0]! })).toBeLessThan(0.1)
  })

  it("bounds its markup by elements x chars at every kind's extremes", () => {
    const variants = [{}, { span: 40, hangers: 200, lampStep: 6 }, { span: 4000, hangers: 200, lampStep: 6 }, { span: 1200, hangers: 200, lampStep: 6, towerHeight: 900 }, { hangers: 0, lamps: "none", span: 40 }]
    for (const kind of KINDS)
      for (const v of variants)
        for (const size of [undefined, { w: 3840, h: 2160 }]) {
          const r = render(spec({ kind, ...forKind(kind, v) }), size)
          expect(r.svg.length - 2000, `${kind} ${JSON.stringify(v)}`).toBeLessThanOrEqual(r.v.elements * BRIDGE.chars!)
        }
  })
})

describe("bridge: the agent surface", () => {
  let lab: typeof import("../src/agent").lab
  beforeAll(async () => {
    const g = globalThis as unknown as { window?: unknown; document?: Record<string, unknown> }
    g.window ??= globalThis
    g.document ??= {}
    g.document.modelContext ??= { registerTool: async () => undefined }
    lab = (await import("../src/agent")).lab
  })

  it("an agent-composed harbor with a bridge validates, composes and reports the bridge as a subject", async () => {
    const harbor = {
      version: 1,
      seed: 12,
      horizon: 0.7,
      layers: [{ type: "sky" }, { type: "sun", r: 110 }, { type: "bridge", kind: "suspension", span: 820, towerHeight: 320 }, { type: "water", y: "horizon", mirror: 0.5 }],
    }
    expect(lab.validateWallpaper(harbor).ok).toBe(true)
    const r = await lab.composeWallpaper(harbor)
    expect(r.ok).toBe(true)
    if (r.ok) expect(r.subjects.map((s) => s.type)).toContain("bridge")
    expect(state.look.lab?.["wallpaper-scene"]?.layers.map((l) => l.type)).toContain("bridge")
  })

  it("refuses a wrong bridge with a sentence that says what is allowed", () => {
    const errs = (b: Record<string, unknown>) => {
      const v = lab.validateWallpaper({ version: 1, layers: [{ type: "bridge", ...b }] }) as { ok: boolean; errors?: string[] }
      expect(v.ok).toBe(false)
      return (v.errors ?? []).join(" ")
    }
    expect(errs({ kind: "cable-stayed" })).toContain("must be one of suspension, arch, viaduct")
    expect(errs({ hangers: 201 })).toContain("must be 0 to 200")
    expect(errs({ hangers: 2.5 })).toContain("must be a whole number")
    expect(errs({ lamps: "#ffcc00" })).toContain('or "none"')
    expect(errs({ sag: 2 })).toContain("must be 0 to 1")
    expect(errs({ towers: 3 })).toContain("unknown param for bridge")
  })
})
