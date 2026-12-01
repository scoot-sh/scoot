// A hanging cable between two anchors: the catenary y = a·cosh(x / a),
// sampled into points. Shared by the places primitives that hang a line
// between two supports: a suspension bridge's main cables (bridge.ts), and
// later string bulbs between poles (rooftop) and tram wires (street).
//
// Coordinates are SVG's: y grows downward, so a cable sags toward larger y.
// The curve is fixed by its two anchors and its sag, the vertical distance
// it hangs below the straight chord between the anchors at the middle of
// the span. That holds for anchors at different heights too: the lowest
// point then slides toward the lower anchor, as a real cable's does.
//
// Pure and allocation-light: one array of n + 1 points per call.

import { f, type Pt } from "../svg.ts"

/**
 * The flattest cable the solver tries, as `a` per px of span: a sag below
 * about span·1.25e-7 (its sag) is drawn as the parabola, the catenary's
 * limit, instead.
 */
const FLATTEST = 1e6

/** Largest number of segments a catenary is sampled into. */
export const MAX_SEGMENTS = 512

/** The catenary's shape parameter `a` for a horizontal span and a mid-span sag (both px, > 0). */
function shapeFor(span: number, sag: number, rise: number): number {
  // The sag below the chord falls monotonically as a grows (a flatter
  // cable), so bisect a on a log scale between a very deep and a very flat
  // curve. 80 halvings of the exponent range are far past float precision.
  let lo = Math.log(span * 1e-4)
  let hi = Math.log(span * FLATTEST)
  for (let i = 0; i < 80; i++) {
    const mid = (lo + hi) / 2
    // A curve too deep for floats (cosh overflowing to NaN) counts as too deep.
    if (!(sagOf(span, rise, Math.exp(mid)) <= sag)) lo = mid
    else hi = mid
  }
  return Math.exp((lo + hi) / 2)
}

/**
 * The lowest point's x offset from the span's middle, for a catenary of
 * shape `a` over horizontal `span` whose far anchor is `rise` px HIGHER
 * (up is positive here) than the near one.
 */
function vertexOffset(span: number, rise: number, a: number): number {
  const s = Math.sinh(span / (2 * a))
  // asinh of a huge ratio is still finite; s is > 0 for any span > 0.
  return -a * Math.asinh(rise / (2 * a * s))
}

/** Height (up positive) of the curve above its lowest point at horizontal offset u from the lowest point. */
const lift = (u: number, a: number) => {
  // cosh(t) - 1 = 2 sinh²(t / 2), without cancellation for a nearly flat cable.
  const s = Math.sinh(u / (2 * a))
  return 2 * a * s * s
}

/** Sag below the chord at mid-span for shape a (up positive: rise is the far anchor's height over the near one). */
function sagOf(span: number, rise: number, a: number): number {
  const xv = vertexOffset(span, rise, a)
  // Height of the near anchor and the middle, relative to the lowest point.
  const near = lift(-span / 2 - xv, a)
  const mid = lift(-xv, a)
  const chordMid = near + rise / 2
  return chordMid - mid
}

/**
 * Sample the cable hanging from `from` to `to` (SVG px; y down) with `sag`
 * px of dip below their chord at mid-span, as `segments` + 1 points from
 * `from` to `to` inclusive. The first and last points are exactly the
 * anchors. A sag of 0 (or less), anchors at the same x, or a non-finite
 * input give the straight chord; a sag under about span·1.25e-7 gives the
 * parabola with that sag (indistinguishable from the catenary there); `segments` is clamped to 1..MAX_SEGMENTS.
 */
export function catenary(from: Pt, to: Pt, sag: number, segments = 32): Pt[] {
  const n = Math.max(1, Math.min(MAX_SEGMENTS, Math.round(Number.isFinite(segments) ? segments : 1)))
  const [x0, y0] = from
  const [x1, y1] = to
  const span = x1 - x0
  const out: Pt[] = new Array(n + 1)
  const straight = !(sag > 0) || !Number.isFinite(sag) || !(Math.abs(span) > 1e-9) || ![x0, y0, x1, y1].every(Number.isFinite)
  if (straight) {
    for (let i = 0; i <= n; i++) {
      const t = i / n
      out[i] = [x0 + (x1 - x0) * t, y0 + (y1 - y0) * t]
    }
    out[0] = [x0, y0]
    out[n] = [x1, y1]
    return out
  }
  // Work left to right with up positive, then map back.
  const L = Math.abs(span)
  const dir = Math.sign(span)
  const rise = y0 - y1 // the far anchor's height over the near one (SVG y is down)
  // Flatter than the solver's flattest cable (a = span·1e6, a sag of about
  // span·1.25e-7): take the catenary's limit there, the parabola, which hangs
  // exactly `sag` below the chord at mid-span.
  if (sag <= sagOf(L, rise, L * FLATTEST)) {
    for (let i = 0; i <= n; i++) {
      const t = i / n
      out[i] = [x0 + (x1 - x0) * t, y0 + (y1 - y0) * t + 4 * sag * t * (1 - t)]
    }
    out[0] = [x0, y0]
    out[n] = [x1, y1]
    return out
  }
  const a = shapeFor(L, sag, rise)
  const xv = vertexOffset(L, rise, a)
  const base = lift(-L / 2 - xv, a) // the near anchor's height above the lowest point
  for (let i = 0; i <= n; i++) {
    const u = (i / n) * L // distance from the near anchor
    const h = lift(u - L / 2 - xv, a) - base
    out[i] = [x0 + dir * u, y0 - h]
  }
  out[0] = [x0, y0]
  out[n] = [x1, y1]
  return out
}

/**
 * The cable's height at `x` (SVG px) for sampled points from catenary(),
 * by linear interpolation; outside the anchors, the nearer anchor's height.
 * Points must run in x order (either direction).
 */
export function catenaryAt(points: readonly Pt[], x: number): number {
  const n = points.length
  if (n === 0) return NaN
  const first = points[0]!
  const last = points[n - 1]!
  const asc = last[0] >= first[0]
  const lo = asc ? first : last
  const hi = asc ? last : first
  if (x <= lo[0]) return lo[1]
  if (x >= hi[0]) return hi[1]
  // Binary search for the segment holding x.
  let i = 0
  let j = n - 1
  while (j - i > 1) {
    const m = (i + j) >> 1
    if (points[m]![0] <= x === asc) i = m
    else j = m
  }
  const [ax, ay] = points[i]!
  const [bx, by] = points[j]!
  return bx === ax ? ay : ay + ((by - ay) * (x - ax)) / (bx - ax)
}

/** Sampled points as SVG path data: `M x,y L x,y ...` (one decimal place, as the rest of the generator writes). */
export function catenaryPath(points: readonly Pt[]): string {
  let d = ""
  for (let i = 0; i < points.length; i++) {
    const [x, y] = points[i]!
    d += `${i === 0 ? "M" : "L"}${f(x)},${f(y)}`
  }
  return d
}
