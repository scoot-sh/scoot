// The observatory building kind and star trails on `stars` (wallpaper
// places, item 6): geometry (arcs clipped to the band, the same sweep for
// every star), the byte-identical fallback at trails 0, the late params'
// hash rule, the validator's refusals, and the agent surface.
import { readFileSync } from "node:fs"
import { resolve } from "node:path"
import { beforeAll, describe, expect, it } from "vitest"
import { CATALOG, PRIMITIVE_BY_TYPE } from "../src/wallpaper/catalog"
import { derivePalette } from "../src/wallpaper/palette"
import { clipArc, MAX_SWEEP } from "../src/wallpaper/places/trails"
import { composition, defaultGeometry, renderSpec } from "../src/wallpaper/render"
import { describeCatalog, sceneJsonSchema, specHash, validateSpec, type SceneSpec } from "../src/wallpaper/spec"
import { rng } from "../src/wallpaper/svg"
// Loads vue before the agent bridge's test sets a bare `document` (as tests/agent.test.ts does).
import "../src/state"

const dark = derivePalette({ background: "#1c1b1a", foreground: "#ece8e1", accent: "#d97a54", polarity: "dark" })
const minimal = (layers: unknown[], extra: Record<string, unknown> = {}) => ({ version: 1, seed: 3, ...extra, layers })
const spec = (layers: unknown[], extra: Record<string, unknown> = {}): SceneSpec => {
  const v = validateSpec(minimal(layers, extra))
  expect(v.errors).toEqual([])
  return v.spec!
}
const svgOf = (s: SceneSpec, g = defaultGeometry()) => {
  const r = renderSpec(s, dark, g)
  expect(r.errors).toEqual([])
  return r.svg
}

/** Every arc in a rendered trails layer: start, end and radius, from its `M x y A r r 0 0 1 x y` subpaths. */
function arcsOf(svg: string): { x0: number; y0: number; x1: number; y1: number; r: number }[] {
  const out = []
  for (const d of svg.matchAll(/<path d="([^"]*)" fill="none" stroke="url\(#t\d+\)"/g))
    for (const m of d[1]!.matchAll(/M(-?[\d.]+) (-?[\d.]+)A(-?[\d.]+) (-?[\d.]+) 0 0 1 (-?[\d.]+) (-?[\d.]+)/g))
      out.push({ x0: +m[1]!, y0: +m[2]!, r: +m[3]!, x1: +m[5]!, y1: +m[6]! })
  return out
}

// afterglow and linen wear photos now; their old generated scenes stay as fixtures.
const SHIPPED = ["afterglow", "frostline", "graphite", "hearth", "linen", "matte-ink", "nocturne", "sumi"]
const FIXTURES = new Set(["afterglow", "linen"])
const readLook = (n: string) => JSON.parse(readFileSync(FIXTURES.has(n) ? resolve(__dirname, "fixtures/scenes", `${n}-generated.scene.json`) : resolve(__dirname, "../../looks", n, "wallpaper.scene.json"), "utf8")) as Record<string, unknown>

describe("clipArc", () => {
  it("keeps an arc wholly inside the band as one piece, and drops one wholly outside", () => {
    expect(clipArc(0, 100, 1, 1.5, -1000, 1000)).toEqual([[1, 1.5]])
    // The circle lies wholly above the band.
    expect(clipArc(0, 100, 1, 1.5, 200, 400)).toEqual([])
    // ...or wholly below it.
    expect(clipArc(500, 100, 1, 1.5, 0, 300)).toEqual([])
    expect(clipArc(0, 0, 1, 1.5, -10, 10)).toEqual([])
    expect(clipArc(0, 100, 1.5, 1, -1000, 1000)).toEqual([])
  })
  it("merges at the circle's top and bottom: a full band gives one piece through them", () => {
    expect(clipArc(0, 50, Math.PI / 2 - 0.2, Math.PI / 2 + 0.2, -100, 100)).toEqual([[Math.PI / 2 - 0.2, Math.PI / 2 + 0.2]])
    const [p] = clipArc(0, 50, -Math.PI / 2 - 0.2, -Math.PI / 2 + 0.2, -100, 100)
    expect(p![0]).toBeCloseTo(-Math.PI / 2 - 0.2, 12)
    expect(p![1]).toBeCloseTo(-Math.PI / 2 + 0.2, 12)
  })
  it("splits an arc that dips out of the band and back into two pieces", () => {
    // Bottom of a circle around (0, 0) r 100 (y = 100 at angle pi/2), band ending at y = 90.
    const pieces = clipArc(0, 100, Math.PI / 2 - 0.8, Math.PI / 2 + 0.8, -200, 90)
    expect(pieces).toHaveLength(2)
  })
  it("never keeps a point outside the band, never loses one inside it (random arcs)", () => {
    const r = rng(42)
    for (let n = 0; n < 2000; n++) {
      const cy = (r() - 0.5) * 2000
      const rad = 1 + r() * 3000
      const a = (r() * 2 - 1) * (Math.PI + MAX_SWEEP)
      const b = a + r() * MAX_SWEEP
      const lo = (r() - 0.5) * 1500
      const hi = lo + r() * 1200
      const pieces = clipArc(cy, rad, a, b, lo, hi)
      const inside = (t: number) => pieces.some(([s, e]) => t >= s - 1e-9 && t <= e + 1e-9)
      for (let k = 0; k <= 40; k++) {
        const t = a + ((b - a) * k) / 40
        const y = cy + rad * Math.sin(t)
        // Away from the band's edges (rounding), membership must agree.
        if (y > lo + 1e-6 && y < hi - 1e-6) expect(inside(t), `in ${n}`).toBe(true)
        if (y < lo - 1e-6 || y > hi + 1e-6) expect(inside(t), `out ${n}`).toBe(false)
      }
      for (const [s, e] of pieces) {
        expect(s).toBeGreaterThanOrEqual(a - 1e-12)
        expect(e).toBeLessThanOrEqual(b + 1e-12)
        expect(e).toBeGreaterThan(s)
      }
    }
  })
})

describe("star trails", () => {
  it("at 0 or absent, renders the stars byte for byte as before trails existed, whatever the pole", () => {
    const bare = svgOf(spec([{ type: "stars", count: 300 }]))
    expect(svgOf(spec([{ type: "stars", count: 300, trails: 0 }]))).toBe(bare)
    expect(svgOf(spec([{ type: "stars", count: 300, trails: 0, pole: [0.1, 0.9] }]))).toBe(bare)
    // The dots' markup: one circle per star, no trails gradient.
    expect(bare).toContain("<circle")
    expect(bare).not.toContain('stroke="url(#t')
  })
  it("keeps every shipped look's and library scene's render and hash when the late params are written at their defaults", () => {
    for (const n of SHIPPED) {
      const raw = readLook(n)
      const layers = (raw.layers as Record<string, unknown>[]).map((l) =>
        l.type === "stars" ? { ...l, trails: 0, pole: [{ at: "focus", d: 0 }, { at: "bar", d: 0.2 }], tints: ["star", "glow", "accent"] } : l.type === "building" && l.kind === "observatory" ? { ...l, slit: 0.7, slitColor: "ground", rim: "horizon" } : l,
      )
      const a = validateSpec(raw).spec!
      const b = validateSpec({ ...raw, layers }).spec!
      expect(specHash(b), n).toBe(specHash(a))
      expect(renderSpec(b, dark, defaultGeometry()).svg, n).toBe(renderSpec(a, dark, defaultGeometry()).svg)
    }
  })
  it("keeps origin/main's hashes for the shipped looks that have stars or a building", () => {
    // Recorded from origin/main (286701ec, canonical hashing since #1030) without
    // trails, pole, tints, slit, slitColor or rim. Nocturne's is its harbor
    // city's (the hash in looks/nocturne/wallpaper.bake.json), which replaced
    // the low-poly peaks after these were recorded.
    expect(specHash(readLook("frostline"))).toBe("e759e2f4")
    expect(specHash(readLook("hearth"))).toBe("cd92e50d")
    expect(specHash(readLook("nocturne"))).toBe("06f13945")
    expect(specHash(readLook("afterglow"))).toBe("d90de9b2")
  })
  it("changes the hash once a late param leaves its default", () => {
    const base = minimal([{ type: "stars" }])
    expect(specHash(minimal([{ type: "stars", trails: 0.4 }]))).not.toBe(specHash(base))
    expect(specHash(minimal([{ type: "stars", pole: [0.5, 0.1] }]))).not.toBe(specHash(base))
    expect(specHash(minimal([{ type: "building", kind: "observatory", slit: 0.2 }]))).not.toBe(specHash(minimal([{ type: "building", kind: "observatory" }])))
  })
  it("draws 600 trails as one path per tier and tint (faint, middle, each bright tint), and no dots", () => {
    const svg = svgOf(spec([{ type: "stars", count: 600, trails: 0.5 }]))
    const body = svg.slice(svg.indexOf("</defs>"))
    expect(body.match(/<path /g)).toHaveLength(2 + 3)
    expect(body).not.toContain("<circle")
    expect(arcsOf(svg).length).toBeGreaterThan(500)
    // One tint: four paths, and the bright one in it.
    const one = svgOf(spec([{ type: "stars", count: 600, trails: 0.5, tints: ["red"] }]))
    expect(one.slice(one.indexOf("</defs>")).match(/<path /g)).toHaveLength(3)
    expect(one).toContain(`stop-color="${dark.red}"`)
  })
  it("puts many trails in the faint tier, a few in the bright one, each wider than the last", () => {
    const svg = svgOf(spec([{ type: "stars", count: 600, trails: 0.3, tints: ["star"] }]))
    const paths = [...svg.slice(svg.indexOf("</defs>")).matchAll(/<path d="([^"]*)"[^>]*stroke-width="([\d.]+)" stroke-opacity="([\d.]+)"/g)]
    expect(paths).toHaveLength(3)
    const arcs = paths.map((p) => (p[1]!.match(/A/g) ?? []).length)
    expect(arcs[0]).toBeGreaterThan(arcs[1]!)
    expect(arcs[1]).toBeGreaterThan(arcs[2]!)
    expect(arcs[2]).toBeGreaterThan(0)
    const widths = paths.map((p) => +p[2]!)
    const opacities = paths.map((p) => +p[3]!)
    expect(widths[0]).toBeLessThan(widths[1]!)
    expect(widths[1]).toBeLessThan(widths[2]!)
    expect(opacities[0]).toBeLessThan(opacities[2]!)
    // Every width stays under a pixel at the reference (the hairline the cost model prices).
    for (const w of widths) expect(w).toBeLessThan(1)
  })
  it("defaults the pole onto the canvas, in the open third under the bar, so rings circle it", () => {
    for (const side of ["left", "center", "right"]) {
      const s = spec([{ type: "stars", count: 400, trails: 0.4 }], { composition: side })
      const r = renderSpec(s, dark, defaultGeometry())
      const [px, py] = [r.comp.focus.x, r.comp.barBottom + 0.2 * r.comp.H]
      expect(px).toBeGreaterThanOrEqual(r.comp.open.x0)
      expect(px).toBeLessThanOrEqual(r.comp.open.x1)
      // Arcs on every side of the pole: whole rings, not a fan.
      const sides = new Set(arcsOf(r.svg).map((a) => `${a.x0 >= px},${a.y0 >= py}`))
      expect(sides.size, side).toBe(4)
    }
  })
  it("sweeps every star through the same angle around the pole (unclipped arcs)", () => {
    const s = spec([{ type: "stars", count: 400, trails: 0.6, top: 0, bottom: 1, calm: false, pole: [0.5, 0.5] }])
    const r = renderSpec(s, dark, defaultGeometry())
    const [px, py] = [0.5 * 1920, 0.5 * r.comp.H]
    // Arcs the band cut end on its edge; the rest swept the whole angle.
    const H = r.comp.H
    const sweeps = arcsOf(r.svg)
      .filter((a) => a.r > 80 && Math.min(a.y0, a.y1) > 1 && Math.max(a.y0, a.y1) < H - 1)
      .map((a) => {
        let d = Math.atan2(a.y1 - py, a.x1 - px) - Math.atan2(a.y0 - py, a.x0 - px)
        if (d < 0) d += 2 * Math.PI
        // The pole is each arc's center: both ends at its radius.
        expect(Math.hypot(a.x0 - px, a.y0 - py)).toBeCloseTo(a.r, 0)
        expect(Math.hypot(a.x1 - px, a.y1 - py)).toBeCloseTo(a.r, 0)
        return d
      })
    expect(sweeps.length).toBeGreaterThan(150)
    // Rounding to 0.1 px moves an 80 px arc's angle by under 0.002 rad.
    for (const d of sweeps) expect(Math.abs(d - 0.6 * MAX_SWEEP)).toBeLessThan(0.003)
  })
  it("keeps every arc out of the bar band (calm) and inside the stars' band", () => {
    for (const g of [defaultGeometry(), defaultGeometry(1280, 800), { w: 3840, h: 2160, barBottom: 104 }])
      for (const pole of [
        [0.5, -0.5],
        [0.5, 0.2],
        ["focus", "bar"],
        [-0.5, 1.5],
        [{ at: "focus", d: -1 }, { at: "horizon", d: 1 }],
      ])
        for (const side of ["left", "center", "right"]) {
          const s = spec([{ type: "stars", count: 600, trails: 1, bottom: 0.6, pole }], { composition: side })
          const r = renderSpec(s, dark, g)
          expect(r.errors).toEqual([])
          const top = r.comp.barBottom + 6
          const bottom = 0.6 * r.comp.H
          for (const a of arcsOf(r.svg)) {
            // Ends are on the band (0.1 px rounding); the interior is the next test's.
            for (const y of [a.y0, a.y1]) {
              expect(y).toBeGreaterThanOrEqual(top - 0.11)
              expect(y).toBeLessThanOrEqual(bottom + 0.11)
            }
          }
        }
  })
  it("keeps the interior of every arc inside the band too (sampled along each arc)", () => {
    const s = spec([{ type: "stars", count: 600, trails: 1, bottom: 0.5, pole: [0.3, 0.15] }])
    const r = renderSpec(s, dark, defaultGeometry())
    const [px, py] = [0.3 * 1920, 0.15 * r.comp.H]
    const top = r.comp.barBottom + 6
    const bottom = 0.5 * r.comp.H
    for (const a of arcsOf(r.svg)) {
      const s0 = Math.atan2(a.y0 - py, a.x0 - px)
      let d = Math.atan2(a.y1 - py, a.x1 - px) - s0
      if (d < 0) d += 2 * Math.PI
      for (let k = 0; k <= 16; k++) {
        const y = py + a.r * Math.sin(s0 + (d * k) / 16)
        expect(y).toBeGreaterThanOrEqual(top - 0.3)
        expect(y).toBeLessThanOrEqual(bottom + 0.3)
      }
    }
  })
  it("draws nothing, without an error, for no stars, an empty band or a band wholly under the bar", () => {
    for (const l of [
      { type: "stars", count: 0, trails: 1 },
      { type: "stars", trails: 1, top: 0.4, bottom: 0.4 },
      { type: "stars", trails: 1, top: 0, bottom: 0.02 },
    ]) {
      const svg = svgOf(spec([l]))
      expect(svg.slice(svg.indexOf("</defs>")), JSON.stringify(l)).not.toContain("<path")
    }
  })
  it("draws the short arcs of trails 0.01 as round-capped marks", () => {
    const svg = svgOf(spec([{ type: "stars", count: 200, trails: 0.01 }]))
    expect(svg).toContain('stroke-linecap="round"')
    expect(arcsOf(svg).length).toBeGreaterThan(50)
  })
  it("fades at the top of the band, so the cut under the bar is soft", () => {
    const svg = svgOf(spec([{ type: "stars", trails: 0.5 }]))
    expect(svg).toMatch(/<linearGradient id="t\d+" gradientUnits="userSpaceOnUse"[^>]*><stop offset="0" stop-color="#[0-9a-f]{6}" stop-opacity="0"\/>/)
  })
  it("is the same markup every time for the same spec, and changes with the seed", () => {
    const l = [{ type: "stars", count: 500, trails: 0.4, pole: [0.8, -0.2] }]
    expect(svgOf(spec(l))).toBe(svgOf(spec(l)))
    expect(svgOf(spec(l, { seed: 4 }))).not.toBe(svgOf(spec(l)))
  })
  it("costs a long exposure more than dots, and stays cheap at its most", () => {
    const stars = PRIMITIVE_BY_TYPE.get("stars")!
    const dots = validateSpec(minimal([{ type: "stars", count: 600 }])).spec!.layers[0]!
    const most = validateSpec(minimal([{ type: "stars", count: 600, trails: 1, size: 4, top: 0, bottom: 1, calm: false }])).spec!.layers[0]!
    expect(stars.raster(most)).toBeGreaterThan(stars.raster(dots))
    // A short exposure in a short band costs less than a long one in the whole sky.
    const short = validateSpec(minimal([{ type: "stars", count: 600, trails: 0.01, size: 4, top: 0.1, bottom: 0.3 }])).spec!.layers[0]!
    expect(stars.raster(short)).toBeLessThan(stars.raster(most))
    // Its markup estimate stays one element per star (the trails' path data grows by star).
    expect(stars.elements(most)).toBe(stars.elements(dots))
  })
})

describe("the observatory", () => {
  const obs = (p: Record<string, unknown> = {}) => ({ type: "building", kind: "observatory", ...p })
  it("draws a dome, a slit with a light in it, a beam, a rim, a door, a lamp and its pool in at most the elements the building estimates for it", () => {
    for (const slit of [0, 0.01, 0.5, 1]) {
      const svg = svgOf(spec([obs({ slit, on: "y", y: 0.8, size: 2 })]))
      const body = svg.slice(svg.indexOf("</defs>"))
      const elements = body.match(/<(path|ellipse|circle|rect) /g)!.length
      expect(elements, `slit ${slit}`).toBeLessThanOrEqual(PRIMITIVE_BY_TYPE.get("building")!.elements({ kind: "observatory" }))
      // The other kinds keep their estimate.
      expect(PRIMITIVE_BY_TYPE.get("building")!.elements({ kind: "cabin" })).toBe(6)
      // Open: the slit's light is a gradient; closed: a seam stroke and no slit light.
      if (slit >= 0.1) expect(body, `slit ${slit}`).toMatch(/fill="url\(#o\d+\)"/g)
      else expect(body, `slit ${slit}`).toContain('stroke-opacity="0.5"')
    }
  })
  it("opens the slit wider with `slit`", () => {
    const width = (slit: number) => {
      const svg = svgOf(spec([obs({ slit, on: "y", y: 0.8, size: 4 })]))
      // The slit's light is the last gradient-filled path (the dome's shade is the first): its feet are its width at the base.
      const d = [...svg.matchAll(/<path d="([^"]*)" fill="url\(#o\d+\)"\/>/g)].pop()![1]!
      const m = d.match(/^M(-?[\d.]+) [\d.]+A.*A[\d.]+ [\d.]+ 0 0 1 (-?[\d.]+) [\d.]+Z$/)!
      return +m[2]! - +m[1]!
    }
    expect(width(1)).toBeGreaterThan(width(0.3))
  })
  it("stands on every ground option, in every composition, at 1280x800 and 1080p", () => {
    const ridges = { type: "ridges", count: 3, peakAt: "focus", peakHeight: 200 }
    for (const ground of [{ on: "y", y: 0.8 }, { on: "land", line: 0 }, { on: "land", line: -1 }, { on: "land", line: 7 }, { on: "land", line: -8 }])
      for (const side of ["left", "center", "right"])
        for (const g of [defaultGeometry(), defaultGeometry(1280, 800)]) {
          const s = spec([ridges, obs(ground)], { composition: side })
          const r = renderSpec(s, dark, g)
          expect(r.errors).toEqual([])
          const subject = r.subjects.find((x) => x.type === "building")!
          const comp = composition(g, s.horizon, side as "left")
          expect(subject.x).toBeCloseTo(comp.focus.x, 5)
          expect(subject.x).toBeGreaterThanOrEqual(comp.open.x0)
          expect(subject.x).toBeLessThanOrEqual(comp.open.x1)
        }
  })
  it("reports its subject point on the ridgeline it stands on (its line), not the nearest one", () => {
    const ridges = { type: "ridges", count: 4, peakAt: "focus", peakHeight: 200 }
    const at = (line: number) => renderSpec(spec([ridges, obs({ on: "land", line })]), dark, defaultGeometry()).subjects[0]!.y
    // The farthest ridge, raised at the focus, stands higher than the nearest.
    expect(at(0)).toBeLessThan(at(-1) - 50)
    expect(at(-1)).toBe(at(3))
  })
  it("with no land layer before it, falls back to the flat height", () => {
    expect(svgOf(spec([obs({ on: "land" })]))).toBe(svgOf(spec([obs({ on: "y" })])))
  })
  it("uses the body color for the dome when trim is none", () => {
    const svg = svgOf(spec([obs({ trim: "none", body: "red" })]))
    // The lit side is the body color itself.
    expect(svg).toMatch(new RegExp(`<linearGradient id="o\\d+" x1="0.1"[^>]*><stop offset="0" stop-color="${dark.red}"/>`))
  })
  it("leaves the cabin, house and pagoda as they were, without the slit params in their normalized spec", () => {
    for (const kind of ["cabin", "house", "pagoda"]) {
      const s = spec([{ type: "building", kind }])
      for (const k of ["slit", "slitColor", "rim"]) expect(s.layers[0], `${kind} ${k}`).not.toHaveProperty(k)
    }
  })
})

describe("the validator and the agent surface", () => {
  it("refuses slit, slitColor or rim on a building that is not an observatory, saying why, at their defaults too", () => {
    const r = validateSpec(minimal([{ type: "building", kind: "cabin", slit: 0.9, slitColor: "ink" }]))
    expect(r.spec).toBeNull()
    expect(r.errors).toEqual(['layers[0].slit: only for kind observatory (this layer\'s kind is "cabin")', 'layers[0].slitColor: only for kind observatory (this layer\'s kind is "cabin")'])
    expect(validateSpec(minimal([{ type: "building", kind: "house", rim: "horizon" }])).errors).toEqual(['layers[0].rim: only for kind observatory (this layer\'s kind is "house")'])
    // kind left out is its default, a cabin.
    expect(validateSpec(minimal([{ type: "building", slit: 0.7 }])).errors).toEqual(['layers[0].slit: only for kind observatory (this layer\'s kind is "cabin")'])
    // A normalized spec validates again, on every kind.
    for (const kind of ["house", "observatory"]) {
      const ok = validateSpec(minimal([{ type: "building", kind }]))
      expect(validateSpec(ok.spec).spec, kind).toEqual(ok.spec)
    }
  })
  it("refuses a malformed pole or trails with a path and a sentence", () => {
    const bad: [unknown, string][] = [
      [{ type: "stars", trails: 1.5 }, "layers[0].trails: must be 0 to 1"],
      [{ type: "stars", trails: "long" }, "layers[0].trails: must be a finite number"],
      [{ type: "stars", pole: 0.5 }, "layers[0].pole: must be [x, y], each a position"],
      [{ type: "stars", pole: [0.5] }, "layers[0].pole: must be [x, y], each a position"],
      [{ type: "stars", pole: [0.5, 0.1, 0] }, "layers[0].pole: must be [x, y], each a position"],
      [{ type: "stars", pole: [0.5, 3] }, "layers[0].pole: each of [x, y] must be -0.5 to 1.5"],
      [{ type: "stars", pole: ["moon", 0.1] }, "layers[0].pole: each of [x, y] must be a number, one of focus"],
      [{ type: "stars", pole: [{ at: "focus", d: 2 }, 0] }, "layers[0].pole: each of [x, y] must be a fraction"],
      [{ type: "building", kind: "observatory", slit: -0.1 }, "layers[0].slit: must be 0 to 1"],
      [{ type: "building", kind: "observatory", slitColor: "#000000" }, "layers[0].slitColor: must be a role"],
      [{ type: "building", kind: "dome" }, "layers[0].kind: must be one of pagoda, cabin, house, tower, observatory"],
    ]
    for (const [l, msg] of bad) {
      const r = validateSpec(minimal([l]))
      expect(r.spec, JSON.stringify(l)).toBeNull()
      expect(r.errors.join("\n"), JSON.stringify(l)).toContain(msg)
    }
  })
  it("takes a pole that mirrors the subject, and refuses one when the scene has no subject", () => {
    const pole = [{ mirror: "subject" }, { at: "bar", d: 0.2 }]
    expect(validateSpec(minimal([{ type: "stars", trails: 0.4, pole }, { type: "building", kind: "observatory" }])).errors).toEqual([])
    const r = validateSpec(minimal([{ type: "stars", trails: 0.4, pole }]))
    expect(r.spec).toBeNull()
    expect(r.errors.join()).toContain("layers[0].pole: mirrors the subject, but the scene has none")
  })
  it("describes the new params with ranges and help, and publishes them in the schema", () => {
    const c = describeCatalog()
    const stars = c.primitives.find((p) => p.type === "stars")!
    expect(stars.params.trails).toMatchObject({ kind: "number", min: 0, max: 1, default: 0 })
    expect(stars.params.pole).toMatchObject({ kind: "point" })
    // The hash rule's marker is not part of the agent surface.
    for (const p of c.primitives) for (const d of Object.values(p.params)) expect("late" in d, p.type).toBe(false)
    expect((stars.params.pole as { help: string }).help).toContain("ignored at 0")
    const building = c.primitives.find((p) => p.type === "building")!
    expect((building.params.kind as unknown as { options: string[] }).options).toContain("observatory")
    expect(building.params.slit).toMatchObject({ only: { param: "kind", is: ["observatory"] } })
    expect(c.positions).toContain("[x, y]")
    const schema = sceneJsonSchema() as { properties: { layers: { items: { oneOf: { properties: Record<string, Record<string, unknown>> }[] } } } }
    const branch = schema.properties.layers.items.oneOf.find((b) => (b.properties.type as { const: string }).const === "stars")!
    expect(branch.properties.pole).toMatchObject({ type: "array", minItems: 2, maxItems: 2, items: false })
    expect(branch.properties.trails).toMatchObject({ type: "number", minimum: 0, maximum: 1 })
  })
  it("accepts and renders an agent-composed observatory scene", () => {
    const agent = {
      version: 1,
      seed: 11,
      composition: "center",
      layers: [
        { type: "sky" },
        { type: "stars", count: 420, trails: 0.35, pole: [{ at: "focus", d: 0 }, -0.25] },
        { type: "ridges", count: 3, peakAt: "focus", peakHeight: 180 },
        { type: "building", kind: "observatory", x: "focus", on: "land", line: 0, size: 1.4, slit: 0.8, slitColor: "ink", detail: "sun" },
      ],
    }
    const v = validateSpec(agent)
    expect(v.errors).toEqual([])
    const r = renderSpec(v.spec!, dark, defaultGeometry())
    expect(r.errors).toEqual([])
    expect(r.subjects.map((s) => s.type)).toEqual(["building"])
  })
  it("ships a library scene with an observatory under star trails", () => {
    const raw = JSON.parse(readFileSync(resolve(__dirname, "../src/scenes/observatory.scene.json"), "utf8"))
    const v = validateSpec(raw)
    expect(v.errors).toEqual([])
    expect(v.spec!.layers.some((l) => l.type === "building" && l.kind === "observatory")).toBe(true)
    expect(v.spec!.layers.some((l) => l.type === "stars" && (l.trails as number) > 0)).toBe(true)
  })
  it("lists every catalog param kind the fuzzer and the schema know", () => {
    const kinds = new Set(CATALOG.flatMap((p) => Object.values(p.params).map((d) => d.kind)))
    expect(kinds.has("point")).toBe(true)
  })
})

describe("the agent bridge", () => {
  let lab: typeof import("../src/agent").lab
  beforeAll(async () => {
    const g = globalThis as unknown as { window?: unknown; document?: Record<string, unknown> }
    g.window ??= globalThis
    g.document ??= {}
    g.document.modelContext ??= { registerTool: async () => undefined }
    lab = (await import("../src/agent")).lab
  })
  it("validates and composes an observatory scene, and refuses a slit on a cabin with the reason", async () => {
    const good = { version: 1, layers: [{ type: "sky" }, { type: "stars", trails: 0.3 }, { type: "building", kind: "observatory", slit: 1 }] }
    expect(lab.validateWallpaper(good).ok).toBe(true)
    expect((await lab.composeWallpaper(good)).ok).toBe(true)
    const bad = lab.validateWallpaper({ version: 1, layers: [{ type: "building", kind: "cabin", slit: 1 }] }) as { ok: boolean; errors: string[] }
    expect(bad.ok).toBe(false)
    expect(bad.errors[0]).toContain("layers[0].slit: only for kind observatory")
    expect(lab.presetScene("observatory")).toMatchObject({ ok: true, origin: "library" })
  })
})
