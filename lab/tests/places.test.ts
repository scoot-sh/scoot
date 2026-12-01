// The "places" wallpaper pieces: the shared lit-window helper (lights.ts) and
// the skyline primitive built on it. Determinism, the two-level draw, the
// one-path-per-color output, whole-pixel snapping, the bar band, every
// param's extremes, and an agent composing a skyline through the bridge.
import { beforeAll, describe, expect, it } from "vitest"
// Loads Vue before the agent block below gives the node environment a stub document.
import "../src/state"
import { derivePalette } from "../src/wallpaper/palette"
import { defaultGeometry, renderSpec } from "../src/wallpaper/render"
import { LIMITS, describeCatalog, validateSpec } from "../src/wallpaper/spec"
import { CATALOG } from "../src/wallpaper/catalog"
import { makeCtx, type Ctx } from "../src/wallpaper/svg"
import { buildingDensity, hash4, litWindows, pixelScale, type Facade, type LightOptions } from "../src/wallpaper/places/lights"
import { BAR_CLEAR, SKYLINE_PARAMS, skylineCeiling, windowBound } from "../src/wallpaper/places/skyline"
import { KEEP_CLEAR } from "../src/wallpaper/keepclear"
import { ARCHETYPE, ARCHETYPES, ARCHETYPE_KEYS, withArchetype } from "../src/wallpaper/places/archetypes"
import { buildLandmark } from "../src/wallpaper/places/landmark"
import { sceneByName } from "../src/wallpaper/library"
import { presetByName } from "../src/tokens/presets"

const dark = derivePalette({ background: "#1c1b1a", foreground: "#ece8e1", accent: "#d97a54", polarity: "dark" })
const light = derivePalette({ background: "#f7f2ea", foreground: "#1d2433", accent: "#2f5596", polarity: "light" })
const ctx = (): Ctx => makeCtx({ W: 1920, H: 1080, barBottom: 52, open: { x0: 1280, x1: 1920 }, focus: { x: 1600, y: 400 }, free: { x: 1600, y: 400 }, horizon: 760 }, 1)
const spec = (layer: Record<string, unknown>, extra: Record<string, unknown> = {}) => ({ version: 1, seed: 5, layers: [{ type: "sky" }, { type: "skyline", ...layer }], ...extra })
const render = (s: unknown, size?: { w: number; h: number }, palette = dark) => {
  const v = validateSpec(s)
  expect(v.errors).toEqual([])
  const geo = size ? { ...defaultGeometry(size.w, size.h) } : defaultGeometry()
  return renderSpec(v.spec!, palette, geo, size)
}
/** A grid of facades on one floor grid. */
const facades = (n: number, floors = 20): Facade[] => Array.from({ length: n }, (_, i) => ({ id: i, x0: i * 60, x1: i * 60 + 50, top: 1000 - floors * 12, bottom: 1000, winW: 5, gapX: 4 }))
const opts = (o: Partial<LightOptions> = {}): LightOptions => ({
  seed: 9,
  colors: ["#ffcc66", "#66ccff", "#ffffff"],
  density: 0.5,
  clusters: 0.5,
  opacity: 1,
  dim: { color: "#ffcc66", opacity: 0.1 },
  rows: { base: 1000, pitch: 12, h: 7 },
  ...o,
})
/** The lit windows of a helper result as a set of "x y" keys, per path. */
const litSet = (svg: string) => {
  const out = new Set<string>()
  for (const m of svg.matchAll(/<path d="([^"]*)" fill="url\(#[^)]+\)"\/>/g)) for (const r of m[1]!.matchAll(/M(-?\d+) (-?\d+)/g)) out.add(`${r[1]} ${r[2]}`)
  return out
}

describe("lights: the seeded window helper", () => {
  it("hashes integers to [0, 1), evenly, and the same every time", () => {
    let sum = 0
    let lo = 1
    let hi = 0
    for (let i = 0; i < 20000; i++) {
      const v = hash4(3, i, i >> 3, i & 7)
      expect(v).toBe(hash4(3, i, i >> 3, i & 7))
      sum += v
      lo = Math.min(lo, v)
      hi = Math.max(hi, v)
    }
    expect(lo).toBeGreaterThanOrEqual(0)
    expect(hi).toBeLessThan(1)
    expect(sum / 20000).toBeGreaterThan(0.48)
    expect(sum / 20000).toBeLessThan(0.52)
    expect(hash4(1, 2, 3, 4)).not.toBe(hash4(1, 2, 4, 3))
  })

  it("lights 10 to 50% of a building at density 0.5, none at 0, and doubles at 1", () => {
    for (let id = 0; id < 500; id++) {
      const d = buildingDensity(4, id, 0.5)
      expect(d).toBeGreaterThanOrEqual(0.1)
      expect(d).toBeLessThanOrEqual(0.5)
      expect(buildingDensity(4, id, 0)).toBe(0)
      expect(buildingDensity(4, id, 1)).toBeCloseTo(2 * d, 10)
    }
  })

  it("does not depend on the order buildings are visited in", () => {
    const fs = facades(30)
    const a = litWindows(ctx(), fs, opts())
    const b = litWindows(ctx(), [...fs].reverse(), opts())
    expect(litSet(b.svg)).toEqual(litSet(a.svg))
    expect(a.lit).toBe(b.lit)
    expect(a.unlit).toBe(b.unlit)
  })

  it("emits one path per light color with one gradient each, and one dim path", () => {
    for (const n of [1, 3]) {
      const c = ctx()
      const r = litWindows(c, facades(60), opts({ colors: ["#ffcc66", "#66ccff", "#ffffff"].slice(0, n) }))
      expect(r.svg.match(/fill="url\(#/g)).toHaveLength(n)
      expect(c.defs.filter((d) => d.startsWith("<linearGradient")).length).toBe(n)
      expect(c.defs.every((d) => d.includes('gradientUnits="userSpaceOnUse"') && d.includes('spreadMethod="repeat"'))).toBe(true)
      expect(r.svg.match(/fill-opacity="0.1"/g)).toHaveLength(1)
      expect(r.elements).toBe(n + 1)
    }
    // No dim windows asked for: no dim path; nothing lit: no lit paths or gradients.
    expect(litWindows(ctx(), facades(5), opts({ dim: null })).svg).not.toContain("fill-opacity")
    const c = ctx()
    const none = litWindows(c, facades(5), opts({ density: 0 }))
    expect(none.lit).toBe(0)
    expect(none.svg).not.toContain("url(#")
    expect(c.defs).toEqual([])
  })

  it("clusters 1 lights whole floors; clusters 0 scatters; the density holds either way", () => {
    const fs = facades(200, 30)
    const floors = (svg: string) => {
      // Lit windows per (building column range, floor y): whole floors are all or nothing.
      const rows = new Map<string, number>()
      for (const k of litSet(svg)) {
        const [x, y] = k.split(" ").map(Number)
        const key = `${Math.floor(x! / 60)} ${y}`
        rows.set(key, (rows.get(key) ?? 0) + 1)
      }
      return rows
    }
    const whole = litWindows(ctx(), fs, opts({ clusters: 1 }))
    // A 50 px facade fits 5 columns of 5 px windows with 4 px gaps.
    for (const n of floors(whole.svg).values()) expect(n).toBe(5)
    const scattered = litWindows(ctx(), fs, opts({ clusters: 0 }))
    const partial = [...floors(scattered.svg).values()].filter((n) => n < 5).length
    expect(partial).toBeGreaterThan(floors(scattered.svg).size / 2)
    const total = whole.lit + whole.unlit
    expect(scattered.lit + scattered.unlit).toBe(total)
    // Both near the mean building density (0.3 at density 0.5).
    for (const r of [whole, scattered]) {
      expect(r.lit / total).toBeGreaterThan(0.22)
      expect(r.lit / total).toBeLessThan(0.38)
    }
  })

  it("snaps every window to whole pixels, at least 2 px, inside its facade", () => {
    const fs: Facade[] = [{ id: 1, x0: 10.4, x1: 90.6, top: 700.2, bottom: 1000, winW: 0.7, gapX: 0.2 }]
    const r = litWindows(ctx(), fs, opts({ density: 1, rows: { base: 1000.4, pitch: 2.2, h: 0.5 } }))
    expect(r.lit + r.unlit).toBeGreaterThan(0)
    for (const m of r.svg.matchAll(/M(-?[\d.]+) (-?[\d.]+)h([\d.]+)v([\d.]+)/g)) {
      const [x, y, w, h] = [m[1], m[2], m[3], m[4]].map(Number)
      for (const v of [x, y, w, h]) expect(Number.isInteger(v)).toBe(true)
      expect(w).toBeGreaterThanOrEqual(2)
      expect(h).toBeGreaterThanOrEqual(2)
      expect(x!).toBeGreaterThanOrEqual(10)
      expect(x! + w!).toBeLessThanOrEqual(91)
      expect(y!).toBeGreaterThanOrEqual(700)
    }
    // A facade too narrow for one window, or too short for one floor, has none.
    expect(litWindows(ctx(), [{ id: 2, x0: 0, x1: 3, top: 0, bottom: 1000, winW: 2, gapX: 1 }], opts()).svg).toBe("")
    expect(litWindows(ctx(), [{ id: 3, x0: 0, x1: 300, top: 995, bottom: 1000, winW: 2, gapX: 1 }], opts()).svg).toBe("")
  })

  it("takes a facade's own density and clusters over the options'", () => {
    const fs = facades(1, 40).map((f) => ({ ...f, density: 1, clusters: 1 }))
    const r = litWindows(ctx(), fs, opts({ density: 0 }))
    expect(r.unlit).toBe(0)
    expect(r.lit).toBeGreaterThan(100)
  })

  it("maps design px to output px the way the document does", () => {
    expect(pixelScale(ctx(), { w: 2560, h: 1440 })).toBeCloseTo(4 / 3, 10)
    expect(pixelScale(ctx(), { w: 3840, h: 2160 })).toBe(2)
    expect(pixelScale(ctx(), { w: 0, h: 0 })).toBe(1)
  })
})

describe("skyline", () => {
  it("is in the catalog, the schema and describeCatalog with every param bounded", () => {
    const d = describeCatalog().primitives.find((p) => p.type === "skyline")!
    expect(d.subject).toBe(true)
    expect(Object.keys(d.params)).toEqual(Object.keys(SKYLINE_PARAMS))
    for (const [k, p] of Object.entries(d.params)) expect((p as { help: string }).help.length, k).toBeGreaterThan(5)
    expect(CATALOG.find((p) => p.type === "skyline")!.example.type).toBe("skyline")
  })

  it("renders the same bytes for the same spec, another city for another seed", () => {
    const a = render(spec({}))
    expect(render(spec({})).svg).toBe(a.svg)
    expect(render(spec({}, { seed: 6 })).svg).not.toBe(a.svg)
    expect(a.errors).toEqual([])
  })

  it("keeps every band, roof shape, the landmark and the mist out of the bar band, at every size", () => {
    // The highest y anything in the skyline's group reaches: path points
    // (M, L, V), rects (the mist) and beacon halos (review N4): none above
    // the skyline's ceiling, the validator's default margin under the bar.
    const topOf = (svg: string) => {
      const group = svg.slice(svg.indexOf('<g transform="scale('))
      let top = Infinity
      for (const m of group.matchAll(/([MLV])(-?\d+)(?: (-?\d+))?/g)) {
        const y = m[1] === "V" ? Number(m[2]) : Number(m[3])
        if (Number.isFinite(y)) top = Math.min(top, y)
      }
      for (const m of group.matchAll(/<rect [^>]*y="(-?[\d.]+)"/g)) top = Math.min(top, Number(m[1]))
      // A beacon halo is a circle drawn from its left point: its top is y - r.
      for (const m of group.matchAll(/M(-?[\d.]+) (-?[\d.]+)a([\d.]+) /g)) top = Math.min(top, Number(m[2]) - Number(m[3]))
      return top
    }
    const tall = { height: 900, landmarkHeight: 1000, roof: 1, bands: 4, count: 60, mist: 1 }
    for (const archetype of ARCHETYPES)
      for (const size of [undefined, { w: 1280, h: 800 }, { w: 2560, h: 1440 }, { w: 3840, h: 2160 }])
        for (const [layer, top] of [
          [tall, {}],
          // A low horizon or shore puts the far bands' mist near the bar (review B2).
          [{ ...tall, height: 300 }, { horizon: 0.3 }],
          [{ base: 0.2 }, {}],
          [{ base: 0.1, mist: 1 }, {}],
          [{ base: "bar", mist: 1 }, {}],
        ] as const) {
          const r = render(spec({ archetype, ...layer }, top), size)
          const s = (size?.w ?? 1920) / r.comp.W
          const label = `${archetype} ${JSON.stringify(layer)} ${JSON.stringify(top)} ${JSON.stringify(size)}`
          expect(topOf(r.svg), label).toBeGreaterThanOrEqual(Math.round(skylineCeiling(r.comp.barBottom, r.comp.H) * s))
          // The markup estimate holds at every output size (4K coordinates are longer).
          const v = validateSpec(spec({ archetype, ...layer }, top))
          expect(r.svg.length - 2000, label).toBeLessThanOrEqual(v.elements * CATALOG.find((p) => p.type === "skyline")!.chars!)
        }
  })

  it("renders every param at its extremes, both polarities, every composition", () => {
    const cases: Record<string, unknown>[] = [
      { bands: 1 },
      { bands: 4 },
      { count: 8 },
      { count: 120 },
      { windows: 0 },
      { windows: 1 },
      { clusters: 0 },
      { clusters: 1 },
      { lights: ["glow"] },
      { lights: ["glow", "sun", { mix: ["paper", "yellow"], t: 0.3 }] },
      { landmark: false },
      { landmarkHeight: 40 },
      { beacons: "none", rim: "none" },
      { height: 40, bands: 4, count: 120 },
      { height: 900, landmarkHeight: 1000 },
      { base: "bar" },
      { base: 0.2 },
      { x: 0 },
      { x: 1.5 },
      { roof: 0 },
      { roof: 1 },
      { mist: 0 },
      { mist: 1 },
    ]
    for (const c of cases)
      for (const composition of ["left", "center", "right"])
        for (const palette of [dark, light]) {
          const r = render(spec(c, { composition }), undefined, palette)
          expect(r.errors, JSON.stringify(c)).toEqual([])
          expect(r.svg, JSON.stringify(c)).not.toMatch(/NaN|Infinity|undefined|h--|v--/)
        }
  })

  it("draws no lit windows at windows 0, and the landmark only when asked", () => {
    expect(render(spec({ windows: 0 })).svg).not.toContain('fill="url(#win')
    const on = render(spec({ beacons: "none", rim: "none", landmark: true }))
    const off = render(spec({ beacons: "none", rim: "none", landmark: false }))
    expect(on.svg).not.toBe(off.svg)
    // The rim draws in its own color only with a landmark.
    expect(render(spec({ landmark: false, rim: "glow", beacons: "none" })).svg).not.toContain('fill-opacity="0.7"')
    expect(render(spec({ landmark: true, rim: "glow" })).svg).toContain('fill-opacity="0.7"')
  })

  it("leaves the towers around the landmark's footprint alone when it is turned off", () => {
    // Each tower draws from its own stream: the landmark only removes towers.
    const tower = /<path d="(M[^"]*)" fill="#[0-9a-f]{6}"\/>/g
    const bands = (svg: string) => [...svg.matchAll(tower)].map((m) => m[1]!.split("z").filter(Boolean))
    const on = bands(render(spec({ bands: 1, landmark: true, roof: 0 })).svg)[0]!
    const off = bands(render(spec({ bands: 1, landmark: false, roof: 0 })).svg)[0]!
    const extra = on.filter((t) => !off.includes(t))
    // The landmark's parts (outline, crown, lantern and cap, needle, pod) are the only new shapes.
    expect(extra.length).toBeLessThanOrEqual(6)
    expect(off.length).toBeGreaterThan(on.length - extra.length)
  })

  it("is a subject at the landmark, and a water layer mirrors it", () => {
    const r = render(spec({}, { layers: [{ type: "sky" }, { type: "skyline", x: 0.25 }, { type: "water", y: "horizon", mirror: 0.5 }] }))
    const sub = r.subjects.find((s) => s.type === "skyline")!
    expect(sub.x).toBeCloseTo(0.25 * 1920, 5)
    expect(sub.y).toBeLessThan(r.comp.horizon)
    expect(sub.half).toBeGreaterThan(10)
    // The mirror holds a second copy of the city, flipped about the waterline.
    const city = r.svg.indexOf('<g transform="scale(')
    expect(r.svg.indexOf('<g transform="scale(', city + 1)).toBeGreaterThan(city)
    expect(r.svg).toContain("scale(1 -1)")
  })

  it("estimates more windows than it draws, so the budget is an upper bound", () => {
    for (const c of [{}, { bands: 4, count: 120, height: 900, windows: 1 }, { bands: 1, count: 8, height: 40 }, { bands: 4, count: 8, height: 900, landmarkHeight: 1000 }]) {
      const v = validateSpec(spec(c))
      const r = renderSpec(v.spec!, dark, defaultGeometry())
      const drawn = (r.svg.match(/h-\d+z/g) ?? []).length
      const layer = withArchetype(v.spec!.layers[1]!)
      expect(drawn, JSON.stringify(c)).toBeLessThanOrEqual(windowBound(layer) + 12 * (layer.count as number) * (layer.bands as number) + 40)
    }
  })

  it("refuses a bad skyline with a sentence that says what to change", () => {
    const bad: [Record<string, unknown>, string][] = [
      [{ bands: 5 }, "layers[1].bands: must be 1 to 4"],
      [{ count: 4 }, "layers[1].count: must be 8 to 120"],
      [{ lights: [] }, "layers[1].lights: must be 1 to 3 colors"],
      [{ lights: ["glow", "sun", "star", "paper"] }, "layers[1].lights: must be 1 to 3 colors"],
      [{ lights: ["#ffcc00"] }, "layers[1].lights: must be a role"],
      [{ beacons: "blinking" }, "layers[1].beacons: must be a role"],
      [{ landmark: "yes" }, "layers[1].landmark: must be true or false"],
      [{ windows: 2 }, "layers[1].windows: must be 0 to 1"],
      [{ floors: 3 }, "layers[1].floors: unknown param for skyline (allowed: archetype, x, base, bands"],
    ]
    for (const [l, msg] of bad) {
      const v = validateSpec(spec(l))
      expect(v.spec, msg).toBeNull()
      expect(v.errors.join("\n")).toContain(msg)
    }
  })

  it("fits the budgets at its most expensive, and many of them are refused, not rendered", () => {
    const max = { bands: 4, count: 120, height: 900, landmarkHeight: 1000, windows: 1, roof: 1, mist: 1 }
    const one = validateSpec(spec(max))
    expect(one.errors).toEqual([])
    expect(one.raster).toBeLessThanOrEqual(LIMITS.raster)
    const many = validateSpec({ version: 1, layers: Array.from({ length: 24 }, () => ({ type: "skyline", ...max })) })
    expect(many.spec).toBeNull()
    expect(many.errors.join()).toMatch(/too (heavy|slow)/)
  })

  it("the city library scenes and Nocturne's wallpaper validate and render a skyline", () => {
    const nocturne = presetByName("nocturne")!.look.lab!["wallpaper-scene"]
    for (const scene of [...["harbor", "city-rain", "city-desert", "city-riverside", "city-alpine"].map((n) => sceneByName(n)?.scene), validateSpec(nocturne).spec]) {
      expect(scene).toBeTruthy()
      const r = renderSpec(scene!, dark, defaultGeometry())
      expect(r.errors).toEqual([])
      expect(r.subjects.map((x) => x.type)).toContain("skyline")
    }
  })
})

describe("skyline landmarks", () => {
  // Crossing-number point-in-polygon.
  const inside = (poly: [number, number][], x: number, y: number) => {
    let c = false
    for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
      const [xi, yi] = poly[i]!
      const [xj, yj] = poly[j]!
      if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) c = !c
    }
    return c
  }
  it("rest every part on the parts below it: nothing floats over a slanted roof or a dome (review B1)", () => {
    let seated = 0
    for (const name of ARCHETYPES)
      for (let seed = 0; seed < 60; seed++)
        for (const s of [2 / 3, 1, 4 / 3, 2])
          for (const height of [ARCHETYPE[name].landmarkHeight, 1000, 80]) {
            const lm = buildLandmark({ recipe: ARCHETYPE[name].landmark, x: 1600, base: 760, height, ceiling: 76, s, floorPx: Math.round(762 * s), seed })
            if (!lm) continue
            const label = `${name} seed ${seed} scale ${s} height ${height}`
            expect(lm.parts[0]!.name, label).toBe("body")
            for (let k = 1; k < lm.parts.length; k++) {
              const part = lm.parts[k]!
              const below = lm.parts.slice(0, k)
              const bottom = Math.max(...part.poly.map(([, y]) => y))
              const xs = part.poly.filter(([, y]) => y === bottom).map(([x]) => x)
              // Just under the part's bottom edge: its two ends (the deck,
              // a cantilever, only its middle) must be inside a part below.
              const probes = part.name === "deck" ? [(Math.min(...xs) + Math.max(...xs)) / 2] : [Math.min(...xs) + 0.5, Math.max(...xs) - 0.5]
              for (const x of probes) expect(below.some((b) => inside(b.poly, x, bottom + 0.5)), `${label}: ${part.name} at x ${x}`).toBe(true)
              if (part.name === "lantern" || part.name === "needle") seated++
            }
            // The beacon sits on the highest point.
            expect(lm.tip[1], label).toBe(Math.min(...lm.parts.flatMap((p) => p.poly.map(([, y]) => y))))
          }
    expect(seated).toBeGreaterThan(100)
  })
  it("seats the harbor tower's lantern or needle on the high corner of a slanted roof", () => {
    let wedges = 0
    for (let seed = 0; seed < 200; seed++) {
      const lm = buildLandmark({ recipe: ARCHETYPE.harbor.landmark, x: 1600, base: 760, height: 500, ceiling: 76, s: 4 / 3, floorPx: 1016, seed })
      const crown = lm?.parts.find((p) => p.name === "crown")
      const top = lm?.parts.find((p) => p.name === "lantern" || p.name === "needle")
      if (!crown || !top || crown.poly.length !== 3) continue
      wedges++
      // Its base is no higher than the roof's high corner, and no more than a px above the slope under it.
      const high = Math.min(...crown.poly.map(([, y]) => y))
      const base = Math.max(...top.poly.map(([, y]) => y))
      expect(base, `seed ${seed}`).toBeGreaterThanOrEqual(high)
    }
    expect(wedges).toBeGreaterThan(5)
  })
})

describe("skyline archetypes", () => {
  it("fill the params a layer leaves out, and an explicit param wins", () => {
    for (const name of ARCHETYPES) {
      const v = validateSpec(spec({ archetype: name }))
      const layer = v.spec!.layers[1]!
      // The validator leaves archetype params unset, so the archetype fills them.
      for (const k of ARCHETYPE_KEYS) expect(layer[k], `${name}.${k}`).toBeUndefined()
      const full = withArchetype(layer)
      for (const k of ARCHETYPE_KEYS) expect(full[k], `${name}.${k}`).toEqual(ARCHETYPE[name][k])
      expect(withArchetype({ ...layer, bands: 1, windows: 0 })).toMatchObject({ bands: 1, windows: 0 })
      const r = render(spec({ archetype: name }))
      expect(r.errors, name).toEqual([])
      expect(render(spec({ archetype: name, bands: 1 })).svg).not.toBe(r.svg)
    }
  })
  it("build five different cities from one seed, each with its own landmark", () => {
    const svgs = ARCHETYPES.map((a) => render(spec({ archetype: a })).svg)
    expect(new Set(svgs).size).toBe(ARCHETYPES.length)
    for (const a of ARCHETYPES)
      for (const landmark of [true, false]) {
        const r = render(spec({ archetype: a, landmark }))
        expect(r.errors).toEqual([])
        expect(r.subjects.find((x) => x.type === "skyline")!.half).toBeGreaterThan(5)
      }
  })
  it("documents the precedence in the schema and the catalog", () => {
    const d = describeCatalog().primitives.find((p) => p.type === "skyline")!
    for (const k of ARCHETYPE_KEYS) expect((d.params[k] as { absent?: string }).absent, k).toBe("left out: the archetype's value")
    expect(d.help).toContain("a param you set wins")
    expect(validateSpec(spec({ archetype: "atlantis" })).errors.join()).toContain("layers[1].archetype: must be one of harbor, rain, desert, riverside, alpine")
  })
  it("every archetype at its most expensive stays within the budgets", () => {
    for (const a of ARCHETYPES) {
      const v = validateSpec(spec({ archetype: a, bands: 4, count: 120, height: 900, landmarkHeight: 1000, windows: 1, roof: 1, mist: 1 }))
      expect(v.errors, a).toEqual([])
      const r = renderSpec(v.spec!, dark, defaultGeometry(), { w: 3840, h: 2160 })
      expect(r.errors, a).toEqual([])
      expect(r.svg.length - 2000, a).toBeLessThanOrEqual(v.elements * CATALOG.find((p) => p.type === "skyline")!.chars!)
    }
  })
})

describe("skyline and the keep-clear rules", () => {
  it("clears the bar by the validator's default margin, so a default skyline is never refused", () => {
    expect(BAR_CLEAR).toBe(KEEP_CLEAR.margin.default)
    for (const archetype of ARCHETYPES) {
      const v = validateSpec(spec({ archetype, height: 900, landmarkHeight: 1000, roof: 1 }))
      expect(v.errors, archetype).toEqual([])
    }
  })
  it("is refused under a wider margin when it is tall, and warned about where the window covers its landmark", () => {
    const tall = validateSpec(spec({ height: 900, landmarkHeight: 1000 }, { keepClear: { bar: true, margin: 0.1 } }))
    expect(tall.spec).toBeNull()
    expect(tall.errors.join()).toContain("the skyline layer reaches up to y")
    expect(validateSpec(spec({ height: 120, landmarkHeight: 200 }, { keepClear: { bar: true, margin: 0.1 } })).errors).toEqual([])
    const left = validateSpec(spec({ x: 0.15 }))
    expect(left.errors).toEqual([])
    expect(JSON.stringify(left)).toContain("the skyline layer at x 288")
    // At the focus (the right third), the one-window layout leaves it showing.
    expect(JSON.stringify(validateSpec(spec({})))).not.toContain("the skyline layer at x")
  })
})

describe("an agent composing a skyline", () => {
  let lab: typeof import("../src/agent").lab
  beforeAll(async () => {
    const g = globalThis as unknown as { window?: unknown; document?: Record<string, unknown> }
    g.window ??= globalThis
    g.document ??= {}
    g.document.modelContext = { registerTool: async () => undefined }
    lab = (await import("../src/agent")).lab
  })
  it("validates and composes one, and is told what is wrong with a bad one", async () => {
    const good = { version: 1, seed: 3, layers: [{ type: "sky" }, { type: "skyline", bands: 2, lights: ["glow", "sun"] }, { type: "water", y: "horizon" }] }
    expect(lab.validateWallpaper(good).ok).toBe(true)
    const r = await lab.composeWallpaper(good)
    expect(r.ok).toBe(true)
    const bad = lab.validateWallpaper({ version: 1, layers: [{ type: "skyline", lights: ["#ffffff"] }] })
    expect(bad.ok).toBe(false)
    expect(JSON.stringify(bad)).toContain("lights")
  })
})
