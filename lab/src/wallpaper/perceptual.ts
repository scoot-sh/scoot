// Whether two renders of one wallpaper look the same, for a re-bake under a
// browser build other than the one that made the shipped file (where exact
// bytes cannot be expected: lab/scripts/verify-bakes.cjs). Modeled on three.js's
// own screenshot tests (a per-pixel threshold and a cap on the share of
// pixels past it), in CIEDE2000, plus the bar band's calm, which is what the
// critique judges a wallpaper by. Pure and DOM-free.

import { ciede2000, rgbToLab } from "../tokens/delta-e.ts"

/** The gates a re-bake must pass to count as the same picture. */
export const PERCEPTUAL_GATES = {
  /** No pixel further than this (ΔE00) from the shipped one. */
  maxDeltaE: 2,
  /** At most this share of pixels further than 1 ΔE00 (a just-noticeable difference). */
  overOneShare: 0.001,
  /** The bar band's mean and stdev of luminance, each within this many percent (0..100). */
  barMean: 0.5,
  barStdev: 0.5,
} as const

export interface BandStats {
  /** Mean and standard deviation of luminance (Rec. 709 weights over the sRGB bytes, 0..1), as the critique's bar check measures it. */
  mean: number
  stdev: number
  /** Mean of each channel, 0..255. */
  r: number
  g: number
  b: number
}

/** Luminance spread and mean color of the first `rows` rows of an RGBA image `w` px wide. */
export function bandStats(d: ArrayLike<number>, w: number, rows: number): BandStats {
  const end = Math.min(d.length, Math.max(0, Math.floor(w) * Math.floor(rows) * 4))
  const n = end / 4
  if (n < 1) return { mean: 0, stdev: 0, r: 0, g: 0, b: 0 }
  let sum = 0
  let sq = 0
  let red = 0
  let green = 0
  let blue = 0
  for (let i = 0; i < end; i += 4) {
    const l = (0.2126 * d[i]! + 0.7152 * d[i + 1]! + 0.0722 * d[i + 2]!) / 255
    sum += l
    sq += l * l
    red += d[i]!
    green += d[i + 1]!
    blue += d[i + 2]!
  }
  const mean = sum / n
  return { mean, stdev: Math.sqrt(Math.max(0, sq / n - mean * mean)), r: red / n, g: green / n, b: blue / n }
}

export interface PerceptualResult {
  pass: boolean
  /** Sentences, one per failed gate. */
  failures: string[]
  pixels: number
  /** Pixels whose RGB differs at all. */
  differing: number
  maxDeltaE: number
  /** Pixels further than 1 ΔE00, and their share of all pixels. */
  overOne: number
  overOneShare: number
  /** The bar band (its rows), each image's stats, and the differences in percent of luminance. */
  bar: { rows: number; a: BandStats; b: BandStats; dMean: number; dStdev: number }
}

/**
 * Compare two opaque RGBA images of `w` x `h` (alpha ignored: a wallpaper is
 * opaque) against PERCEPTUAL_GATES, with the bar band `barRows` rows tall.
 * Images of another size fail without comparing.
 */
export function comparePerceptual(a: ArrayLike<number>, b: ArrayLike<number>, w: number, h: number, barRows: number): PerceptualResult {
  const pixels = w * h
  const bar = { rows: barRows, a: bandStats(a, w, barRows), b: bandStats(b, w, barRows), dMean: 0, dStdev: 0 }
  bar.dMean = Math.abs(bar.a.mean - bar.b.mean) * 100
  bar.dStdev = Math.abs(bar.a.stdev - bar.b.stdev) * 100
  const out: PerceptualResult = { pass: false, failures: [], pixels, differing: 0, maxDeltaE: 0, overOne: 0, overOneShare: 0, bar }
  if (!(pixels > 0) || a.length !== pixels * 4 || b.length !== pixels * 4) {
    out.failures.push(`the images are not both ${w}x${h} (${a.length / 4} and ${b.length / 4} px)`)
    return out
  }
  // One scratch buffer for both pixels' Lab: nothing allocated per pixel.
  const lab = new Float64Array(6)
  for (let i = 0; i < a.length; i += 4) {
    const r1 = a[i]!
    const g1 = a[i + 1]!
    const b1 = a[i + 2]!
    const r2 = b[i]!
    const g2 = b[i + 1]!
    const b2 = b[i + 2]!
    // Most pixels of two renders of one scene are equal: no Lab for those.
    if (r1 === r2 && g1 === g2 && b1 === b2) continue
    out.differing++
    rgbToLab(r1, g1, b1, lab, 0)
    rgbToLab(r2, g2, b2, lab, 3)
    const e = ciede2000(lab[0]!, lab[1]!, lab[2]!, lab[3]!, lab[4]!, lab[5]!)
    if (e > out.maxDeltaE) out.maxDeltaE = e
    if (e > 1) out.overOne++
  }
  out.overOneShare = out.overOne / pixels
  const G = PERCEPTUAL_GATES
  if (out.maxDeltaE > G.maxDeltaE) out.failures.push(`max ΔE00 ${out.maxDeltaE.toFixed(3)} is over ${G.maxDeltaE}`)
  if (out.overOneShare > G.overOneShare) out.failures.push(`${(out.overOneShare * 100).toFixed(4)}% of pixels are over 1 ΔE00, the cap is ${G.overOneShare * 100}%`)
  if (bar.dMean > G.barMean) out.failures.push(`the bar band's mean luminance moved ${bar.dMean.toFixed(3)}%, the cap is ${G.barMean}%`)
  if (bar.dStdev > G.barStdev) out.failures.push(`the bar band's luminance stdev moved ${bar.dStdev.toFixed(3)}%, the cap is ${G.barStdev}%`)
  out.pass = out.failures.length === 0
  return out
}
