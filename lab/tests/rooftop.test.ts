// The `rooftop` wallpaper primitive (src/wallpaper/places/rooftop.ts): a
// foreground framing layer. Every edge renders, deterministic, in palette
// roles, every part standing on what holds it, out of the bar band, calm
// across the top, honest about its cost, and reachable (and refusable) from
// the agent surface.
import { beforeAll, describe, expect, it } from "vitest"
import { CATALOG, PRIMITIVE_BY_TYPE } from "../src/wallpaper/catalog"
import { ROOFTOP, TOWER_H, edgeOf, rooftopPlan, rooftopTop, type Plan } from "../src/wallpaper/places/rooftop"
import { BOXED, KEEP_CLEAR } from "../src/wallpaper/keepclear"
import { resolvePos } from "../src/wallpaper/anchors"
import { derivePalette } from "../src/wallpaper/palette"
import { composition, defaultGeometry, renderSpec, type DesktopGeometry } from "../src/wallpaper/render"
import { describeCatalog, sceneJsonSchema, validateSpec } from "../src/wallpaper/spec"
import { sceneByName } from "../src/wallpaper/library"
import { BAR_CLEAR } from "../src/wallpaper/places/bridge"
import { state } from "../src/state"

const dark = derivePalette({ background: "#1c1b1a", foreground: "#ece8e1", accent: "#d97a54", polarity: "dark" })
const light = derivePalette({ background: "#f7f2ea", foreground: "#1d2433", accent: "#2f5596", polarity: "light" })
const EDGES = ["auto", "left", "right", "both"] as const
const SIDES = ["left", "center", "right"] as const
const spec = (roof: Record<string, unknown>, extra: Record<string, unknown> = {}) => ({ version: 1, seed: 3, ...extra, layers: [{ type: "rooftop", ...roof }] })

function render(s: unknown, size?: { w: number; h: number }, geo: DesktopGeometry = defaultGeometry(), palette = dark) {
  const v = validateSpec(s)
  expect(v.errors).toEqual([])
  const r = renderSpec(v.spec!, palette, geo, size)
  expect(r.errors).toEqual([])
  return { ...r, v }
}
/** The plan the renderer draws for a spec's one rooftop layer, at a geometry. */
function plan(roof: Record<string, unknown>, extra: Record<string, unknown> = {}, geo: DesktopGeometry = defaultGeometry()): Plan {
  const v = validateSpec(spec(roof, extra))
  expect(v.errors).toEqual([])
  const s = v.spec!
  const comp = composition(geo, s.horizon ?? 0.72, s.composition ?? "right")
  const layer = s.layers[0]!
  return rooftopPlan(layer, comp, (p) => resolvePos(p, "y", comp, null), (p) => resolvePos(p, "x", comp, null), s.seed ?? 1)
}
const body = (svg: string) => svg.slice(svg.indexOf("</defs>") + 7, -"</svg>".length)

describe("rooftop: the catalog entry", () => {
  it("is a registered, free foreground layer (not a subject, not boxed) with ranged, documented params", () => {
    expect(PRIMITIVE_BY_TYPE.get("rooftop")).toBe(ROOFTOP)
    expect(ROOFTOP.subject).toBeFalsy()
    expect((BOXED as readonly string[]).includes("rooftop")).toBe(false)
    expect(CATALOG.filter((p) => p.type === "rooftop")).toHaveLength(1)
    const d = describeCatalog().primitives.find((p) => p.type === "rooftop")!
    expect(Object.keys(d.params).sort()).toEqual(["bulbs", "color", "edge", "glow", "props", "reach", "rim", "top", "towerX", "watertower"].sort())
    for (const [k, def] of Object.entries(d.params)) expect(def.help.length, k).toBeGreaterThan(10)
    expect(d.params.edge).toMatchObject({ kind: "enum", options: [...EDGES], default: "auto" })
    expect(d.params.watertower).toMatchObject({ kind: "bool", default: true })
    expect(d.params.props).toMatchObject({ min: 0, max: 1 })
    render({ version: 1, layers: [d.example] })
  })

  it("is in the generated JSON Schema with every param", () => {
    const items = (sceneJsonSchema() as { properties: { layers: { items: { oneOf: { properties: Record<string, { const?: string; enum?: string[] }> }[] } } } }).properties.layers.items.oneOf
    const b = items.find((i) => i.properties.type!.const === "rooftop")!
    expect(Object.keys(b.properties)).toEqual(expect.arrayContaining(["edge", "top", "reach", "props", "watertower", "towerX", "color", "rim", "bulbs", "glow"]))
    expect(b.properties.edge!.enum).toEqual([...EDGES])
  })
})

describe("rooftop: rendering", () => {
  const extremes = [{}, { top: "bar" }, { top: -0.5 }, { top: 0.2 }, { top: 1 }, { top: 1.5 }, { reach: 0.15 }, { reach: 1 }, { props: 0 }, { props: 1 }, { watertower: false }, { towerX: -0.5 }, { towerX: 1.5 }, { towerX: 0.5 }, { bulbs: "none" }, { glow: 0 }, { glow: 1 }, { rim: "glow" }]
  it("draws every edge, at every param's extremes, without an error or a non-number", () => {
    for (const edge of EDGES)
      for (const e of extremes)
        for (const side of SIDES) {
          const r = render(spec({ edge, ...e }, { composition: side }))
          expect(r.svg, `${edge} ${side} ${JSON.stringify(e)}`).not.toMatch(/NaN|Infinity|undefined/)
          expect(r.subjects).toHaveLength(0)
        }
  })

  it("is byte-identical for the same spec, and the seed moves the props", () => {
    for (const edge of EDGES) {
      const a = render(spec({ edge, props: 1 })).svg
      expect(render(spec({ edge, props: 1 })).svg).toBe(a)
      expect(render(spec({ edge, props: 1 }, { seed: 99 })).svg).not.toBe(a)
    }
  })

  it("paints only the palette roles it names, so it re-themes with the look", () => {
    const colors = (svg: string) => new Set([...body(svg).matchAll(/(?:fill|stroke)="(#[0-9a-f]{6})"/g)].map((m) => m[1]))
    const s = spec({ color: "ground", bulbs: "glow", rim: "accent" })
    expect(colors(render(s).svg)).toEqual(new Set([dark.ground, dark.glow, dark.accent]))
    expect(colors(render(s, undefined, defaultGeometry(), light).svg)).toEqual(new Set([light.ground, light.glow, light.accent]))
    expect(colors(render(spec({ color: "near", bulbs: "none" })).svg)).toEqual(new Set([dark.near]))
  })

  it("bulbs: none draws no poles, dots or filter; glow 0 draws dots without a filter; one bounded halo otherwise", () => {
    expect(plan({ bulbs: "none" }).poles).toBeNull()
    expect(render(spec({ bulbs: "none" })).svg).not.toContain("<filter")
    const g0 = render(spec({ glow: 0 })).svg
    expect(g0).not.toContain("<filter")
    expect(g0).toContain(`fill="${dark.glow}"`)
    const g = render(spec({})).svg
    expect(g.match(/<filter /g)).toHaveLength(1)
    expect(g.match(/feGaussianBlur/g)).toHaveLength(1)
    expect(g).toMatch(/<filter id="rh\d+" filterUnits="userSpaceOnUse"/)
  })

  it("puts the roof at the edge beyond the focus with edge auto, and leaves the opening under the focus with both", () => {
    expect(edgeOf({ edge: "auto" }, composition(defaultGeometry(), 0.72, "right"))).toBe("right")
    expect(edgeOf({ edge: "auto" }, composition(defaultGeometry(), 0.72, "left"))).toBe("left")
    expect(edgeOf({ edge: "auto" }, composition(defaultGeometry(), 0.72, "center"))).toBe("both")
    for (const side of SIDES) {
      const comp = composition(defaultGeometry(), 0.72, side)
      const p = plan({ edge: "both", reach: 0.5 }, { composition: side })
      // No segment covers the focus: it shows between the two roofs.
      expect(p.segments.some((s) => s.x0 <= comp.focus.x && s.x1 >= comp.focus.x), side).toBe(false)
      expect(p.segments.some((s) => s.x0 < 0)).toBe(true)
      expect(p.segments.some((s) => s.x1 > comp.W)).toBe(true)
    }
  })

  it("keeps the roofline in the lower part of the canvas, and the default leaves the bottom fifth to the roof", () => {
    const d = plan({})
    expect(d.roof).toBeCloseTo(0.8 * 1080, 6)
    for (const top of ["bar", -0.5, 0, 0.2, 1, 1.5]) {
      const p = plan({ top })
      expect(p.roof).toBeGreaterThanOrEqual(0.55 * 1080)
      expect(p.roof).toBeLessThanOrEqual(1080 - 8)
    }
  })
})

describe("rooftop: every part touches what holds it", () => {
  const cases: [Record<string, unknown>, Record<string, unknown>][] = []
  for (const edge of EDGES) for (const side of SIDES) for (const seed of [1, 3, 17, 99, 1234]) cases.push([{ edge, props: 1 }, { composition: side, seed }])
  cases.push([{ top: 0.56, props: 1 }, { seed: 5 }], [{ reach: 0.15, props: 1 }, { seed: 8 }], [{ reach: 1, edge: "left", props: 1 }, { seed: 2 }])

  it("each parapet run meets the next: a roof is continuous from its edge to its open end", () => {
    for (const [r, e] of cases) {
      const p = plan(r, e)
      expect(p.segments.length).toBeGreaterThan(0)
      for (let i = 1; i < p.segments.length; i++) {
        const a = p.segments[i - 1]!
        const b = p.segments[i]!
        // Either the same roof (shared end) or the next roof across an opening.
        if (p.edge !== "both" || b.x0 - a.x1 < 1e-6) expect(b.x0).toBeCloseTo(a.x1, 9)
      }
    }
  })

  it("every prop stands whole on one parapet run, its base on that run's top", () => {
    let n = 0
    for (const [r, e] of cases)
      for (const q of plan(r, e).props) {
        const p = plan(r, e)
        const s = p.segments.find((g) => q.x0 >= g.x0 && q.x1 <= g.x1)
        expect(s, `${q.kind} at ${q.x0}`).toBeDefined()
        expect(q.base).toBe(s!.top)
        expect(q.top).toBeLessThan(q.base)
        n++
      }
    expect(n).toBeGreaterThan(50)
  })

  it("the water tower's legs stand on the roof, the platform on the stand, the barrel on the platform and the cap on the barrel", () => {
    let n = 0
    for (const [r, e] of cases) {
      const p = plan(r, e)
      const t = p.tower
      if (!t) continue
      n++
      const s = p.segments.find((g) => t.x0 >= g.x0 && t.x1 <= g.x1)
      expect(s, JSON.stringify(r)).toBeDefined()
      expect(t.base).toBe(s!.top)
      expect(t.stand).toBeLessThan(t.base)
      expect(t.platform).toBeLessThan(t.stand)
      expect(t.barrel).toBeLessThan(t.platform)
      expect(t.apex).toBeLessThan(t.barrel)
      expect(t.top).toBeLessThan(t.apex)
      expect(t.base - t.top).toBeCloseTo(TOWER_H * p.u, 6)
    }
    expect(n).toBe(cases.length)
    expect(plan({ watertower: false }).tower).toBeNull()
  })

  it("the bulb cable hangs from the two pole tops, the poles stand on the roof, and neither the tower nor a tree is between them", () => {
    let n = 0
    for (const [r, e] of cases) {
      const p = plan(r, e)
      if (!p.poles) continue
      n++
      for (const q of p.poles) {
        expect(p.segments.some((g) => q.x > g.x0 && q.x < g.x1 && g.top === q.base)).toBe(true)
        expect(q.top).toBeLessThan(q.base)
      }
      const [a, b] = p.poles
      expect(b.x).toBeGreaterThan(a.x)
      if (p.tower) expect(p.tower.x1 <= a.x || p.tower.x0 >= b.x).toBe(true)
      for (const q of p.props) if (q.kind === "tree") expect(q.x1 <= a.x || q.x0 >= b.x).toBe(true)
    }
    expect(n).toBeGreaterThan(cases.length / 2)
    // In the markup: the cable path starts and ends at the pole tops.
    const s = spec({ edge: "left", glow: 0 })
    const r = render(s)
    const p = plan({ edge: "left", glow: 0 })
    const cable = [...body(r.svg).matchAll(/<path d="(M[^"]*)" fill="none"/g)][0]![1]!
    const pts = cable.slice(1).split("L").map((q) => q.split(",").map(Number))
    expect(pts[0]![0]).toBeCloseTo(p.poles![0].x, 0)
    expect(pts[0]![1]).toBeCloseTo(p.poles![0].top, 0)
    expect(pts[pts.length - 1]![0]).toBeCloseTo(p.poles![1].x, 0)
    expect(pts[pts.length - 1]![1]).toBeCloseTo(p.poles![1].top, 0)
  })
})

describe("rooftop: the bar band", () => {
  it("never reaches the keep-clear band at any roofline, bar height or output size (plan, halo included)", () => {
    for (const geo of [defaultGeometry(), defaultGeometry(1280, 800), { w: 1920, h: 1080, barBottom: 200 }, { w: 1920, h: 1080, barBottom: 500 }])
      for (const top of ["bar", -0.5, 0, 0.3, 0.55, 0.8, 1])
        for (const edge of EDGES) {
          const p = plan({ top, edge, props: 1 }, {}, geo)
          const comp = composition(geo, 0.72, "right")
          const band = comp.barBottom + Math.max(BAR_CLEAR, KEEP_CLEAR.margin.default * comp.H)
          expect(rooftopTop(p), `${JSON.stringify(top)} ${edge} bar ${geo.barBottom}`).toBeGreaterThanOrEqual(band)
        }
  })

  it("draws no filter region above the band, even with the roof at its highest", () => {
    for (const geo of [defaultGeometry(), { w: 1920, h: 1080, barBottom: 200 }]) {
      const r = render(spec({ top: "bar", glow: 1 }), undefined, geo)
      const band = r.comp.barBottom + Math.max(BAR_CLEAR, KEEP_CLEAR.margin.default * r.comp.H)
      for (const m of r.svg.matchAll(/<filter id="rh\d+" filterUnits="userSpaceOnUse" x="[^"]*" y="([^"]*)"/g)) expect(Number(m[1])).toBeGreaterThanOrEqual(band - 0.5)
    }
  })

  it("passes the keep-clear rules at every edge (it is not boxed, and never trips them)", () => {
    for (const edge of EDGES) {
      const v = validateSpec(spec({ edge, top: "bar" }, { keepClear: { bar: true, margin: 0.1 } }))
      expect(v.errors).toEqual([])
    }
  })
})

describe("rooftop: cost and markup estimates", () => {
  it("is cheap: under half a blur pass at its densest", () => {
    const v = validateSpec(spec({ props: 1, glow: 1, top: 0.55 }))
    expect(v.raster).toBeLessThan(0.5)
  })
  it("bounds its markup by elements x chars at every edge's extremes and at 4K", () => {
    for (const edge of EDGES)
      for (const v of [{}, { props: 1 }, { props: 1, reach: 1 }, { props: 1, top: 0.55, rim: "glow" }, { props: 0, bulbs: "none", watertower: false }])
        for (const size of [undefined, { w: 3840, h: 2160 }]) {
          const r = render(spec({ edge, ...v }), size)
          expect(r.svg.length - 2000, `${edge} ${JSON.stringify(v)}`).toBeLessThanOrEqual(r.v.elements * ROOFTOP.chars!)
        }
  })
})

describe("rooftop: the library and the agent surface", () => {
  let lab: typeof import("../src/agent").lab
  beforeAll(async () => {
    const g = globalThis as unknown as { window?: unknown; document?: Record<string, unknown> }
    g.window ??= globalThis
    g.document ??= {}
    g.document.modelContext ??= { registerTool: async () => undefined }
    lab = (await import("../src/agent")).lab
  })

  it("ships Rooftop dusk in the scene library, valid and rendering under both polarities", () => {
    const s = sceneByName("rooftop-dusk")!
    expect(s).toBeDefined()
    expect(s.title).toBe("Rooftop dusk")
    expect(s.scene.layers.map((l) => l.type)).toContain("rooftop")
    for (const pal of [dark, light]) expect(renderSpec(s.scene, pal, defaultGeometry()).errors).toEqual([])
  })

  it("an agent-composed dusk with a rooftop validates and composes", async () => {
    const dusk = { version: 1, seed: 12, layers: [{ type: "sky" }, { type: "sun", r: 110 }, { type: "ridges", count: 2 }, { type: "rooftop", edge: "left", bulbs: "glow" }] }
    expect(lab.validateWallpaper(dusk).ok).toBe(true)
    const r = await lab.composeWallpaper(dusk)
    expect(r.ok).toBe(true)
    expect(state.look.lab?.["wallpaper-scene"]?.layers.map((l) => l.type)).toContain("rooftop")
  })

  it("refuses a wrong rooftop with a sentence that says what is allowed", () => {
    const errs = (b: Record<string, unknown>) => {
      const v = lab.validateWallpaper({ version: 1, layers: [{ type: "rooftop", ...b }] }) as { ok: boolean; errors?: string[] }
      expect(v.ok).toBe(false)
      return (v.errors ?? []).join(" ")
    }
    expect(errs({ edge: "top" })).toContain("must be one of auto, left, right, both")
    expect(errs({ props: 2 })).toContain("must be 0 to 1")
    expect(errs({ reach: 0.1 })).toContain("must be 0.15 to 1")
    expect(errs({ bulbs: "#ffcc00" })).toContain('or "none"')
    expect(errs({ watertower: "yes" })).toMatch(/true or false|boolean/)
    expect(errs({ towers: 3 })).toContain("unknown param for rooftop")
  })
})
