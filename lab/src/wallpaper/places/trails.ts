// Star trails: the `stars` field as a long exposure. Every star becomes an
// arc around one pole, all through the same angle (the same exposure time,
// which is what makes trails read as real: short near the pole, long far
// from it), stroked thin and drawn as one path per brightness bucket, so 600
// trails are two elements. Arcs are clipped to the stars' band analytically
// (never inside the bar band when `calm`), and fade toward the band's bottom
// (the horizon) through one shared gradient.

import { eachStar, type StarField } from "../prims.ts"
import { f, type Ctx, type Pt } from "../svg.ts"

/** The angle a trail sweeps at `trails` = 1: six hours of the sky turning. */
export const MAX_SWEEP = Math.PI / 2

/** Design px over which trails rise from nothing at the band's top. */
const TOP_FADE = 70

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
  color: string
  /** The point the sky turns around, design px. */
  pole: Pt
  /** Arc length, 0..1 of MAX_SWEEP. */
  trails: number
}

/**
 * Stroke widths (design px) of the bright and faint trails, from the stars'
 * largest radius. Under 1 px: trails are thin marks, and at the 1080p
 * reference a stroke up to a pixel wide is drawn as a hairline, which costs
 * about a third of a wider one (lab/scripts/raster-fuzz.cjs, trails cases).
 */
export const trailWidths = (maxR: number): [number, number] => [Math.min(0.95, Math.max(0.5, maxR * 0.62)), Math.min(0.8, Math.max(0.4, maxR * 0.4))]

/**
 * The star field as trails. The same stars as `stars` draws (same seed, same
 * band, same calm), so a scene keeps its sky when trails are turned on. Each
 * arc is centered on its star and sweeps `trails * MAX_SWEEP`; the parts
 * outside the band (above `calm` when set) are cut off exactly, not masked.
 */
export function starTrails(c: Ctx, o: TrailOpts): string {
  const lo = Math.max(Math.min(o.y0, o.y1), o.calm ?? -Infinity)
  const hi = Math.max(o.y0, o.y1)
  const sweep = o.trails * MAX_SWEEP
  if (!(hi - lo >= 1) || !(sweep > 0)) return ""
  const [px, py] = o.pole
  let bright = ""
  let faint = ""
  eachStar(c, o, (x, y, t, big) => {
    const r = Math.hypot(x - px, y - py)
    // A star on the pole does not move.
    if (r < 0.5) return
    const at = Math.atan2(y - py, x - px)
    let d = ""
    for (const [s, e] of clipArc(py, r, at - sweep / 2, at + sweep / 2, lo, hi)) {
      // Under half a px of arc draws nothing worth its markup.
      if (r * (e - s) < 0.5) continue
      d += `M${f(px + r * Math.cos(s))} ${f(py + r * Math.sin(s))}A${f(r)} ${f(r)} 0 0 1 ${f(px + r * Math.cos(e))} ${f(py + r * Math.sin(e))}`
    }
    // The dots' brightness ((1 - t) * 0.6 + 0.2) split at its middle, the big stars always bright.
    if (big || t < 0.5) bright += d
    else faint += d
  })
  if (!bright && !faint) return ""
  // One gradient for both paths, in user space over the band: rising from
  // nothing over the band's first TOP_FADE px (so the cut under the bar is
  // soft, not a ruled line), full below it, faint at the bottom (the
  // horizon's thicker air).
  const id = c.uid("t")
  const fade = f(Math.min(0.3, TOP_FADE / (hi - lo)) * 100) / 100
  c.defs.push(
    `<linearGradient id="${id}" gradientUnits="userSpaceOnUse" x1="0" y1="${f(lo)}" x2="0" y2="${f(hi)}"><stop offset="0" stop-color="${o.color}" stop-opacity="0"/><stop offset="${fade}" stop-color="${o.color}"/><stop offset="0.7" stop-color="${o.color}" stop-opacity="0.5"/><stop offset="1" stop-color="${o.color}" stop-opacity="0.1"/></linearGradient>`,
  )
  const [wb, wf] = trailWidths(o.maxR ?? 1.6)
  const path = (d: string, w: number, op: number) => (d ? `<path d="${d}" fill="none" stroke="url(#${id})" stroke-width="${f(w)}" stroke-opacity="${op}" stroke-linecap="round"/>` : "")
  return path(faint, wf, 0.32) + path(bright, wb, 0.62)
}
