// `skyline`: a seeded city across the lower part of the canvas, in 1 to 4
// depth bands, with lit windows (lights.ts) and one landmark tower at the
// focus. A focal subject.
//
// Its `archetype` (archetypes.ts) is one of five invented cities: harbor,
// rain, desert, riverside, alpine. It sets the params the layer leaves
// unset (bands, count, heights, light, mist, roofs), and decides what the
// city is built from: the height distribution, setbacks, roof shapes, the
// window grid and its own landmark recipe (landmark.ts). Explicit params win.
//
// Bands draw far to near. The farthest of 3 or more is a hazy silhouette with
// only a sprinkle of lights; nearer bands are darker, with larger windows,
// brighter light and rooftop shapes. Towers in a band never overlap (each
// fills a slot of a random partition of the width), so a tower's windows are
// never drawn over a neighbor's facade; depth comes from the bands. Massing
// is a stack of tiers, each narrower than the one below; every tower and roof
// shape of a band is one <path> (one color, nonzero). Every band reaches
// down to the city's base, so no sky shows between them.
//
// Geometry is in whole output px (lights.ts pixelScale/pixelGroup): crisp
// edges and windows at every bake size. Nothing reaches into the bar band.

import type { Env, ParamDef, Params, Primitive } from "../catalog.ts"
import { COST, box, clamp01 } from "../cost.ts"
import { linear, rng, type Ctx } from "../svg.ts"
import { mixOklab } from "../../tokens/color.ts"
import { hash4, litWindows, pixelGroup, pixelScale, type Facade } from "./lights.ts"
import { ARCHETYPE, ARCHETYPES, archetypeOf, withArchetype, type Archetype, type HeightModel, type RoofKind } from "./archetypes.ts"
import { buildLandmark, landmarkWidth, rect, tierPath } from "./landmark.ts"

const N = (v: unknown) => v as number
/** A param its archetype fills when the layer leaves it out; `d` is harbor's value, for the docs. */
const fromArchetype = <T extends ParamDef>(def: T): T => ({ ...def, absent: "left out: the archetype's value" })
const num = (min: number, max: number, d: number, help: string): ParamDef => ({ kind: "number", min, max, default: d, help })
const int = (min: number, max: number, d: number, help: string): ParamDef => ({ kind: "int", min, max, default: d, help })

/** Design px the city runs past each side of the canvas. */
const MARGIN = 40
/**
 * Kept clear under the bar band, as a share of the canvas height: the
 * validator's default keep-clear margin (keepclear.ts KEEP_CLEAR.margin;
 * a test keeps the two equal), so a skyline is never refused by default.
 */
export const BAR_CLEAR = 0.03
/** A beacon's halo radius, design px: tips that carry one stop this much under the ceiling. */
const HALO = 4
/** The y nothing in a skyline rises above, design px. */
export const skylineCeiling = (barBottom: number, H: number) => barBottom + Math.max(24, BAR_CLEAR * H)
/** The design-space width a skyline spans (the canvas plus its margins). */
const SPAN = 1920 + 2 * MARGIN
/** The downtown bell's width (its 1/e half-width) as a share of the canvas width. */
const DOWNTOWN = 0.18
/** A roof shape's height, at most this share of its band's tallest. */
const ROOF_CAP = 0.3

/** A band's depth: 0 the farthest .. 1 the nearest (one band is the nearest). */
export const bandDepth = (i: number, n: number) => (n <= 1 ? 1 : i / (n - 1))
/**
 * A band's tallest tower as a share of `height`: the band behind the nearest
 * is downtown (the tallest, the landmark's), the nearest is a lower
 * waterfront in front of it, and farther bands step down into the haze.
 */
export function bandScale(i: number, n: number): number {
  if (n <= 1) return 1
  if (i === n - 1) return 0.62
  return n === 2 ? 1 : 0.7 + (0.3 * i) / (n - 2)
}

/** A band's window grid in design px (at 1080p, output px), by depth and archetype. */
export function bandWindows(u: number, a: Archetype) {
  const h = (2.5 + 6 * u) * a.win.h
  return { h, pitch: (2.5 + 6 * u + 2.5 + 3.5 * u) * a.win.pitch, w: (2.5 + 3 * u) * a.win.w, gap: (2 + 2.5 * u) * a.win.gap }
}
/** A building's window width as a multiple of the band's (narrow punched windows to wide ribbons). */
const WIN_W = [0.8, 1.7] as const

interface Tier {
  x0: number
  x1: number
  top: number
}

export const SKYLINE_PARAMS: Record<string, ParamDef> = {
  archetype: {
    kind: "enum",
    options: ARCHETYPES,
    default: "harbor",
    help: `which invented city: ${ARCHETYPES.map((k) => `${k} (${ARCHETYPE[k].help})`).join("; ")}. It sets every param marked "left out: the archetype's value" that you leave out; a param you set wins`,
  },
  x: { kind: "pos", axis: "x", default: "focus", help: "the landmark, and the downtown the tall towers gather around" },
  base: { kind: "pos", axis: "y", default: "horizon", help: "the shore the city stands on: put water (y at the same height mirrors it) or ground below it in a later layer; a later layer can share this height" },
  bands: fromArchetype(int(1, 4, 3, "depth bands, far to near (3 or 4: the farthest is a hazy silhouette with a sprinkle of lights)")),
  count: fromArchetype(int(8, 120, 34, "towers per band")),
  height: fromArchetype(num(40, 900, 340, "tallest tower of the downtown band, px (the nearest is 0.62 of it, farther bands step down)")),
  landmark: { kind: "bool", default: true, help: "the archetype's own landmark tower at x: seeded tiers, crown, lantern, needle or pod, with a beacon on its tip and its windows lit in whole floors, a stronger run than its neighbors" },
  landmarkHeight: fromArchetype(num(40, 1000, 500, "the landmark to its tip, px")),
  windows: fromArchetype(num(0, 1, 0.5, "how many windows are lit, a share hashed per building (0.5: 10 to 50%; 1: double that; 0: none)")),
  clusters: fromArchetype(num(0, 1, 0.55, "0 lit windows scattered .. 1 whole floors lit together")),
  lights: fromArchetype({ kind: "colors", min: 1, max: 3, default: ["glow", "sun", "paper"], help: "window light colors; each building takes one (paper stays light under light looks, where star is ink)" }),
  far: { kind: "color", default: "far", help: "farthest band" },
  mid: { kind: "color", default: "mid", help: "middle bands" },
  near: { kind: "color", default: "near", help: "nearest band, a silhouette" },
  haze: { kind: "color", default: "haze", help: "the air the far bands fade into" },
  mist: fromArchetype(num(0, 1, 0.35, "far bands mixed toward haze, and mist at their feet")),
  rim: { kind: "color", default: "glow", optional: true, help: "rim of light on the landmark's side facing the focus (both sides when it stands at the focus), or none" },
  roof: fromArchetype(num(0, 1, 0.45, "share of towers with a roof shape: the archetype's water towers on stilts, antenna masts (with a beacons light), AC boxes, stepped crowns, domes, spires or gables")),
  beacons: { kind: "color", default: "red", optional: true, help: "beacon lights on masts and the landmark's tip, or none" },
}

// --- the height model, and the cost bounds built on it -------------------------

const heightsOf = (i: number, n: number, a: Archetype): HeightModel => (i === n - 1 && n > 1 ? a.front : a.back)

/**
 * A band's facade area bound, design px²: its towers partition the span and
 * each is at most min(1, floor + pull * bell + tall) of the band's tallest,
 * and the bell integrates to at most sqrt(pi) * DOWNTOWN * 1920 whatever x is.
 */
function bandArea(p: Params, a: Archetype, i: number, n: number): number {
  const m = heightsOf(i, n, a)
  const covered = Math.min(SPAN, (m.floor + m.tall) * SPAN + m.pull * Math.sqrt(Math.PI) * DOWNTOWN * 1920)
  return covered * N(p.height) * bandScale(i, n)
}

/** A band's smallest window cell at 1080p, px (the helper rounds and floors sizes the same way). */
function cellOf(u: number, a: Archetype): { w: number; h: number; winH: number; winWMax: number } {
  const g = bandWindows(u, a)
  const winH = Math.max(2, Math.round(g.h))
  return {
    w: Math.max(3, Math.max(2, Math.round(g.w * WIN_W[0])) + Math.max(1, Math.round(g.gap))),
    h: Math.max(3, winH + 1, Math.round(g.pitch)),
    winH,
    winWMax: Math.max(2, Math.round(g.w * WIN_W[1])),
  }
}

/** An upper bound on each band's windows at 1080p (the landmark's in its band). */
function bandWindowBounds(raw: Params): number[] {
  const p = withArchetype(raw)
  const a = archetypeOf(p)
  const n = N(p.bands)
  const out: number[] = []
  for (let i = 0; i < n; i++) {
    const cell = cellOf(bandDepth(i, n), a)
    let area = bandArea(p, a, i, n)
    if (p.landmark && i === Math.max(0, n - 2)) area += landmarkWidth(N(p.landmarkHeight), a.landmark) * N(p.landmarkHeight)
    out.push(Math.ceil(area / (cell.w * cell.h)))
  }
  return out
}

/** An upper bound on the windows a skyline draws, at 1080p. */
export function windowBound(p: Params): number {
  return bandWindowBounds(p).reduce((a, b) => a + b, 0)
}

/** Paths a skyline emits at most: per band its towers, unlit windows, up to 3 lit colors, beacon halos and cores, mist; the rim. */
const PATHS_PER_BAND = 8
/**
 * Markup units per estimated element (SKYLINE.chars is per element): a
 * window's subpath is one unit (at most 21 characters, 4K included), a
 * tower's outline and roof shape TOWER_UNITS, the landmark's parts 8.
 */
const UNITS_PER_ELEMENT = 12
const TOWER_UNITS = 10

export function skylineElements(raw: Params): number {
  const p = withArchetype(raw)
  const n = N(p.bands)
  const units = windowBound(p) + TOWER_UNITS * (n * N(p.count) + (p.landmark ? 8 : 0))
  return n * PATHS_PER_BAND + 1 + Math.ceil(units / UNITS_PER_ELEMENT)
}

/**
 * The raster bound: every band's silhouette as a fill over the full width
 * down from its tallest (roof shapes included), its windows as gradient
 * (lit) and fill (unlit) coverage, every window's and tower's edges by their
 * height, the mist gradients, the landmark and its rim.
 */
export function skylineRaster(raw: Params): number {
  const p = withArchetype(raw)
  const a = archetypeOf(p)
  const n = N(p.bands)
  const H = N(p.height)
  const wins = bandWindowBounds(p)
  let cost = 0
  for (let i = 0; i < n; i++) {
    const u = bandDepth(i, n)
    const hb = H * bandScale(i, n)
    const cell = cellOf(u, a)
    // Roof shapes rise up to ROOF_CAP or a mast above the tallest tower.
    const silhouette = box(SPAN, hb * 1.3 + 30)
    cost += COST.fill * silhouette
    // Windows cover at most a window's share of every cell of the band.
    const share = clamp01((cell.winWMax * cell.winH) / (cell.w * cell.h))
    cost += (COST.gradient + COST.fill) * silhouette * share
    // Every window crosses two edges per row of it; a tower's nested tiers
    // two per row up to its top (a stepped crown adds at most 12 px); its
    // roof shape at most a mast's two over its height or eight over 20 px (a
    // water tower's legs, tank and cap; AC boxes), or a dome, spire or
    // gable's two over ROOF_CAP of the band.
    cost += COST.edge * (wins[i]! * 2 * cell.winH + N(p.count) * (2 * (hb + 12) + Math.max(2 * (8 + 0.18 * hb), 2 * ROOF_CAP * hb, 8 * 20)))
    if (i < n - 1 && N(p.mist) > 0) cost += COST.gradient * box(SPAN, hb * 0.45)
  }
  if (p.landmark) {
    const lh = N(p.landmarkHeight)
    cost += COST.fill * box(landmarkWidth(lh, a.landmark), lh) * 2 + COST.edge * 24 * lh
  }
  return cost
}

// --- rendering -------------------------------------------------------------------

/**
 * Where a skyline lands, design px, for the keep-clear rules: the full width,
 * from its tallest possible point (roof shapes, the landmark), never above
 * the ceiling it clamps to, down to its shore.
 */
export function skylineBox(raw: Params, base: number, ceiling: number): { y0: number; y1: number } {
  const p = withArchetype(raw)
  const tallest = Math.max(N(p.height) * (1 + ROOF_CAP) + 30, p.landmark ? N(p.landmarkHeight) : 0)
  return { y0: Math.max(base - tallest, ceiling), y1: base }
}

/** Where the city's subject sits (render.ts): the landmark, or the downtown around x. */
export function skylineSubject(raw: Params, baseY: number): { y: number; half: number } {
  const p = withArchetype(raw)
  if (p.landmark) {
    const lh = N(p.landmarkHeight)
    return { y: baseY - lh / 2, half: landmarkWidth(lh, archetypeOf(p).landmark) / 2 }
  }
  return { y: baseY - N(p.height) / 2, half: 0.12 * 1920 }
}

/** A roof shape by the archetype's weights (the far band gets no props, only shapes). */
function roofKind(a: Archetype, roll: number, far: boolean): RoofKind | null {
  const kinds = (Object.entries(a.roofs) as [RoofKind, number][]).filter(([k]) => !far || k === "stepped" || k === "dome" || k === "spire" || k === "gable")
  const total = kinds.reduce((t, [, w]) => t + w, 0)
  let at = roll * total
  for (const [k, w] of kinds) if ((at -= w) < 0) return k
  return null
}

export function renderSkyline(raw: Params, e: Env): string {
  const p = withArchetype(raw)
  const a = archetypeOf(p)
  const c: Ctx = e.c
  const s = pixelScale(c, e.frame)
  const px = (v: number) => Math.round(v * s)
  const n = N(p.bands)
  const H = N(p.height)
  const cityBase = e.y(p.base)
  const ceiling = skylineCeiling(c.barBottom, c.H)
  const ceilingPx = px(ceiling)
  const lx = e.x(p.x)
  const lightColors = (p.lights as unknown[]).map(e.color)
  const far = e.color(p.far)
  const mid = e.color(p.mid)
  const near = e.color(p.near)
  const haze = e.color(p.haze)
  const mist = N(p.mist)
  const roof = N(p.roof)
  const beacon = p.beacons === "none" ? null : e.color(p.beacons)
  const rise = Math.max(4, H * 0.045)
  const floorPx = px(cityBase) + 2
  const landmarkBand = Math.max(0, n - 2)
  const lmW = landmarkWidth(N(p.landmarkHeight), a.landmark)
  const lm0 = lx - lmW / 2
  const lm1 = lx + lmW / 2
  // A beacon's halo radius, output px (HALO design px).
  const haloR = Math.max(2, px(HALO))
  // Thin marks: never under 1 output px.
  const thin = Math.max(1, Math.round(1.2 * s))
  let out = ""
  for (let i = 0; i < n; i++) {
    const u = bandDepth(i, n)
    const hb = H * bandScale(i, n)
    const capPx = px(hb * ROOF_CAP)
    const base = cityBase - (n - 1 - i) * rise
    const basePx = px(base)
    const g = bandWindows(u, a)
    const m = heightsOf(i, n, a)
    const sprinkle = n >= 3 && i === 0
    let color = u <= 0.5 ? mixOklab(far, mid, u * 2) : mixOklab(mid, near, (u - 0.5) * 2)
    if (mist > 0 && u < 1) color = mixOklab(color, haze, mist * (1 - u) * 0.5)
    const bandSeed = e.seed + 7 + i * 131
    const r = rng(bandSeed)
    let shapes = ""
    const facades: Facade[] = []
    const beacons: [number, number][] = []
    // A random partition of the span: one slot per tower.
    const weights = Array.from({ length: N(p.count) }, () => 0.55 + 0.9 * r())
    const total = weights.reduce((x, y) => x + y, 0)
    let cursor = -MARGIN
    for (let t = 0; t < weights.length; t++) {
      const slot = (weights[t]! / total) * SPAN
      const start = cursor
      cursor += slot
      // Each tower draws from its own stream, so leaving one out (the
      // landmark's footprint) never changes its neighbors.
      const tr = rng(Math.floor(hash4(bandSeed, t, 0, 0) * 4294967296))
      const tw = slot * (0.8 + 0.2 * tr())
      const x0 = start + (slot - tw) * tr()
      const x1 = x0 + tw
      const xc = (x0 + x1) / 2
      // Tall towers gather downtown, around x; the waterfront is lower and even.
      const dt = Math.exp(-(((xc - lx) / (DOWNTOWN * c.W)) ** 2))
      const hRaw = hb * Math.min(1, m.floor + m.pull * dt * (0.5 + 0.5 * tr()) + m.tall * tr() ** 2.5)
      const tierRoll = tr()
      const tierCount = hRaw > 0.3 * hb && tierRoll < a.setbacks ? 2 + Math.floor(tr() * a.maxTiers) : 1
      const propRoll = tr()
      const propKind = tr()
      const propAt = tr()
      // Keep the landmark's own footprint clear in its band.
      if (p.landmark && i === landmarkBand && x1 > lm0 - 6 && x0 < lm1 + 6) continue
      const top = Math.max(base - hRaw, ceiling)
      const x0p = px(x0)
      const x1p = px(x1)
      const topPx = px(top)
      if (x1p - x0p < 3 || basePx - topPx < 4) continue
      const tiers = massing(x0p, x1p, basePx, topPx, tierCount, tr)
      const id = i * 4096 + t
      const crown = tiers[tiers.length - 1]!
      const cw = crown.x1 - crown.x0
      const kind = cw >= 4 && propRoll < roof ? roofKind(a, propKind, u < 0.3) : null
      const room = crown.top - ceilingPx - 2
      if (kind === "water" && cw >= 8 && hRaw < 0.75 * hb) {
        // A water tower on stilts: legs, a tank, a conical cap.
        const tankW = Math.max(4, px(6 + 5 * u))
        const tankH = Math.max(3, px(6 + 4 * u))
        const legs = Math.max(2, px(4 + 3 * u))
        const cap = Math.max(2, px(2.5 + 2 * u))
        const tx = crown.x0 + 1 + Math.floor(propAt * Math.max(0, cw - tankW - 2))
        const ty = crown.top - legs - tankH
        if (legs + tankH + cap < room) {
          shapes += rect(tx, crown.top - legs, thin, legs) + rect(tx + tankW - thin, crown.top - legs, thin, legs)
          if (tankW >= 7) shapes += rect(tx + Math.floor(tankW / 2), crown.top - legs, thin, legs)
          shapes += rect(tx, ty, tankW, tankH) + `M${tx} ${ty}l${Math.floor(tankW / 2)} -${cap}L${tx + tankW} ${ty}z`
        }
      } else if (kind === "mast") {
        // An antenna mast, a beacon on its tip.
        // Its beacon's halo stays under the ceiling too.
        const mh = Math.min(px(8 + (0.06 + 0.12 * propAt) * hb), room - (beacon ? haloR : 0))
        if (mh >= 4) {
          const mx = crown.x0 + Math.floor(cw * (0.3 + 0.4 * propAt))
          shapes += rect(mx, crown.top - mh, thin, mh)
          beacons.push([mx + thin / 2, crown.top - mh])
        }
      } else if (kind === "ac") {
        // AC boxes along the roof.
        const k = 1 + Math.floor(propAt * 3)
        const bw = Math.max(2, px(3 + 2 * u))
        const bh = Math.max(2, px(2 + 1.5 * u))
        if (bh < room) for (let b = 0; b < k; b++) shapes += rect(crown.x0 + 1 + Math.floor(((b + 0.5) / k) * Math.max(0, cw - bw - 2)), crown.top - bh, bw, bh)
      } else if (kind === "stepped") {
        // A stepped crown: two small set-back tiers.
        let w = cw
        let x = crown.x0
        let y = crown.top
        for (let k = 0; k < 2; k++) {
          const nw = Math.floor(w * 0.6)
          const step = Math.max(2, px(3 + 3 * u))
          if (nw < 2 || y - step <= ceilingPx) break
          x += Math.floor((w - nw) / 2)
          w = nw
          y -= step
          tiers.push({ x0: x, x1: x + w, top: y })
        }
      } else if (kind === "gable") {
        // A pitched roof over the whole top.
        const h = Math.min(Math.round(cw * 0.5 * a.steep), capPx, room)
        if (h >= 2) shapes += `M${crown.x0} ${crown.top}L${Math.round((crown.x0 + crown.x1) / 2)} ${crown.top - h}L${crown.x1} ${crown.top}z`
      } else if (kind === "dome") {
        const dw = Math.max(4, Math.round(cw * (0.5 + 0.35 * propAt)))
        const dx = crown.x0 + Math.floor((cw - dw) / 2)
        const ry = Math.min(Math.round(dw * 0.48), capPx, room)
        if (ry >= 2) shapes += `M${dx} ${crown.top}A${dw / 2} ${ry} 0 0 1 ${dx + dw} ${crown.top}z`
      } else if (kind === "spire") {
        // A slender spire on a narrow top.
        const sw = Math.max(2, Math.round(Math.min(cw, px(18)) * 0.5))
        const h = Math.min(Math.round(sw * 2.4 * a.steep + px(6)), capPx, room)
        const sx = Math.round((crown.x0 + crown.x1) / 2)
        if (h >= 3) shapes += `M${sx - sw} ${crown.top}L${sx} ${crown.top - h}L${sx + sw} ${crown.top}z`
      }
      shapes += tierPath(tiers, floorPx)
      // Windows: every tier is a facade (a sliver fits none); one window width per building.
      const winW = g.w * s * (WIN_W[0] + (WIN_W[1] - WIN_W[0]) * hash4(e.seed, id, -4, -4))
      for (let k = 0; k < tiers.length; k++) {
        const tk = tiers[k]!
        facades.push({ id, x0: tk.x0, x1: tk.x1, top: tk.top, bottom: k === 0 ? basePx : tiers[k - 1]!.top, winW, gapX: g.gap * s })
      }
    }
    // The landmark, in its band.
    let rim = ""
    if (p.landmark && i === landmarkBand) {
      // With a beacon on its tip, the tip stops a halo radius under the ceiling.
      const lm = buildLandmark({ recipe: a.landmark, x: lx, base, height: N(p.landmarkHeight), ceiling: ceiling + (beacon ? HALO : 0), s, floorPx, seed: e.seed + 2003 })
      if (lm) {
        shapes += lm.shape
        for (const f of lm.facades) facades.push({ id: 1 << 20, ...f, winW: g.w * s, gapX: g.gap * s, density: Math.min(1, N(p.windows) * 1.1), clusters: Math.max(0.85, N(p.clusters)) })
        if (beacon) beacons.push(lm.tip)
        if (p.rim !== "none") rim = `<path d="${lm.rim(c.focus.x)}" fill="${e.color(p.rim)}" fill-opacity="0.7"/>`
      }
    }
    if (shapes) out += `<path d="${shapes}" fill="${color}"/>`
    out += rim
    out += litWindows(c, facades, {
      seed: e.seed + 1009,
      colors: lightColors,
      density: N(p.windows) * (sprinkle ? 0.3 : 1),
      clusters: N(p.clusters),
      opacity: sprinkle ? 0.75 : 0.6 + 0.4 * u,
      dim: sprinkle ? null : { color: lightColors[0]!, opacity: 0.05 + 0.06 * u },
      rows: { base: basePx, pitch: g.pitch * s, h: g.h * s },
    }).svg
    // The ID map draws no beacons (they are light), but keeps the room they take above the tips.
    if (beacon && beacons.length && !e.id) {
      const hr = haloR
      const core = Math.max(2, px(1.6))
      let halo = ""
      let dots = ""
      for (const [bx, tipY] of beacons) {
        // The tips already stop a halo radius under the ceiling; this holds it to the px.
        const by = Math.max(tipY, ceilingPx + hr)
        halo += `M${bx - hr} ${by}a${hr} ${hr} 0 1 0 ${2 * hr} 0a${hr} ${hr} 0 1 0 -${2 * hr} 0z`
        dots += rect(Math.round(bx - core / 2), Math.round(by - core / 2), core, core)
      }
      out += `<path d="${halo}" fill="${beacon}" fill-opacity="0.28"/><path d="${dots}" fill="${beacon}"/>`
    }
    // Mist at the foot of every band but the nearest.
    if (mist > 0 && i < n - 1) {
      // Never into the bar band: the mist starts at the ceiling at the highest.
      const top = Math.max(ceilingPx, px(base - hb * 0.45))
      if (floorPx > top) {
        const id = linear(c, [
          [0, haze, 0],
          [1, haze, Number((mist * 0.5).toFixed(3))],
        ])
        out += `<rect x="${px(-MARGIN)}" y="${top}" width="${px(SPAN)}" height="${floorPx - top}" fill="url(#${id})"/>`
      }
    }
  }
  return pixelGroup(s, out)
}

/**
 * A tower's tiers, bottom to top, in px: the first takes most of the height,
 * each next one narrower and set back from one side, the other or both.
 */
function massing(x0: number, x1: number, base: number, top: number, count: number, r: () => number): Tier[] {
  const tiers: Tier[] = []
  const h = base - top
  let a = x0
  let b = x1
  let y = count > 1 ? Math.round(base - h * (0.5 + 0.3 * r())) : top
  tiers.push({ x0: a, x1: b, top: y })
  for (let k = 1; k < count; k++) {
    const w = b - a
    const nw = Math.floor(w * (0.62 + 0.26 * r()))
    const mode = r()
    const ny = k === count - 1 ? top : Math.round(y - (y - top) * (0.4 + 0.3 * r()))
    if (nw < 3 || ny >= y) break
    const slack = w - nw
    const off = mode < 0.3 ? 0 : mode < 0.6 ? slack : Math.floor(slack / 2)
    a += off
    b = a + nw
    y = ny
    tiers.push({ x0: a, x1: b, top: y })
  }
  // A tier stack cut short still ends at the tower's height.
  tiers[tiers.length - 1]!.top = top
  return tiers
}

export const SKYLINE: Primitive = {
  type: "skyline",
  chars: 280,
  help: "A city of scoot's own in depth bands: lit windows in runs, roof shapes, and the archetype's landmark tower at x. A focal subject. `archetype` (harbor, rain, desert, riverside, alpine) fills every param you leave out; a param you set wins. Put a water layer after it at the same height for the reflection (the water's ripples break every lit window into streaks), or dunes for ground; the critique checks the landmark tower. The cities are invented: none is a real place, and none of their towers is modeled on a real building. The archetype sets the city's build (its height distribution, setbacks, roof shapes, window grid and landmark recipe); the landmark is built from generic parts (tiers, a crown, a lantern, a needle, a deck) and the seed picks among them, so each seed gives a different tower, and another seed another city. The validator leaves the archetype's params out of the normalized spec instead of filling a default. Bands are drawn far to near, colored from far through mid to near and mixed toward haze by mist, with a haze gradient at the foot of every band but the nearest; the band behind the nearest is downtown (the tallest towers, gathered around x), the nearest a lower waterfront. Towers never overlap within a band; each is a stack of set-back tiers drawn as one polygon. Unlit windows keep a trace of light, never pure black. Nothing reaches into the bar band: towers, roof shapes, the landmark, the beacons' halos and the mist stop 0.03 of the height under it (at least 24 px), the default keepClear margin, so a skyline is never refused by default; under a wider keepClear.margin a tall one is, with the reason. The keep-clear rules box it (the full width, from its tallest possible point to its shore) and warn when the one-window layout covers its landmark. Every window and tower edge is snapped to a whole output pixel, so thousands of 2 to 9 px windows stay crisp at 2560x1440 and 4K instead of shimmering into gray; so its markup depends on the output size, and the same spec renders the same bytes at a given size. Cheap: all the lit windows of one color are one path filled by one gradient, so a band is at most 8 elements however many windows it has; a harbor skyline at the archetype's values costs about 0.5 of the raster budget, the largest about 2.7.",
  cost: "cheap",
  subject: true,
  params: SKYLINE_PARAMS,
  elements: skylineElements,
  raster: skylineRaster,
  extent: (raw) => {
    const p = withArchetype(raw)
    return [SPAN, Math.max(N(p.height) * 1.3, p.landmark ? N(p.landmarkHeight) : 0) + 40]
  },
  example: { type: "skyline", archetype: "harbor", x: "focus", base: "horizon", rim: "glow", beacons: "red" },
  render: renderSkyline,
}
