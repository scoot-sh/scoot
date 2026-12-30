// The G-buffer (chain/idrules.ts, idmap.ts, gbuffer.ts): every primitive
// classified, the scene in ID mode (only solid layers, flat ID colors, the
// same shapes as the scene, no light, no anti-aliasing), the ID table and its
// depths, resolving a raster's mixed pixels, layer scopes (validation, the
// mask, the plan's GLSL), the job the renderer builds, and the cost. The
// browser half (the ID raster drawn, decoded by a stage, determinism) is
// scripts/gbuffer-check.cjs.
import { existsSync, readFileSync, readdirSync } from "node:fs"
import { resolve } from "node:path"
import { afterAll, beforeAll, describe, expect, it } from "vitest"
import { CATALOG, PRIMITIVE_BY_TYPE } from "../src/wallpaper/catalog"
import { ID_RULES, idKind, idLayers } from "../src/wallpaper/chain/idrules"
import { fadingGradients, idMarkup } from "../src/wallpaper/chain/idmap"
import { blendOf, idHex, idView, inScope, MAX_IDS, resolveIds, scopeMask } from "../src/wallpaper/chain/gbuffer"
import { planChain, planJob, PASS_TAPS } from "../src/wallpaper/chain/plan"
import { CHAIN_PRELUDE, GBUFFER_PRELUDE } from "../src/wallpaper/chain/glsl"
import { chainReadsGbuffer } from "../src/wallpaper/chain/job"
import { planStage } from "../src/wallpaper/chain/validate"
import { COST, LIMITS, rasterCost, specHash, validateSpec, type SceneSpec } from "../src/wallpaper/spec"
import { defaultGeometry, renderSpec } from "../src/wallpaper/render"
import { derivePalette } from "../src/wallpaper/palette"
import type { IdEntry } from "../src/wallpaper/chain/types"
import type { Scene3dJob } from "../src/wallpaper/gl/jobs"
import type { Params } from "../src/wallpaper/catalog"
import { registerFixtureStages } from "./chain/fixture-stages"
import { GL_DETERMINISM_SCENES } from "../scripts/gl-determinism-scenes"
import { scene3dCost } from "../src/wallpaper/gl/scene3d/prim"
import { sceneCounts } from "../src/wallpaper/gl/scene3d/build"
import { sceneModel } from "../src/wallpaper/gl/scene3d/view"

let off: () => void
beforeAll(() => (off = registerFixtureStages()))
afterAll(() => off())

const palette = derivePalette({ background: "#14161c", foreground: "#e6e1d6", accent: "#e0a458", polarity: "dark" })
const valid = (raw: unknown): SceneSpec => {
  const v = validateSpec(raw)
  if (!v.spec) throw new Error(v.errors.join("; "))
  return v.spec
}
const render = (spec: SceneSpec, size = { w: 640, h: 360 }, gl?: Parameters<typeof renderSpec>[5]) => renderSpec(spec, palette, defaultGeometry(1920, 1080), size, undefined, gl)
/** A spec read from a file, with a G-buffer probe appended (grain 0: the probe adds none, but keep the chain valid anyway). */
const probed = (raw: Record<string, unknown>, stage: Record<string, unknown> = { type: "idprobe" }) => valid({ ...raw, grain: 0, style: [stage] })

/**
 * Scenes to draw in ID mode: every scene gl-determinism.cjs renders (between
 * them every layer kind the engine has; tests/gl-determinism-scenes.test.ts
 * keeps that true) and any shipped look's own scene.
 */
const SCENES: [string, Record<string, unknown>][] = [
  ...Object.entries(GL_DETERMINISM_SCENES),
  ...readdirSync(resolve(__dirname, "../../looks"))
    .map((l) => [`look ${l}`, resolve(__dirname, "../../looks", l, "wallpaper.scene.json")] as const)
    .filter(([, f]) => existsSync(f))
    .map(([name, f]): [string, Record<string, unknown>] => [name, JSON.parse(readFileSync(f, "utf8")) as Record<string, unknown>]),
]

/** Every hex fill and stroke in a document's body (after its defs). */
const bodyPaints = (svg: string) => {
  const body = svg.slice(svg.indexOf("</defs>"))
  return [...body.matchAll(/\s(?:fill|stroke)="(#[0-9a-f]{6})"/g)].map((m) => m[1]!)
}
const decode = (hex: string) => {
  const n = parseInt(hex.slice(1), 16)
  return { r: n >> 16, g: (n >> 8) & 255, b: n & 255 }
}

describe("every primitive is classified", () => {
  it("has a rule for each catalog type and none for a type that does not exist", () => {
    const types = CATALOG.map((p) => p.type).sort()
    expect(Object.keys(ID_RULES).sort()).toEqual(types)
  })
  it("switches light off only with params the primitive has, at values its validator accepts", () => {
    for (const [type, rule] of Object.entries(ID_RULES)) {
      if (!rule.params) continue
      const prim = PRIMITIVE_BY_TYPE.get(type)!
      for (const k of Object.keys(rule.params)) expect(prim.params, `${type}.${k}`).toHaveProperty(k)
      const v = validateSpec({ version: 1, layers: [{ type, ...rule.params }] })
      expect(v.errors, type).toEqual([])
    }
  })
  it("classifies the solid set, the atmosphere set and the filters as the design says", () => {
    const kinds = (k: string) =>
      Object.keys(ID_RULES)
        .filter((t) => idKind({ ...Object.fromEntries(Object.entries(PRIMITIVE_BY_TYPE.get(t)!.params).map(([p, d]) => [p, d.default])), type: t }) === k)
        .sort()
    expect(kinds("solid")).toEqual(["bridge", "building", "crescent", "cypresses", "dunes", "emblem", "fill", "forest", "lowpoly", "peak", "ridges", "rooftop", "scene3d", "sky", "skyline", "spires", "sun", "terrain3d", "tree", "water", "waves"])
    expect(kinds("atmosphere")).toEqual(["aurora", "birds", "blob", "columns", "glow", "halftone", "linework", "pattern", "rings", "shader", "shadowed", "stars", "texture", "wisp"])
    expect(kinds("filter")).toEqual(["duotone", "outline", "pixelate"])
  })
  it("calls a fill, a wave band, water, terrain3d or scene3d under half opacity a tint", () => {
    expect(idKind({ type: "scene3d", opacity: 0.49 })).toBe("atmosphere")
    expect(idKind({ type: "scene3d", opacity: 0.5 })).toBe("solid")
    expect(idKind({ type: "fill", opacity: 0.49 })).toBe("atmosphere")
    expect(idKind({ type: "fill", opacity: 0.5 })).toBe("solid")
    expect(idKind({ type: "waves", opacity: 0.2 })).toBe("atmosphere")
    expect(idKind({ type: "water", opacity: 0.3 })).toBe("atmosphere")
    expect(idKind({ type: "water", opacity: 0.92 })).toBe("solid")
    expect(idKind({ type: "terrain3d", opacity: 0.2 })).toBe("atmosphere")
    expect(idKind({ type: "terrain3d", opacity: 1 })).toBe("solid")
    // A faint water layer writes no ID, so it is not priced or drawn in ID mode.
    expect(idLayers([{ type: "sky" }, { type: "water", opacity: 0.3 }, { type: "terrain3d", opacity: 0.1 }], 255).map((l) => l.type)).toEqual(["sky"])
    expect(idKind({ type: "constructor" })).toBe("atmosphere")
    expect(idKind({ type: "__proto__" })).toBe("atmosphere")
  })
})

describe("one layer's markup in ID mode", () => {
  it("recolors every fill and stroke, keeps none, drops shapes filled with a fading gradient, and strips opacity and filters", () => {
    const defs = ['<radialGradient id="r1"><stop offset="0" stop-color="#fff" stop-opacity="0.4"/></radialGradient>', '<linearGradient id="l2"><stop offset="0" stop-color="#123456"/><stop offset="1" stop-color="#654321"/></linearGradient>']
    const fading = fadingGradients(defs)
    expect([...fading]).toEqual(["r1"])
    const svg =
      '<ellipse cx="1" cy="2" rx="3" ry="4" fill="url(#r1)"/>' +
      '<rect width="5" height="6" fill="url(#l2)" opacity="0.3" filter="url(#b3)"/>' +
      '<polyline points="0,0 1,1" fill="none" stroke="#abcdef" stroke-opacity="0.5"/>' +
      '<g filter="url(#b4)" fill-opacity="0.2"><path d="M0 0" fill="#111111"/></g>'
    const out = idMarkup(svg, fading, (n, count) => idHex(9, 100, n * 10 + count))
    // Three shapes drawn (the ellipse dropped): sub-indices 0, 1, 2 of 3.
    expect(out).toBe('<rect width="5" height="6" fill="#096403"/><polyline points="0,0 1,1" fill="none" stroke="#09640d"/><g><path d="M0 0" fill="#096417"/></g>')
  })
  it("keeps a shape with a fading fill that also has a stroke", () => {
    const out = idMarkup('<circle r="2" fill="url(#r1)" stroke="#ffffff"/>', new Set(["r1"]), () => "#010203")
    expect(out).toBe('<circle r="2" fill="#010203" stroke="#010203"/>')
  })
})

describe("the scene in ID mode", () => {
  it("has room for every scene here but the few near the raster budget", () => {
    expect(SCENES.filter(([, raw]) => !validateSpec({ ...raw, grain: 0, style: [{ type: "idprobe" }] }).spec).map(([name]) => name)).toEqual(["shader-low", "room"])
  })
  for (const [name, raw] of SCENES) {
    it(`draws only its solid layers, in ID colors, with no light, for ${name}`, () => {
      const v = validateSpec({ ...raw, grain: 0, style: [{ type: "idprobe" }] })
      // A scene near the raster budget (a terrain3d scene) has no room for the G-buffer: refused for that, and for nothing else.
      if (!v.spec) {
        expect(v.errors).toEqual([expect.stringMatching(/^layers: too slow to rasterize: .*\(the style chain [\d.]+ of them\)/)])
        expect(validateSpec(raw).errors).toEqual([])
        return
      }
      const spec = v.spec
      const r = render(spec, { w: 960, h: 540 }, () => "data:image/png;base64,AAAA")
      expect(r.errors).toEqual([])
      const g = r.style!.gbuffer!
      expect(g.svg).toContain('shape-rendering="crispEdges"')
      expect(g.svg).toContain('image-rendering="pixelated"')
      const body = g.svg.slice(g.svg.indexOf("</defs>"))
      expect(body).not.toMatch(/\s(?:opacity|fill-opacity|stroke-opacity|filter)="/)
      // Every ID in the table is a solid layer, at its index + 1.
      const solid = spec.layers.map((l, i) => (idKind(l) === "solid" ? i : -1)).filter((i) => i >= 0)
      expect(g.ids.map((e) => e.layer)).toEqual(solid)
      for (const e of g.ids) {
        expect(e.r).toBe(e.layer + 1)
        expect(e.type).toBe(spec.layers[e.layer]!.type)
      }
      // Every color the body paints is an ID the table holds, its B under the sub count, its G in the depth span.
      const byR = new Map(g.ids.map((e) => [e.r, e]))
      for (const hex of bodyPaints(g.svg)) {
        const { r: R, g: G, b: B } = decode(hex)
        const e = byR.get(R)
        expect(e, `${hex} in ${name}`).toBeDefined()
        expect(B).toBeLessThan(e!.subs)
        expect(G).toBeGreaterThanOrEqual(e!.depth[0])
        expect(G).toBeLessThanOrEqual(e!.depth[1])
      }
    })
  }
  it("puts the sky at depth 0, each later solid layer nearer, the nearest at 255", () => {
    const spec = probed({ version: 1, layers: [{ type: "sky" }, { type: "glow" }, { type: "sun" }, { type: "ridges", count: 4 }, { type: "stars" }, { type: "forest" }] })
    const { ids } = render(spec).style!.gbuffer!
    expect(ids.map((e) => [e.type, e.r, e.subs, e.depth])).toEqual([
      ["sky", 1, 1, [0, 0]],
      // The stack spans G 1..255: no layer's far end shares the sky's 0.
      ["sun", 3, 1, [86, 86]],
      // Four bands, one depth step each, between the sun's and the forest's.
      ["ridges", 4, 4, [107, 170]],
      ["forest", 6, ids[3]!.subs, [255, 255]],
    ])
    expect(ids[3]!.subs).toBeGreaterThan(10)
  })
  it("gives each ridge band its own sub-index and depth, far to near, and draws the same lines as the scene", () => {
    const spec = probed({ version: 1, seed: 11, layers: [{ type: "sky" }, { type: "ridges", count: 5, mist: 0.6 }] })
    const r = render(spec)
    const g = r.style!.gbuffer!
    const bands = [...g.svg.matchAll(/<polygon points="([^"]+)" fill="(#[0-9a-f]{6})"/g)]
    expect(bands).toHaveLength(5)
    expect(bands.map((m) => decode(m[2]!).b)).toEqual([0, 1, 2, 3, 4])
    const depths = bands.map((m) => decode(m[2]!).g)
    expect([...depths].sort((a, b) => a - b)).toEqual(depths)
    expect(depths.at(-1)).toBe(255)
    // The same shapes as the scene: every band's outline is in the scene's SVG.
    for (const m of bands) expect(r.svg).toContain(`points="${m[1]}"`)
    // The mist (a fading gradient band) is gone: the sky's is the one rect.
    expect(g.svg.match(/<rect/g)).toHaveLength(1)
  })
  it("draws a sun's disc without its halo or print dots, keeping its band cuts", () => {
    const spec = probed({ version: 1, layers: [{ type: "sun", halo: 3, bands: 5, halftone: "ink" }] })
    const g = render(spec).style!.gbuffer!
    const body = g.svg.slice(g.svg.indexOf("</defs>"))
    expect(body.match(/<circle/g)).toHaveLength(1)
    expect(body).toContain('mask="url(#')
    expect(body).not.toContain("<ellipse")
  })
  it("draws water as its surface alone", () => {
    const spec = probed({ version: 1, layers: [{ type: "sky" }, { type: "peak" }, { type: "water", y: 0.7, mirror: 0.8 }] })
    const g = render(spec).style!.gbuffer!
    expect(g.svg).not.toContain("scale(1 -1)")
    expect(g.svg).toMatch(/<rect x="0" y="756" width="1920" height="324" fill="#03ff00"\/>/)
  })
  // The light an ID rule switches off never moves a shape: each shape the ID render draws, the scene's own
  // render draws at the same place. Each solid type at its defaults, with its light on, and where it can at a
  // config that reaches the ceiling under the bar (where a beacon's halo room once moved a skyline's masts and
  // landmark). Water draws its own surface rect, and terrain3d and scene3d a GL bitmap: each has its own test.
  const LIT: Record<string, Params[]> = {
    sun: [{ halo: 6, halftone: "ink", bands: 4 }, { y: 0.05, r: 600, halo: 6, bands: 6 }],
    ridges: [{ count: 8, mist: 1, peakHeight: 600 }],
    lowpoly: [{ edge: "accent", edgeOpacity: 1, peakHeight: 600 }],
    spires: [{ rim: "glow", height: 900, count: 7 }],
    tree: [{ height: 1200 }],
    cypresses: [{ height: 500, count: 9 }],
    building: ["pagoda", "cabin", "house", "tower", "observatory"].map((kind) => ({ kind, size: 4 })),
    emblem: ["sun", "planet", "peak", "arch", "wave", "tree", "sprout"].map((kind) => ({ kind, size: 600, shadow: "ink" })),
    skyline: [
      { archetype: "harbor", rim: "glow", beacons: "red", mist: 0.5 },
      { archetype: "harbor", height: 900, landmarkHeight: 900, rim: "glow", beacons: "red", mist: 0.5 },
      ...["harbor", "rain", "desert", "riverside", "alpine"].map((archetype) => ({ archetype, height: 900, landmarkHeight: 1000, rim: "glow", beacons: "red", roof: 1 })),
    ],
    bridge: [{ kind: "suspension", towerHeight: 900, lamps: "glow", glow: 1 }, { kind: "arch", towerHeight: 900 }, { kind: "viaduct" }],
    rooftop: [
      { edge: "both", reach: 1, props: 1, rim: "glow", bulbs: "glow", glow: 1 },
      { edge: "left", top: 0.55, reach: 1, props: 1, rim: "glow", bulbs: "glow", glow: 1 },
    ],
    waves: [{ count: 6 }],
  }
  const SHAPE_TAG = /<(rect|circle|ellipse|polygon|polyline|path|line)\b([^>]*?)\/?>/g
  const GEOMETRY = /\s(d|points|x|y|width|height|cx|cy|r|rx|ry|x1|y1|x2|y2|transform)="([^"]*)"/g
  /** Each shape's tag and geometry (no paint, no opacity), as a set. */
  const shapes = (svg: string) => new Set([...svg.matchAll(SHAPE_TAG)].map((m) => [m[1], ...[...m[2]!.matchAll(GEOMETRY)].map((g) => `${g[1]}=${g[2]}`)].join(" ")))
  const drawnThrough = Object.keys(ID_RULES).filter((t) => t !== "water" && t !== "terrain3d" && t !== "scene3d" && idKind({ type: t }) === "solid")
  it("checks every solid type the ID render draws through its primitive", () => {
    expect(drawnThrough).toEqual(["sky", "sun", "crescent", "ridges", "lowpoly", "peak", "spires", "dunes", "forest", "cypresses", "tree", "building", "skyline", "bridge", "rooftop", "waves", "fill", "emblem"])
    for (const t of Object.keys(LIT)) expect(drawnThrough).toContain(t)
  })
  for (const type of drawnThrough) {
    it(`draws a ${type}'s shapes where the scene draws them: switching its light off moves none`, () => {
      for (const extra of [{}, ...(LIT[type] ?? [])]) {
        // keepClear off: a sun or spires this big reaches into the bar band (the skyline and the bridge clamp themselves).
        const spec = probed({ version: 1, seed: 5, keepClear: { bar: false }, layers: [{ type: "sky" }, { type, ...extra }] })
        const r = render(spec, { w: 1920, h: 1080 })
        expect(r.errors).toEqual([])
        const color = shapes(r.svg)
        const id = shapes(r.style!.gbuffer!.svg)
        expect(id.size, `${type} ${JSON.stringify(extra)}`).toBeGreaterThan(type === "sky" || type === "fill" ? 0 : 1)
        expect([...id].filter((s) => !color.has(s)), `${type} ${JSON.stringify(extra)}`).toEqual([])
      }
    })
  }
  it("draws no skyline beacon in ID mode, keeping the room it takes above the tips", () => {
    const spec = probed({ version: 1, seed: 5, layers: [{ type: "sky" }, { type: "skyline", archetype: "harbor", height: 900, landmarkHeight: 900, beacons: "red" }] })
    const r = render(spec, { w: 1920, h: 1080 })
    // A halo is a circle of two arcs; the scene draws them, the ID map does not.
    const halo = /a[\d.]+ [\d.]+ 0 1 0 /
    expect(r.svg).toMatch(halo)
    expect(r.style!.gbuffer!.svg).not.toMatch(halo)
  })
  it("draws no rooftop bulb in ID mode, keeping the poles and the cable", () => {
    const spec = probed({ version: 1, seed: 5, layers: [{ type: "sky" }, { type: "rooftop", edge: "both", reach: 1, bulbs: "glow", glow: 1 }] })
    const r = render(spec, { w: 1920, h: 1080 })
    // The bulbs are one path of round dots, two arcs each and never closed (a tree's crown clumps end in z);
    // the scene draws them, the ID map does not.
    const bulb = /a\d+ \d+ 0 1 0 -\d+ 0(?:M|")/
    expect(r.svg).toMatch(bulb)
    expect(r.style!.gbuffer!.svg).not.toMatch(bulb)
    // The cable (an unfilled path) still draws.
    expect(r.style!.gbuffer!.svg).toMatch(/fill="none"/)
  })
  it("leaves the IDs under a filter layer, a shadow and an atmosphere layer as they are", () => {
    const base = [{ type: "sky" }, { type: "ridges", count: 2 }]
    const plain = render(probed({ version: 1, layers: base })).style!.gbuffer!
    const over = render(probed({ version: 1, layers: [...base, { type: "shadowed" }, { type: "duotone", colors: ["ink", "paper"] }, { type: "pattern" }, { type: "linework" }] })).style!.gbuffer!
    expect(over.svg).toBe(plain.svg)
  })
  it("asks for terrain3d's ID bitmap with its ID and depth step, and embeds it", () => {
    const spec = probed({ version: 1, layers: [{ type: "sky" }, { type: "terrain3d", detail: 32 }, { type: "tree" }] })
    const pending = render(spec)
    const idJob = pending.gl.jobs.find((j) => j.kind === "terrain3d" && j.id)
    // Its far end is 1, above the sky's 0.
    expect(idJob).toMatchObject({ id: { r: 2, g0: 1, g1: 128 } })
    // The scene waits for both bitmaps (its color one and its ID one).
    expect(pending.gl.jobs.filter((j) => j.kind === "terrain3d")).toHaveLength(2)
    expect(pending.gl.pending).toEqual([1, 1])
    const done = render(spec, undefined, (j) => (j.kind === "terrain3d" && j.id ? "data:image/png;base64,SUQ=" : "data:image/webp;base64,Q09M"))
    expect(done.gl.pending).toEqual([])
    expect(done.style!.gbuffer!.svg).toContain("data:image/png;base64,SUQ=")
    expect(done.style!.gbuffer!.svg).not.toContain("Q09M")
    expect(done.svg).not.toContain("SUQ=")
    expect(done.style!.gbuffer!.ids.find((e) => e.type === "terrain3d")!.depth).toEqual([1, 128])
  })
  it("asks for a scene3d layer's ID bitmap with its ID and depth step, embeds it, and scopes stages to it", () => {
    const room = { type: "scene3d", set: { desk: { w: 1.6, d: 0.7, y: 0.75 }, wall: { z: -0.45 }, window: { x: 0.1, y: 1.4, w: 1, h: 0.9 } }, nodes: [{ kind: "turntable", at: [0, 0, 0], yaw: -12 }], light: { bands: 4, ao: 0 } }
    const layers = [{ type: "sky" }, { type: "sun", x: "set:window", y: "set:window", r: 60 }, room]
    const spec = probed({ version: 1, layers })
    const pending = render(spec)
    const color = pending.gl.jobs.find((j) => j.kind === "scene3d" && !j.id) as Scene3dJob
    const idJob = pending.gl.jobs.find((j) => j.kind === "scene3d" && j.id) as Scene3dJob | undefined
    // Its own R (index + 1), its depth step the nearest of the stack (the sun's is the other half).
    expect(idJob).toMatchObject({ id: { r: 3, g0: 128, g1: 255 } })
    // The same room, camera and framing as its color job (its colors are placeholders: the ID draw reads none).
    for (const k of ["model", "anchorX", "seed", "W", "H", "w", "h"] as const) expect(idJob![k], k).toEqual(color[k])
    expect(pending.gl.pending).toEqual([2, 2])
    const done = render(spec, undefined, (j) => (j.kind === "scene3d" && j.id ? "data:image/png;base64,SUQ=" : "data:image/webp;base64,Q09M"))
    expect(done.gl.pending).toEqual([])
    expect(done.style!.gbuffer!.svg).toContain("data:image/png;base64,SUQ=")
    expect(done.svg).not.toContain("SUQ=")
    expect(done.style!.gbuffer!.ids.find((e) => e.type === "scene3d")).toEqual({ r: 3, layer: 2, type: "scene3d", subs: 1, depth: [128, 255] })
    // A stage scoped to the sky leaves the room's ID out; one scoped to the room (by index or type) takes only it.
    const scope = (s: Record<string, unknown>) => {
      const job = render(valid({ version: 1, grain: 0, layers, style: [{ type: "invert", ...s }] })).style!
      return [1, 2, 3].filter((r) => inScope(job.stages[0]!.scope!, r))
    }
    expect(scope({ layers: ["sky"] })).toEqual([1])
    expect(scope({ layers: [2] })).toEqual([3])
    expect(scope({ layers: ["scene3d"] })).toEqual([3])
    expect(scope({ exceptLayers: ["scene3d"] })).toEqual([1, 2])
    // Faint, it is a tint: no ID job, no entry, and a scope naming it is refused.
    const faint = [layers[0], layers[1], { ...room, opacity: 0.3 }]
    const tint = render(probed({ version: 1, layers: faint }))
    expect(tint.gl.jobs.some((j) => j.kind === "scene3d" && j.id)).toBe(false)
    expect(tint.style!.gbuffer!.ids.map((e) => e.type)).toEqual(["sky", "sun"])
    expect(validateSpec({ version: 1, grain: 0, layers: faint, style: [{ type: "invert", layers: [2] }] }).spec).toBeNull()
  })
  it("leaves a terrain3d ID bitmap's data URL out of the render limit, as the scene's renderer does", () => {
    const spec = probed({ version: 1, layers: [{ type: "sky" }, { type: "terrain3d", detail: 32 }, { type: "tree" }] })
    // A 4K bitmap's URL can be several million characters; the limit counts markup only.
    const big = "data:image/png;base64," + "A".repeat(200_000)
    const limits = { chars: 100_000, ms: 60_000 }
    const r = renderSpec(spec, palette, defaultGeometry(1920, 1080), { w: 640, h: 360 }, limits, (j) => (j.kind === "terrain3d" && j.id ? big : "data:image/webp;base64,Q09M"))
    expect(r.errors).toEqual([])
    expect(r.style!.gbuffer!.svg).toContain(big)
    // Markup past the limit is still refused.
    const tight = renderSpec(spec, palette, defaultGeometry(1920, 1080), { w: 640, h: 360 }, { chars: 50, ms: 60_000 }, () => "data:image/webp;base64,Q09M")
    expect(tight.errors.some((e) => e.startsWith("ID map: ") && e.includes("render limit"))).toBe(true)
  })
  it("is deterministic, and a chain that does not read the G-buffer gets no ID map and the same scene", () => {
    // A small terrain under a sun: room for the G-buffer, and a terrain3d ID job when the chain reads it.
    const raw = { version: 1, seed: 5, layers: [{ type: "sky" }, { type: "sun", x: "focus", y: 0.45, r: 90 }, { type: "terrain3d", detail: 32 }] }
    expect(render(probed(raw)).gl.jobs.some((j) => j.kind === "terrain3d" && j.id)).toBe(true)
    const a = render(probed(raw)).style!.gbuffer!.svg
    const b = render(probed(raw)).style!.gbuffer!.svg
    expect(a).toBe(b)
    const plain = render(valid({ ...raw, grain: 0, style: [{ type: "invert" }] }))
    expect(plain.style!.gbuffer).toBeNull()
    expect(plain.gl.jobs.some((j) => j.kind === "terrain3d" && j.id)).toBe(false)
    expect(plain.svg).toBe(render(probed(raw)).svg)
  })
  it("draws only the first 255 layers' IDs (R is a byte): the limit is far above LIMITS.layers", () => {
    expect(MAX_IDS).toBe(255)
    expect(MAX_IDS).toBeGreaterThan(LIMITS.layers)
  })
})

describe("resolving a drawn ID raster", () => {
  const ids: IdEntry[] = [
    { r: 1, layer: 0, type: "sky", subs: 1, depth: [0, 0] },
    { r: 3, layer: 2, type: "ridges", subs: 3, depth: [100, 200] },
    { r: 5, layer: 4, type: "tree", subs: 1, depth: [255, 255] },
  ]
  const raster = (rows: number[][][]) => {
    const h = rows.length
    const w = rows[0]!.length
    const px = new Uint8Array(w * h * 4)
    rows.forEach((row, y) => row.forEach((p, x) => px.set(p, (y * w + x) * 4)))
    return { px, w, h }
  }
  const at = (px: Uint8Array, w: number, x: number, y: number) => Array.from(px.slice((y * w + x) * 4, (y * w + x) * 4 + 4))
  it("keeps valid IDs, zeroes uncovered pixels, and keeps a one-pixel-thin layer", () => {
    const S = [1, 0, 0, 255]
    const T = [5, 255, 0, 255]
    const { px, w, h } = raster([
      [S, S, S, S],
      [T, T, T, T],
      [S, S, [9, 9, 9, 0], S],
    ])
    expect(resolveIds(px, w, h, ids)).toBe(0)
    expect(at(px, w, 0, 1)).toEqual(T)
    expect(at(px, w, 2, 2)).toEqual([0, 0, 0, 0])
  })
  it("resolves a blend of two IDs to the nearer valid neighbor, and an orphan to nothing", () => {
    const A = [3, 150, 2, 255]
    const B = [5, 255, 0, 255]
    // 4 is no ID of this scene: a blend of 3 and 5, nearer 5 in G.
    const mixed = [4, 230, 1, 255]
    const { px, w, h } = raster([
      [A, mixed, B],
      [[7, 7, 7, 255], [0, 0, 0, 0], [0, 0, 0, 0]],
    ])
    expect(resolveIds(px, w, h, ids)).toBe(2)
    expect(at(px, w, 1, 0)).toEqual(B)
    // Its only valid neighbors are A (diagonal: (1,0) was invalid when read) — so it takes A.
    expect(at(px, w, 0, 1)).toEqual(A)
  })
  it("refuses a blend whose R and B happen to name an ID but whose depth is outside that layer's span", () => {
    // 3 is a layer and B 0 is under its count, but G 50 is not in its [100, 200]: a blend of 1 and 5 in linear light, say.
    const { px, w, h } = raster([[[1, 0, 0, 255], [3, 50, 0, 255], [3, 150, 0, 255]]])
    expect(resolveIds(px, w, h, ids)).toBe(1)
    expect(at(px, w, 1, 0)).toEqual([1, 0, 0, 255])
  })
  it("refuses a sub-index past the layer's count and an R of 0 with coverage", () => {
    const { px, w, h } = raster([[[3, 120, 3, 255], [3, 120, 2, 255], [0, 0, 0, 255]]])
    expect(resolveIds(px, w, h, ids)).toBe(2)
    expect(at(px, w, 0, 0)).toEqual([3, 120, 2, 255])
    expect(at(px, w, 2, 0)).toEqual([3, 120, 2, 255])
  })
  it("resolves a clip-edge blend that happens to be another layer's exact ID (the measured emblem-over-sky case)", () => {
    // ink-range: an emblem part (5, 255, 0) over the sky (1, 0, 0) at 1/3 is (2, 85, 0), the sun's ID.
    const table: IdEntry[] = [
      { r: 1, layer: 0, type: "sky", subs: 1, depth: [0, 0] },
      { r: 2, layer: 1, type: "sun", subs: 1, depth: [85, 85] },
      { r: 5, layer: 4, type: "emblem", subs: 3, depth: [255, 255], clipped: true },
    ]
    const S = [1, 0, 0, 255]
    const E = [5, 255, 0, 255]
    const sun = [2, 85, 0, 255]
    // A straight edge: a run of identical blends, each with a same-ID neighbor, but in no 2 x 2 block.
    const { px, w, h } = raster([
      [S, S, sun, E, E],
      [S, S, sun, E, E],
      [S, S, sun, E, E],
    ])
    expect(resolveIds(px, w, h, table)).toBe(3)
    // Each is a third of the way from the sky to the emblem: the sky.
    for (let y = 0; y < 3; y++) expect(at(px, w, 2, y)).toEqual(S)
    // With no clipped layer, the same raster is drawn crisp: the column is a one-pixel sun shape, kept.
    const crisp = raster([
      [S, S, sun, E, E],
      [S, S, sun, E, E],
      [S, S, sun, E, E],
    ])
    expect(resolveIds(crisp.px, crisp.w, crisp.h, table.map(({ clipped: _, ...e }) => e))).toBe(0)
    expect(at(crisp.px, crisp.w, 2, 1)).toEqual(sun)
  })
  it("resolves a clip-edge blend over a flat fill that names a third fill's ID (flat-planet)", () => {
    // fill#1 (2, 0, 0) and the emblem (6, 200, 0) at 50% are (4, 100, 0): fill#3's exact ID.
    const table: IdEntry[] = [
      { r: 2, layer: 1, type: "fill", subs: 1, depth: [0, 0] },
      { r: 4, layer: 3, type: "fill", subs: 1, depth: [100, 100] },
      { r: 6, layer: 5, type: "emblem", subs: 1, depth: [200, 200], clipped: true },
    ]
    const F = [2, 0, 0, 255]
    const E = [6, 200, 0, 255]
    const F3 = [4, 100, 0, 255]
    const { px, w, h } = raster([
      [F, F, F3, E, E],
      [F, F, F3, E, E],
    ])
    expect(resolveIds(px, w, h, table)).toBe(2)
    expect([F, E].map(String)).toContain(String(at(px, w, 2, 0)))
    expect([F, E].map(String)).toContain(String(at(px, w, 2, 1)))
  })
  it("resolves a blend of two emblem parts that averages to the part between them", () => {
    const table: IdEntry[] = [{ r: 5, layer: 4, type: "emblem", subs: 3, depth: [255, 255], clipped: true }]
    const P0 = [5, 255, 0, 255]
    const P2 = [5, 255, 2, 255]
    const { px, w, h } = raster([
      [P0, P0, [5, 255, 1, 255], P2, P2],
      [P0, P0, [5, 255, 1, 255], P2, P2],
    ])
    expect(resolveIds(px, w, h, table)).toBe(2)
    // At the middle exactly: the second of the pair.
    expect(at(px, w, 2, 0)).toEqual(P2)
  })
  it("keeps a one-pixel ridge band between two bands of its ridge (one layer, two depths)", () => {
    const table: IdEntry[] = [{ r: 3, layer: 2, type: "ridges", subs: 3, depth: [100, 200], clipped: true }]
    const B0 = [3, 100, 0, 255]
    const B1 = [3, 150, 1, 255]
    const B2 = [3, 200, 2, 255]
    const { px, w, h } = raster([B0, B0, B1, B2, B2].map((p) => [p, p, p]))
    expect(resolveIds(px, w, h, table)).toBe(0)
    expect(at(px, w, 1, 2)).toEqual(B1)
  })
  it("keeps a lone valid pixel that is no blend of its neighbors (a one-pixel tree)", () => {
    const S = [1, 0, 0, 255]
    const T = [5, 255, 0, 255]
    const { px, w, h } = raster([
      [S, S, S],
      [S, T, S],
      [S, S, S],
    ])
    expect(resolveIds(px, w, h, ids)).toBe(0)
    expect(at(px, w, 1, 1)).toEqual(T)
  })
  it("blendOf finds the common mix and refuses a pixel off the segment", () => {
    const px = new Uint8Array([1, 0, 0, 255, 5, 255, 0, 255, 2, 85, 0, 255, 2, 85, 9, 255, 4, 85, 0, 255])
    expect(blendOf(px, 8, 0, 4)).toBeCloseTo(1 / 3, 5)
    expect(blendOf(px, 12, 0, 4)).toBe(-1)
    // R 4 at G 85: off the line by more than rounding.
    expect(blendOf(px, 16, 0, 4)).toBe(-1)
    // An endpoint is not a blend.
    expect(blendOf(px, 0, 0, 4)).toBe(-1)
  })
  it("handles a 1 x 1 raster and an empty table", () => {
    const one = new Uint8Array([3, 0, 0, 255])
    expect(resolveIds(one, 1, 1, [])).toBe(1)
    expect(Array.from(one)).toEqual([0, 0, 0, 0])
  })
  it("shows a raster in false color, with edges", () => {
    const { px, w, h } = raster([
      [[1, 0, 0, 255], [3, 200, 0, 255]],
      [[0, 0, 0, 0], [3, 200, 1, 255]],
    ])
    const v = idView(px, w, h)
    expect(v.length).toBe(16)
    for (let i = 3; i < 16; i += 4) expect(v[i]).toBe(255)
    // The sky pixel borders the ridge: an edge, darker than the ridge's own interior pixel would be.
    expect(v[0]! + v[1]! + v[2]!).toBeLessThan(200)
  })
})

describe("layer scopes", () => {
  const layers = [{ type: "sky" }, { type: "glow" }, { type: "ridges" }, { type: "sun" }, { type: "ridges" }]
  const scoped = (scope: Record<string, unknown>, extra: Record<string, unknown> = {}) => validateSpec({ version: 1, grain: 0, layers, style: [{ type: "invert", ...scope, ...extra }] })
  it("takes solid, all, indices and types, and keeps them in canonical place", () => {
    expect(scoped({ layers: "solid" }).errors).toEqual([])
    expect(scoped({ exceptLayers: [3, "sky"] }).errors).toEqual([])
    const v = scoped({ note: "n", layers: ["ridges", 0] })
    expect(Object.keys(v.spec!.style![0]!)).toEqual(["type", "amount", "mix", "quiet", "layers", "note"])
    // Canonical order: indices ascending, then types by name.
    expect(v.spec!.style![0]!.layers).toEqual([0, "ridges"])
  })
  it("hashes two orders of one scope list as one scene", () => {
    const a = scoped({ exceptLayers: ["sky", 3, "ridges", 0] })
    const b = scoped({ exceptLayers: [0, "ridges", 3, "sky"] })
    expect(a.spec!.style![0]!.exceptLayers).toEqual([0, 3, "ridges", "sky"])
    expect(specHash(a.spec)).toBe(specHash(b.spec))
  })
  it("drops layers: all (every pixel: the same as no scope, and the same hash)", () => {
    const all = scoped({ layers: "all" })
    expect(all.spec!.style![0]).not.toHaveProperty("layers")
    expect(specHash(all.spec)).toBe(specHash(scoped({}).spec))
  })
  it("refuses what names no solid layer of this scene, with the reason", () => {
    const errs = (s: Record<string, unknown>) => scoped(s).errors
    expect(errs({ layers: [1] })).toEqual(["style[0].layers[0]: layers[1] is a glow, which writes no ID (atmosphere: light, a transparent gradient): a scope names solid layers"])
    expect(errs({ layers: [9] })).toEqual(["style[0].layers[0]: there is no layers[9] (the scene has 5 layers)"])
    expect(errs({ layers: ["tree"] })).toEqual(["style[0].layers[0]: this scene has no tree layer"])
    expect(errs({ layers: ["stars"] })).toEqual(["style[0].layers[0]: a stars writes no ID (atmosphere: points of light): a scope names solid layers"])
    expect(errs({ layers: ["nope"] })).toEqual(['style[0].layers[0]: "nope" is not a layer type'])
    expect(errs({ layers: [0, 0] })).toEqual(["style[0].layers[1]: is listed twice"])
    expect(errs({ layers: [1.5] })).toEqual(["style[0].layers[0]: a layer index is a whole number from 0"])
    expect(errs({ layers: [true] })).toEqual(["style[0].layers[0]: must be a layer index or a layer type"])
    expect(errs({ layers: [] })[0]).toMatch(/^style\[0\]\.layers: must be "solid", "all", or a list/)
    expect(errs({ layers: "none" })[0]).toMatch(/^style\[0\]\.layers: must be/)
    expect(errs({ exceptLayers: "all" })).toEqual(['style[0].exceptLayers: "all" leaves no pixel for the stage: leave the stage out, or name the layers it skips'])
    expect(errs({ layers: [0], exceptLayers: [2] })).toEqual(["style[0]: takes layers or exceptLayers, not both"])
    // A fill under half opacity is a tint.
    expect(validateSpec({ version: 1, grain: 0, layers: [{ type: "fill", opacity: 0.2 }], style: [{ type: "invert", layers: ["fill"] }] }).errors).toEqual([
      "style[0].layers[0]: this scene's fill layers write no ID (a flat surface (under half opacity: a tint))",
    ])
  })
  it("turns a scope into a mask over IDs", () => {
    const sl = layers.map((l) => ({ type: l.type, solid: idKind(l) === "solid" }))
    const set = (m: number[] | null) => (m ? Array.from({ length: 256 }, (_, r) => r).filter((r) => inScope(m, r)) : null)
    expect(scopeMask({}, sl)).toBeNull()
    expect(set(scopeMask({ layers: ["ridges", 0] }, sl))).toEqual([1, 3, 5])
    expect(set(scopeMask({ layers: [3] }, sl))).toEqual([4])
    // The glow writes no ID: never in the mask.
    expect(set(scopeMask({ layers: [1] }, sl))).toEqual([])
    expect(set(scopeMask({ layers: "solid" }, sl))).toHaveLength(255)
    expect(set(scopeMask({ layers: "solid" }, sl))![0]).toBe(1)
    const except = set(scopeMask({ exceptLayers: ["ridges"] }, sl))!
    expect(except).toHaveLength(254)
    expect(except).toContain(0)
    expect(except).not.toContain(3)
    expect(except).not.toContain(5)
    // Every word is an unsigned 32-bit value.
    for (const w of scopeMask({ layers: "all" }, sl)!) expect(w).toBe(0xffffffff)
  })
  it("reads the G-buffer, masks the stage's blend, and costs one tap", () => {
    const s = valid({ version: 1, grain: 0, layers, style: [{ type: "tint" }, { type: "invert", layers: ["sun"] }] }).style!
    expect(chainReadsGbuffer(s)).toBe(true)
    const plan = planChain(s.map(planStage))
    expect(plan.gbuffer).toBe(true)
    const f = plan.passes[0]!.fragment
    expect(f).toContain("uniform highp sampler2D uG;")
    expect(f).toContain("uniform uint s1_scope[8];")
    expect(f).not.toContain("s0_scope")
    expect(f).toContain("s1_mix * sRegionW(p, s1_region) * sScopeW(ip, s1_scope)")
    expect(plan.passes[0]!.taps).toBe(1 + PASS_TAPS + 0 + 0 + 1)
    // A chain that reads no G-buffer compiles without it, as before.
    const plain = planChain([{ type: "invert", params: { amount: 1 } }])
    expect(plain.gbuffer).toBe(false)
    expect(plain.passes[0]!.fragment.startsWith(CHAIN_PRELUDE)).toBe(true)
    expect(plain.passes[0]!.fragment).not.toContain(GBUFFER_PRELUDE)
  })
  it("scopes a convolution stage's final blend only", () => {
    const s = valid({ version: 1, grain: 0, layers, style: [{ type: "boxblur", radius: 2, exceptLayers: [0] }] }).style!
    const plan = planChain(s.map(planStage))
    expect(plan.passes[0]!.fragment).not.toContain("uG")
    expect(plan.passes[1]!.fragment).toContain("sScopeW(ip, s0_scope)")
  })
  it("puts the mask in the job, and the runner plans the job as the validator planned the spec", () => {
    const spec = valid({ version: 1, grain: 0, layers, style: [{ type: "invert", layers: [2] }, { type: "tint" }] })
    const job = render(spec).style!
    expect(planJob(job, 1)).toEqual(planChain(spec.style!.map(planStage), 1))
    expect(planJob(job, 1).passes[0]!.fragment).toContain("sScopeW(ip, s0_scope)")
    expect(job.stages[0]!.scope).toEqual([1 << 3, 0, 0, 0, 0, 0, 0, 0])
    expect(job.stages[1]!.scope).toBeNull()
    expect(job.gbuffer!.ids.map((e) => e.r)).toEqual([1, 3, 4, 5])
  })
})

describe("cost", () => {
  it("prices a scene3d layer's ID draw as a GL bitmap plus its triangles built again, no shading, shadow or AO", () => {
    const room = { type: "scene3d", set: { desk: { w: 1.6, d: 0.7, y: 0.75 }, wall: { z: -0.45 }, window: { x: 0.1, y: 1.4, w: 1, h: 0.9 } }, nodes: [{ kind: "turntable", at: [0, 0, 0], yaw: -12 }], light: { bands: 4, ao: 0 } }
    const layers = [{ type: "sky" }, room]
    const plain = validateSpec({ version: 1, grain: 0, layers, style: [{ type: "invert" }] })
    const probe = validateSpec({ version: 1, grain: 0, layers, style: [{ type: "invert", layers: "solid" }] })
    const s3 = plain.spec!.layers[1]!
    const tris = sceneCounts(sceneModel(s3, 0)).tris
    expect(tris).toBeGreaterThan(1000)
    const extra = COST.gbuffer + COST.styleTap + rasterCost([plain.spec!.layers[0]!]) - COST.base + COST.gl + tris * COST.tri
    expect(probe.raster).toBeCloseTo(plain.raster + extra, 1)
    // Far below the color draw's own price (its shaded raster, shadow pass and AO bake).
    expect(COST.gl + tris * COST.tri).toBeLessThan(scene3dCost(s3))
  })
  it("prices the G-buffer as its fixed part plus the solid layers drawn again (no light, no mirror)", () => {
    const layers = [{ type: "sky" }, { type: "glow" }, { type: "sun", halo: 4 }, { type: "ridges", mist: 0.8 }, { type: "water", mirror: 1 }, { type: "texture" }]
    const plain = validateSpec({ version: 1, grain: 0, layers, style: [{ type: "invert" }] })
    const probe = validateSpec({ version: 1, grain: 0, layers, style: [{ type: "invert", layers: "solid" }] })
    const solid = idLayers(plain.spec!.layers, MAX_IDS)
    expect(solid.map((l) => l.type)).toEqual(["sky", "sun", "ridges", "water"])
    expect(solid[1]!.halo).toBe(0)
    expect(solid[2]!.mist).toBe(0)
    expect(solid[3]!.mirror).toBe(0)
    const extra = COST.gbuffer + COST.styleTap + rasterCost(solid) - COST.base
    expect(probe.raster).toBeCloseTo(plain.raster + extra, 1)
  })
})
