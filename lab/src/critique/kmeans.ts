// A picture's dominant colors (seeded k-means in CIELAB) and how far they
// sit from a look's palette roles (CIEDE2000), so the critique can say
// when a wallpaper no longer belongs to its look. Deterministic: a fixed
// sample grid, a seeded k-means++ start, a bounded number of rounds. The
// sample arrays are pooled and reused.

import { ciede2000, hexToLab, rgbToLab } from "../tokens/delta-e"
import { rng } from "../wallpaper/svg"
import type { Pixels } from "./metrics"

/** Samples taken from a picture (a regular grid, at most about this many). */
export const SAMPLES = 16384
/** The most k-means rounds; it stops sooner once no sample changes cluster. */
export const ROUNDS = 20
/** The k-means++ seed: fixed, so the same picture always gives the same clusters. */
export const KMEANS_SEED = 5

const pool = { lab: new Float64Array(0), rgb: new Uint8Array(0), assign: new Uint8Array(0), dist: new Float64Array(0) }
function grow<K extends keyof typeof pool>(k: K, n: number): (typeof pool)[K] {
  const have = pool[k]
  if (have.length >= n) return have
  const made = (have instanceof Uint8Array ? new Uint8Array(n) : new Float64Array(n)) as (typeof pool)[K]
  pool[k] = made
  return made
}

export interface Dominant {
  /** The cluster's mean color. */
  hex: string
  /** Its share of the samples, 0..1. */
  share: number
}

const hex2 = (v: number) => Math.max(0, Math.min(255, Math.round(v))).toString(16).padStart(2, "0")

/**
 * The `k` dominant colors of a picture (fewer when it has fewer distinct
 * colors), largest share first. k-means in CIELAB over a regular grid of
 * samples, started by k-means++ from a fixed seed.
 */
export function dominantColors(px: Pixels, k = 5, seed = KMEANS_SEED): Dominant[] {
  const { w, h, data } = px
  const K = Math.max(1, Math.min(16, Math.floor(k)))
  const stride = Math.max(1, Math.ceil(Math.sqrt((w * h) / SAMPLES)))
  const sw = Math.ceil(w / stride)
  const sh = Math.ceil(h / stride)
  const n = sw * sh
  if (n < 1) return []
  const lab = grow("lab", n * 3)
  const rgb = grow("rgb", n * 3)
  const assign = grow("assign", n)
  const dist = grow("dist", n)
  let s = 0
  for (let y = 0; y < h; y += stride)
    for (let x = 0; x < w; x += stride, s++) {
      const j = (y * w + x) * 4
      rgb[s * 3] = data[j]!
      rgb[s * 3 + 1] = data[j + 1]!
      rgb[s * 3 + 2] = data[j + 2]!
      rgbToLab(data[j]!, data[j + 1]!, data[j + 2]!, lab, s * 3)
    }
  // k-means++: each next center drawn with probability by squared distance.
  const r = rng(seed)
  const centers: number[] = []
  const first = Math.min(n - 1, Math.floor(r() * n))
  centers.push(lab[first * 3]!, lab[first * 3 + 1]!, lab[first * 3 + 2]!)
  const d2 = (i: number, c: number) => {
    const a = lab[i * 3]! - centers[c * 3]!
    const b = lab[i * 3 + 1]! - centers[c * 3 + 1]!
    const e = lab[i * 3 + 2]! - centers[c * 3 + 2]!
    return a * a + b * b + e * e
  }
  for (let i = 0; i < n; i++) dist[i] = d2(i, 0)
  while (centers.length / 3 < K) {
    let total = 0
    for (let i = 0; i < n; i++) total += dist[i]!
    // Every sample sits on a center: there are no more distinct colors.
    if (!(total > 1e-9)) break
    let pick = r() * total
    let chosen = n - 1
    for (let i = 0; i < n; i++) {
      pick -= dist[i]!
      if (pick < 0) {
        chosen = i
        break
      }
    }
    const c = centers.length / 3
    centers.push(lab[chosen * 3]!, lab[chosen * 3 + 1]!, lab[chosen * 3 + 2]!)
    for (let i = 0; i < n; i++) dist[i] = Math.min(dist[i]!, d2(i, c))
  }
  const kk = centers.length / 3
  const sums = new Float64Array(kk * 3)
  const counts = new Float64Array(kk)
  assign.fill(255, 0, n)
  for (let round = 0; round < ROUNDS; round++) {
    let moved = 0
    for (let i = 0; i < n; i++) {
      let best = 0
      let bd = Infinity
      for (let c = 0; c < kk; c++) {
        const v = d2(i, c)
        if (v < bd) {
          bd = v
          best = c
        }
      }
      if (assign[i] !== best) {
        assign[i] = best
        moved++
      }
    }
    if (!moved) break
    sums.fill(0)
    counts.fill(0)
    for (let i = 0; i < n; i++) {
      const c = assign[i]!
      counts[c]!++
      sums[c * 3]! += lab[i * 3]!
      sums[c * 3 + 1]! += lab[i * 3 + 1]!
      sums[c * 3 + 2]! += lab[i * 3 + 2]!
    }
    // An emptied cluster keeps its center.
    for (let c = 0; c < kk; c++)
      if (counts[c]) for (let ch = 0; ch < 3; ch++) centers[c * 3 + ch] = sums[c * 3 + ch]! / counts[c]!
  }
  // Each cluster's color is the mean of its samples' bytes.
  const rs = new Float64Array(kk * 3)
  counts.fill(0)
  for (let i = 0; i < n; i++) {
    const c = assign[i]!
    counts[c]!++
    rs[c * 3]! += rgb[i * 3]!
    rs[c * 3 + 1]! += rgb[i * 3 + 1]!
    rs[c * 3 + 2]! += rgb[i * 3 + 2]!
  }
  const out: Dominant[] = []
  for (let c = 0; c < kk; c++) {
    const m = counts[c]!
    if (!m) continue
    out.push({ hex: `#${hex2(rs[c * 3]! / m)}${hex2(rs[c * 3 + 1]! / m)}${hex2(rs[c * 3 + 2]! / m)}`, share: m / n })
  }
  return out.sort((a, b) => b.share - a.share || (a.hex < b.hex ? -1 : a.hex > b.hex ? 1 : 0))
}

export interface Drift {
  /** Share-weighted mean ΔE00 from each dominant color to its nearest role; null with no colors. */
  drift: number | null
  clusters: { hex: string; share: number; role: string; deltaE: number }[]
}

/** How far a picture's dominant colors sit from a palette's roles (each to its nearest, CIEDE2000). */
export function paletteDrift(colors: readonly Dominant[], roles: readonly { name: string; hex: string }[]): Drift {
  if (!colors.length || !roles.length) return { drift: null, clusters: [] }
  const roleLab = roles.map((r) => hexToLab(r.hex))
  let sum = 0
  let weight = 0
  const clusters = colors.map((c) => {
    const p = hexToLab(c.hex)
    let best = 0
    let bd = Infinity
    for (let i = 0; i < roles.length; i++) {
      const q = roleLab[i]!
      const d = ciede2000(p[0], p[1], p[2], q[0], q[1], q[2])
      if (d < bd) {
        bd = d
        best = i
      }
    }
    sum += c.share * bd
    weight += c.share
    return { hex: c.hex, share: c.share, role: roles[best]!.name, deltaE: bd }
  })
  return { drift: weight > 0 ? sum / weight : null, clusters }
}
