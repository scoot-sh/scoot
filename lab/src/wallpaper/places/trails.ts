// Star trails: the `stars` field as a long exposure. Every star becomes an
// arc around one pole, all through the same angle (the same exposure time,
// which is what makes trails read as real: short near the pole, long far
// from it), stroked thin and drawn as one path per brightness bucket, so 600
// trails are a handful of elements: faint and middle tiers in the star
// color, the bright few tinted from palette roles. Arcs are clipped to the
// stars' band analytically (never inside the bar band when `calm`), and fade
// out toward the bar and toward the horizon through one gradient per color.

import { eachStar, type StarField } from "../prims.ts"
import { f, rng, type Ctx, type Pt } from "../svg.ts"

/** The angle a trail sweeps at `trails` = 1: six hours of the sky turning. */
export const MAX_SWEEP = Math.PI / 2

/** Design px over which trails rise from nothing under the band's top (at least 18% of the band). */
const TOP_FADE = 150

/**
 * The parts of the arc [a, b] (radians, b - a < pi) of the circle around
 * (cx, cy) with radius r that lie between heights lo and hi (lo <= hi), as
 * [start, end] angle pairs in increasing order. Angles follow the SVG frame
 * (y down): a point is (cx + r cos a, cy + r sin a).
 */
export function clipArc(cy: number, r: number, a: number, b: number, lo: number, hi: number): [number, number][] {
  const sl = (lo - cy) / r
  const sh = (hi - cy) / r
  if (!(r > 0) || sl > 1 || sh < -1 || b <= a) return []
  const ql = Math.asin(Math.max(-1, sl))
  const qh = Math.asin(Math.min(1, sh))
  // sin(angle) in [sl, sh]: the right half's [ql, qh] and the left half's mirror [pi - qh, pi - ql].
  const allowed: [number, number][] = [
    [ql, qh],
    [Math.PI - qh, Math.PI - ql],
  ]
  const pieces: [number, number][] = []
  for (let k = -1; k <= 1; k++)
    for (const [p, q] of allowed) {
      const s = Math.max(a, p + 2 * Math.PI * k)
      const e = Math.min(b, q + 2 * Math.PI * k)
      if (e > s) pieces.push([s, e])
    }
  pieces.sort((u, v) => u[0] - v[0])
  // The two halves touch at the circle's top and bottom: one arc, not two.
  const merged: [number, number][] = []
  for (const piece of pieces) {
    const last = merged[merged.length - 1]
    if (last && piece[0] - last[1] < 1e-9) last[1] = Math.max(last[1], piece[1])
    else merged.push(piece)
  }
  return merged
}

export interface TrailOpts extends StarField {
  /** The faint and middle tiers' color. */
  color: string
  /** The bright tier's colors: each bright trail takes one, seeded. */
  tints: readonly string[]
  /** The point the sky turns around, design px. */
  pole: Pt
  /** Arc length, 0..1 of MAX_SWEEP. */
  trails: number
}

/** The three brightness tiers, faint to bright: share of the stars (the big stars are always bright), opacity. */
export const TIERS = [
  { share: 0.7, opacity: 0.3 },
  { share: 0.22, opacity: 0.58 },
  { share: 0.08, opacity: 0.9 },
] as const

/**
 * Stroke widths (design px) of the faint, middle and bright tiers, from the
 * stars' largest radius. All under 1 px: trails are thin marks, and at the
 * 1080p reference a stroke up to a pixel wide is drawn as a hairline, which
 * costs about a third of a wider one (lab/scripts/raster-fuzz.cjs, trails
 * cases).
 */
export function trailWidths(maxR: number): [number, number, number] {
  const k = Math.min(1, Math.max(0.55, maxR / 1.6))
  return [0.5 * k, 0.72 * k, 0.95 * k]
}

/**
 * The star field as trails. The same stars as `stars` draws (same seed, same
 * band, same calm), so a scene keeps its sky when trails are turned on. Each
 * arc is centered on its star and sweeps `trails * MAX_SWEEP`; the parts
 * outside the band (above `calm` when set) are cut off exactly, not masked.
 * A second seeded stream (so the field itself is untouched) puts each star in
 * a tier and gives each bright one a tint: one path per tier and tint.
 */
export function starTrails(c: Ctx, o: TrailOpts): string {
  const lo = Math.max(Math.min(o.y0, o.y1), o.calm ?? -Infinity)
  const hi = Math.max(o.y0, o.y1)
  const sweep = o.trails * MAX_SWEEP
  const tints = o.tints.length ? o.tints : [o.color]
  if (!(hi - lo >= 1) || !(sweep > 0)) return ""
  const [px, py] = o.pole
  const pick = rng((o.seed ^ 0x5bd1e995) >>> 0)
  // faint, middle, then one per tint.
  const d: string[] = new Array(2 + tints.length).fill("")
  eachStar(c, o, (x, y, _t, big) => {
    const u = pick()
    const tint = Math.min(tints.length - 1, Math.floor(pick() * tints.length))
    const r = Math.hypot(x - px, y - py)
    // A star on the pole does not move.
    if (r < 0.5) return
    const bucket = big || u >= 1 - TIERS[2].share ? 2 + tint : u >= TIERS[0].share ? 1 : 0
    const at = Math.atan2(y - py, x - px)
    for (const [s, e] of clipArc(py, r, at - sweep / 2, at + sweep / 2, lo, hi)) {
      // Under half a px of arc draws nothing worth its markup.
      if (r * (e - s) < 0.5) continue
      d[bucket] += `M${f(px + r * Math.cos(s))} ${f(py + r * Math.sin(s))}A${f(r)} ${f(r)} 0 0 1 ${f(px + r * Math.cos(e))} ${f(py + r * Math.sin(e))}`
    }
  })
  // One gradient per color, in user space over the band: rising from nothing
  // under the bar (so the top of the screen stays calm and the cut is soft),
  // full through the middle, and gone again at the horizon.
  const top = f(Math.min(0.3, Math.max(0.18, TOP_FADE / (hi - lo))) * 100) / 100
  const ids = new Map<string, string>()
  const gradient = (color: string) => {
    let id = ids.get(color)
    if (!id) {
      id = c.uid("t")
      ids.set(color, id)
      c.defs.push(
        `<linearGradient id="${id}" gradientUnits="userSpaceOnUse" x1="0" y1="${f(lo)}" x2="0" y2="${f(hi)}"><stop offset="0" stop-color="${color}" stop-opacity="0"/><stop offset="${top}" stop-color="${color}" stop-opacity="0.8"/><stop offset="${f((top + 0.15) * 100) / 100}" stop-color="${color}"/><stop offset="0.7" stop-color="${color}"/><stop offset="0.9" stop-color="${color}" stop-opacity="0.3"/><stop offset="1" stop-color="${color}" stop-opacity="0"/></linearGradient>`,
      )
    }
    return id
  }
  const widths = trailWidths(o.maxR ?? 1.6)
  let svg = ""
  d.forEach((path, i) => {
    if (!path) return
    const tier = Math.min(i, 2)
    svg += `<path d="${path}" fill="none" stroke="url(#${gradient(i < 2 ? o.color : tints[i - 2]!)})" stroke-width="${f(widths[tier]!)}" stroke-opacity="${TIERS[tier]!.opacity}" stroke-linecap="round"/>`
  })
  return svg
}
