// A skyline's landmark tower, built from generic parts by its archetype's
// recipe (archetypes.ts) and the seed: body tiers with setbacks, a crown
// (flat, stepped, a wedge, a dome on a drum, a pyramid), maybe a lantern
// with a small cap, maybe a needle, maybe a wide pod on a thin shaft. The
// seed picks the tier count, the setbacks' widths and side, the crown and
// the needle's length, so every city's tower is its own: none is modeled on
// a real building.
//
// Geometry is in whole output px, like the rest of the skyline. The tower is
// a list of polygon parts in stacking order (body, crown, deck, lantern,
// cap, needle), each seated on the surface of the parts below it across its
// whole width, so nothing floats over a slanted roof or a dome; the outline
// is those polygons as subpaths of the band's one silhouette path, all wound
// the same way (nonzero).

import { rng } from "../svg.ts"
import type { LandmarkRecipe } from "./archetypes.ts"

/** A body tier in px: its rect, from `bottom` up to `top`. */
export interface LandmarkTier {
  x0: number
  x1: number
  top: number
  bottom: number
}

/** A polygon in px, wound like every other subpath of the silhouette. */
export type Poly = [number, number][]

export interface Landmark {
  /** Subpaths of the outline: the parts' polygons. */
  shape: string
  /** The parts, bottom to top (tests check each rests on those below it). */
  parts: { name: "body" | "crown" | "deck" | "lantern" | "cap" | "needle"; poly: Poly }[]
  /** Rects that carry windows: the body tiers and the pod. */
  facades: LandmarkTier[]
  /** The highest point (a beacon goes there). */
  tip: [number, number]
  /** The rim of light: the body's edges and ledges on the side(s) facing `focusX` (design px), and the needle. */
  rim: (focusX: number) => string
}

/** The landmark's widest part, design px: its body, or its pod. */
export function landmarkWidth(h: number, r: LandmarkRecipe): number {
  const w = Math.min(220, Math.max(r.pod ? 8 : 16, h * r.width))
  return r.pod ? w * 3 : w
}

const lerp = (a: number, b: number, t: number) => a + (b - a) * t
/** A rect subpath in px (nothing when it is empty). */
export const rect = (x: number, y: number, w: number, h: number) => (w > 0 && h > 0 ? `M${x} ${y}h${w}v${h}h-${w}z` : "")

/** Outline of stacked tiers (each nested in the one below) from `floor` up, as one subpath. */
export function tierPath(tiers: readonly { x0: number; x1: number; top: number }[], floor: number): string {
  if (!tiers.length) return ""
  let d = `M${tiers[0]!.x0} ${floor}`
  for (let k = 0; k < tiers.length; k++) {
    d += `V${tiers[k]!.top}`
    if (k + 1 < tiers.length) d += `H${tiers[k + 1]!.x0}`
  }
  d += `H${tiers[tiers.length - 1]!.x1}`
  for (let k = tiers.length - 1; k > 0; k--) d += `V${tiers[k - 1]!.top}H${tiers[k - 1]!.x1}`
  return `${d}V${floor}z`
}

/** Signed area (screen coordinates); the silhouette's subpaths all wind positive. */
function area(p: Poly): number {
  let a = 0
  for (let i = 0; i < p.length; i++) {
    const [x0, y0] = p[i]!
    const [x1, y1] = p[(i + 1) % p.length]!
    a += x0 * y1 - x1 * y0
  }
  return a
}
const wound = (p: Poly): Poly => (area(p) < 0 ? [...p].reverse() : p)
const polyPath = (p: Poly) => `M${p.map(([x, y]) => `${x} ${y}`).join("L")}z`

/** The top of a polygon's boundary at x (its smallest y there), or Infinity where it does not reach. */
function topAt(p: Poly, x: number): number {
  let best = Infinity
  for (let i = 0; i < p.length; i++) {
    const [x0, y0] = p[i]!
    const [x1, y1] = p[(i + 1) % p.length]!
    if ((x < Math.min(x0, x1)) || (x > Math.max(x0, x1))) continue
    const y = x0 === x1 ? Math.min(y0, y1) : y0 + ((y1 - y0) * (x - x0)) / (x1 - x0)
    if (y < best) best = y
  }
  return best
}

/**
 * Where a part spanning [a, b] rests on `parts`: the lowest point of their
 * top surface under it (sampled at every px center), so the part reaches
 * down to touch it everywhere. Rounded down to a whole px.
 */
function seat(parts: readonly { poly: Poly }[], a: number, b: number): number {
  let low = -Infinity
  for (let x = a + 0.5; x < b; x += 1) {
    let top = Infinity
    for (const p of parts) top = Math.min(top, topAt(p.poly, x))
    if (top > low) low = top
  }
  return Number.isFinite(low) ? Math.ceil(low) : NaN
}

/** The tier outline (each tier nested in the one below) from `floor` up, as a polygon. */
function tierPoly(tiers: readonly { x0: number; x1: number; top: number }[], floor: number): Poly {
  const p: Poly = [[tiers[0]!.x0, floor]]
  for (let k = 0; k < tiers.length; k++) {
    p.push([tiers[k]!.x0, tiers[k]!.top])
    if (k + 1 < tiers.length) p.push([tiers[k + 1]!.x0, tiers[k]!.top])
  }
  p.push([tiers[tiers.length - 1]!.x1, tiers[tiers.length - 1]!.top])
  for (let k = tiers.length - 1; k > 0; k--) p.push([tiers[k]!.x1, tiers[k - 1]!.top], [tiers[k - 1]!.x1, tiers[k - 1]!.top])
  p.push([tiers[0]!.x1, floor])
  return p
}

/** A half-ellipse dome over [x0, x1] standing on y, in px. */
function domePoly(x0: number, x1: number, y: number, ry: number): Poly {
  const p: Poly = []
  const rx = (x1 - x0) / 2
  for (let k = 0; k <= 16; k++) {
    const t = Math.PI * (1 - k / 16)
    p.push([Math.round(x0 + rx + rx * Math.cos(t)), Math.round(y - ry * Math.sin(t))])
  }
  return p
}

/**
 * Build the landmark at `x` standing on `base` (design px), at most
 * `height` tall and never above `ceiling`. Null when there is no room.
 */
export function buildLandmark(o: { recipe: LandmarkRecipe; x: number; base: number; height: number; ceiling: number; s: number; floorPx: number; seed: number }): Landmark | null {
  const { recipe: rc, s } = o
  const px = (v: number) => Math.round(v * s)
  const total = Math.min(o.height, o.base - o.ceiling)
  if (total < 20) return null
  const r = rng(o.seed)
  // Widths first (the crown's height follows its width), bottom to top.
  const w0 = landmarkWidth(o.height, rc) / (rc.pod ? 3 : 1)
  const tiers = rc.tiers[0] + Math.floor(r() * (rc.tiers[1] - rc.tiers[0] + 1))
  const side = r() < 0.5 ? -1 : 1
  const widths: number[] = [w0]
  for (let k = 1; k < tiers; k++) widths.push(widths[k - 1]! * lerp(rc.shrink[0], rc.shrink[1], r()))
  const wt = widths[widths.length - 1]!
  const crown = rc.crowns[Math.floor(r() * rc.crowns.length)] ?? "flat"
  const crownH = crown === "dome" ? wt * 0.55 : crown === "pyramid" ? wt * rc.steep : crown === "wedge" ? wt * 0.5 : crown === "stepped" ? total * 0.05 : 0
  const lantern = r() < rc.lantern
  const lanternW = wt * 0.32
  const lanternH = lantern ? Math.max(6, lanternW * 1.1) + lanternW * 0.7 : 0
  let needle = total * lerp(rc.needle[0], rc.needle[1], r())
  needle = Math.max(0, Math.min(needle, total * 0.6 - crownH - lanternH))
  const body = total - needle - crownH - lanternH
  if (body < total * 0.3) return null
  // Body tiers: the first takes the most, each next less.
  const shares: number[] = []
  for (let k = 0; k < tiers; k++) shares.push(k === 0 ? 1.6 + r() * 0.6 : 1 - k * 0.12 + r() * 0.2)
  const sum = shares.reduce((a, b) => a + b, 0)
  const basePx = px(o.base)
  const ceilingPx = px(o.ceiling)
  const out: LandmarkTier[] = []
  let y = o.base
  let x0 = o.x - w0 / 2
  let prevW = w0
  for (let k = 0; k < tiers; k++) {
    const w = widths[k]!
    // A setback: toward `side` by `offset`, centered otherwise.
    x0 += (prevW - w) * (0.5 + side * rc.offset * 0.5)
    prevW = w
    y -= (body * shares[k]!) / sum
    const t = { x0: px(x0), x1: px(x0 + w), top: px(y), bottom: out.length ? out[out.length - 1]!.top : basePx }
    if (t.x1 - t.x0 < 2 || t.top >= t.bottom) break
    out.push(t)
  }
  if (!out.length) return null
  const top = out[out.length - 1]!
  const cx = Math.round((top.x0 + top.x1) / 2)
  const outlineTiers: { x0: number; x1: number; top: number }[] = out.map((t) => ({ x0: t.x0, x1: t.x1, top: t.top }))
  const parts: Landmark["parts"] = []
  let crownPoly: Poly | null = null
  // The crown: stepped and the dome's drum join the body's tiers; a wedge,
  // a pyramid and a dome are parts of their own on the top tier.
  if (crown === "stepped") {
    let a = top.x0
    let b = top.x1
    let yy = top.top
    for (const f of [0.7, 0.45]) {
      const nw = Math.max(2, Math.round((b - a) * f))
      a += Math.floor((b - a - nw) / 2)
      b = a + nw
      yy -= Math.max(2, px(total * 0.025))
      outlineTiers.push({ x0: a, x1: b, top: yy })
    }
  } else if (crown === "wedge") {
    const h = Math.max(2, px(crownH))
    crownPoly = side > 0 ? [[top.x0, top.top], [top.x1, top.top - h], [top.x1, top.top]] : [[top.x0, top.top], [top.x0, top.top - h], [top.x1, top.top]]
  } else if (crown === "dome") {
    const dw = Math.round((top.x1 - top.x0) * 0.8)
    const dx = top.x0 + Math.floor((top.x1 - top.x0 - dw) / 2)
    const drum = Math.max(2, px(wt * 0.15))
    outlineTiers.push({ x0: dx, x1: dx + dw, top: top.top - drum })
    crownPoly = domePoly(dx, dx + dw, top.top - drum, Math.max(2, px(crownH - wt * 0.15)))
  } else if (crown === "pyramid") {
    crownPoly = [[top.x0, top.top], [cx, top.top - Math.max(2, px(crownH))], [top.x1, top.top]]
  }
  parts.push({ name: "body", poly: wound(tierPoly(outlineTiers, o.floorPx)) })
  if (crownPoly) parts.push({ name: "crown", poly: wound(crownPoly) })
  // The deck: a wide band around the upper shaft, with a narrower underside.
  const facades: LandmarkTier[] = [...out]
  if (rc.pod) {
    const shaft = out[0]!
    const podW = px(w0 * 3)
    const podH = Math.max(4, px(w0 * 1.2))
    const podTop = Math.round(lerp(shaft.bottom, shaft.top, 0.78)) - podH
    const px0 = cx - Math.floor(podW / 2)
    const under = Math.round(podW * 0.62)
    const ux = cx - Math.floor(under / 2)
    const uh = Math.max(2, Math.round(podH * 0.35))
    parts.push({ name: "deck", poly: wound([[px0, podTop], [px0 + podW, podTop], [px0 + podW, podTop + podH], [ux + under, podTop + podH], [ux + under, podTop + podH + uh], [ux, podTop + podH + uh], [ux, podTop + podH], [px0, podTop + podH]]) })
    facades.push({ x0: px0, x1: px0 + podW, top: podTop, bottom: podTop + podH })
  }
  // Lantern and needle stand on the roof's high point: a wedge's high
  // corner (inset by their half width), the middle of any other crown.
  const lw = Math.max(2, px(lanternW))
  const sw = Math.max(2, px(2.2))
  const half = lantern ? Math.ceil(lw / 2) : sw
  const at = crown === "wedge" ? (side > 0 ? top.x1 - half - 1 : top.x0 + half + 1) : cx
  let apex = seat(parts, at - half, at + half)
  // Nothing under the spot (cannot happen: `at` is inside the top tier) means no lantern or needle.
  const room = Number.isFinite(apex)
  if (lantern && room) {
    const lh = Math.max(3, px(Math.max(6, lanternW * 1.1)))
    const l0 = at - Math.floor(lw / 2)
    const bottom = seat(parts, l0, l0 + lw) + 1
    parts.push({ name: "lantern", poly: wound([[l0, bottom - lh - 1], [l0 + lw, bottom - lh - 1], [l0 + lw, bottom], [l0, bottom]]) })
    const capH = Math.max(2, px(lanternW * 0.7))
    const capBase = bottom - lh
    parts.push({ name: "cap", poly: wound(crown === "dome" ? domePoly(l0, l0 + lw, capBase, capH) : [[l0, capBase], [at, capBase - capH], [l0 + lw, capBase]]) })
    apex = capBase - capH
  }
  // The needle from the apex.
  let tipY = room ? apex : top.top
  if (needle > 0 && room) {
    const base = seat(parts, at - sw, at + sw) + 1
    const tip = Math.max(ceilingPx, apex - px(needle))
    if (tip < base - 2) {
      parts.push({ name: "needle", poly: wound([[at - sw, base], [at, tip], [at + sw, base]]) })
      tipY = tip
    }
  }
  // A needle too short to rise above the rest (a wedge's high corner) is
  // dropped; the beacon goes on the highest point there is.
  const highest = (ps: readonly { poly: Poly }[]) => {
    let best: [number, number] = [cx, Infinity]
    for (const p of ps) for (const v of p.poly) if (v[1] < best[1]) best = v
    return best
  }
  const n = parts.findIndex((p) => p.name === "needle")
  if (n >= 0 && tipY >= highest(parts.filter((_, k) => k !== n))[1]) parts.splice(n, 1)
  const tip = highest(parts)
  tipY = tip[1]
  const shape = parts.map((p) => polyPath(p.poly)).join("")
  return {
    shape,
    parts,
    facades,
    tip: [tip[0], tipY],
    rim(focusX: number) {
      const rw = Math.max(2, Math.round(1.5 * s))
      const both = Math.abs(o.x - focusX) < 40
      const left = both || o.x > focusX
      const right = both || o.x < focusX
      let d = ""
      for (let k = 0; k < out.length; k++) {
        const t = out[k]!
        const next = out[k + 1]
        if (left) d += rect(t.x0, t.top, rw, t.bottom - t.top) + rect(t.x0, t.top, (next ? next.x0 : cx) - t.x0, rw)
        if (right) {
          const from = next ? next.x1 : cx
          d += rect(t.x1 - rw, t.top, rw, t.bottom - t.top) + rect(from, t.top, t.x1 - from, rw)
        }
      }
      // The needle catches the light along its middle: a thinner wedge.
      const needlePart = parts.find((p) => p.name === "needle")
      if (needlePart) {
        const rs = Math.max(1, Math.floor(sw / 2))
        const base = needlePart.poly.reduce((m, [, yy]) => Math.max(m, yy), -Infinity)
        d += `M${at - rs} ${base}L${at} ${tipY}L${at + rs} ${base}z`
      }
      return d
    },
  }
}
