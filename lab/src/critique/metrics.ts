// Image metrics on a wallpaper's RGBA, for the critique and the sweep:
// high-frequency energy under the windows, where salience falls, whether a
// subject reads at thumbnail size, and the longest flat band in a smooth
// gradient. Pure, deterministic float math on the bytes; one pass or a
// downsampled pass each. The working arrays live in one pool that grows to
// the largest image measured and is reused after that, so measuring
// allocates nothing per call once warm (the k-means is in kmeans.ts).

import type { Rect } from "../scene/layout"
import { rgbToLab } from "../tokens/delta-e"

/** RGBA bytes, row-major, 4 per pixel (an ImageData's shape). */
export interface Pixels {
  data: Uint8ClampedArray | Uint8Array
  w: number
  h: number
}

// --- the pool --------------------------------------------------------------------

const pool = {
  luma: new Uint8Array(0),
  mask: new Uint8Array(0),
  grid: new Float64Array(0),
  integral: new Float64Array(0),
  thumb: new Float64Array(0),
  mask2: new Uint8Array(0),
  packed: new Uint32Array(0),
  rowRun: new Uint32Array(0),
  colRun: new Uint32Array(0),
  colStart: new Uint32Array(0),
}
type Pool = typeof pool

/** The pooled array `k` with room for at least `n` entries. */
function grow<K extends keyof Pool>(k: K, n: number): Pool[K] {
  const have = pool[k]
  if (have.length >= n) return have
  const made = (have instanceof Uint8Array ? new Uint8Array(n) : have instanceof Uint32Array ? new Uint32Array(n) : new Float64Array(n)) as Pool[K]
  pool[k] = made
  return made
}

/** Whether a Pixels value is one this module can read: positive whole sizes and enough bytes. */
export function readable(px: Pixels): boolean {
  return Number.isInteger(px.w) && Number.isInteger(px.h) && px.w > 0 && px.h > 0 && px.data.length >= px.w * px.h * 4
}

/** 8-bit luma (Rec. 709 weights on the sRGB bytes), pooled. */
export function lumaOf(px: Pixels): Uint8Array {
  const n = px.w * px.h
  const out = grow("luma", n)
  const d = px.data
  for (let i = 0, j = 0; i < n; i++, j += 4) out[i] = (54 * d[j]! + 183 * d[j + 1]! + 19 * d[j + 2]! + 128) >> 8
  return out
}

// --- busyness under windows ----------------------------------------------------------

/**
 * Mean 3x3 Sobel magnitude (|gx| + |gy|, in 8-bit luma levels) over the
 * pixels inside `rects` (image px; the outer one-pixel border is left
 * out). A flat field is 0; a hard checkerboard of 0 and 255 is the
 * maximum, about 1020. Null when no pixel falls inside.
 */
export function sobelMean(px: Pixels, rects: readonly Rect[], luma: Uint8Array = lumaOf(px)): number | null {
  const { w, h } = px
  if (w < 3 || h < 3) return null
  const mask = grow("mask", w * h)
  mask.fill(0, 0, w * h)
  let any = false
  for (const r of rects) {
    const x0 = Math.max(1, Math.floor(r.x))
    const x1 = Math.min(w - 1, Math.ceil(r.x + r.w))
    const y0 = Math.max(1, Math.floor(r.y))
    const y1 = Math.min(h - 1, Math.ceil(r.y + r.h))
    if (!(x1 > x0 && y1 > y0)) continue
    any = true
    for (let y = y0; y < y1; y++) mask.fill(1, y * w + x0, y * w + x1)
  }
  if (!any) return null
  let sum = 0
  let n = 0
  for (let y = 1; y < h - 1; y++) {
    const row = y * w
    for (let x = 1; x < w - 1; x++) {
      const i = row + x
      if (!mask[i]) continue
      const a = luma[i - w - 1]!
      const b = luma[i - w]!
      const c = luma[i - w + 1]!
      const d = luma[i - 1]!
      const f = luma[i + 1]!
      const g = luma[i + w - 1]!
      const hh = luma[i + w]!
      const k = luma[i + w + 1]!
      const gx = c + 2 * f + k - a - 2 * d - g
      const gy = g + 2 * hh + k - a - 2 * b - c
      sum += Math.abs(gx) + Math.abs(gy)
      n++
    }
  }
  return n ? sum / n : null
}

// --- salience ----------------------------------------------------------------------

/** Cells across the salience grid (about; the cell is a whole number of px). */
const GRID = 120

/** Sum of a box in a (gw+1) x (gh+1) integral image, clamped to the grid. */
function boxSum(I: Float64Array, off: number, gw: number, gh: number, x0: number, y0: number, x1: number, y1: number): number {
  const a = Math.max(0, x0)
  const b = Math.max(0, y0)
  const c = Math.min(gw, x1)
  const d = Math.min(gh, y1)
  const s = gw + 1
  return I[off + d * s + c]! - I[off + b * s + c]! - I[off + d * s + a]! + I[off + b * s + a]!
}

/**
 * Where a picture's salience falls: on a grid of about 120 cells across,
 * each cell's CIELAB color against its surround at two scales (a cell
 * against a small neighborhood, a patch against a wide one), as a
 * Euclidean distance; the result is the share of the total that falls in
 * the columns `third.x0..third.x1` (image px). Only the picture below
 * `top` is gridded: the bar covers the band above it, so it neither draws
 * salience nor sets a surround. A field with one
 * subject scores near 1 for the subject's third; a uniform texture
 * scores about the third's share of the width. Null for a flat picture
 * (no salience anywhere) or one too small to grid.
 */
export function focalShare(px: Pixels, third: { x0: number; x1: number }, top = 0): number | null {
  const { w, data } = px
  const y0 = Math.max(0, Math.min(px.h, Math.ceil(Number.isFinite(top) ? top : 0)))
  const cell = Math.max(1, Math.round(w / GRID))
  const gw = Math.floor(w / cell)
  const gh = Math.floor((px.h - y0) / cell)
  if (gw < 4 || gh < 4) return null
  const cells = gw * gh
  const grid = grow("grid", cells * 3)
  const area = cell * cell
  // Each cell's mean sRGB, then its CIELAB.
  const lab = [0, 0, 0]
  for (let gy = 0; gy < gh; gy++)
    for (let gx = 0; gx < gw; gx++) {
      let r = 0
      let g = 0
      let b = 0
      for (let y = y0 + gy * cell; y < y0 + (gy + 1) * cell; y++) {
        let j = (y * w + gx * cell) * 4
        for (let x = 0; x < cell; x++, j += 4) {
          r += data[j]!
          g += data[j + 1]!
          b += data[j + 2]!
        }
      }
      rgbToLab(Math.round(r / area), Math.round(g / area), Math.round(b / area), lab)
      const o = (gy * gw + gx) * 3
      grid[o] = lab[0]!
      grid[o + 1] = lab[1]!
      grid[o + 2] = lab[2]!
    }
  // One integral image per channel, back to back.
  const plane = (gw + 1) * (gh + 1)
  const I = grow("integral", plane * 3)
  for (let ch = 0; ch < 3; ch++) {
    const off = ch * plane
    I.fill(0, off, off + gw + 1)
    for (let y = 1; y <= gh; y++) {
      let row = 0
      I[off + y * (gw + 1)] = 0
      for (let x = 1; x <= gw; x++) {
        row += grid[((y - 1) * gw + (x - 1)) * 3 + ch]!
        I[off + y * (gw + 1) + x] = I[off + (y - 1) * (gw + 1) + x]! + row
      }
    }
  }
  const scales: [number, number][] = [
    [0, Math.max(2, Math.round(gw / 24))],
    [Math.max(1, Math.round(gw / 30)), Math.max(3, Math.round(gw / 8))],
  ]
  let total = 0
  let inThird = 0
  for (let gy = 0; gy < gh; gy++)
    for (let gx = 0; gx < gw; gx++) {
      let s = 0
      for (const [rc, rs] of scales) {
        const n1 = (Math.min(gw, gx + rc + 1) - Math.max(0, gx - rc)) * (Math.min(gh, gy + rc + 1) - Math.max(0, gy - rc))
        const n2 = (Math.min(gw, gx + rs + 1) - Math.max(0, gx - rs)) * (Math.min(gh, gy + rs + 1) - Math.max(0, gy - rs))
        let d2 = 0
        for (let ch = 0; ch < 3; ch++) {
          const off = ch * plane
          const c = boxSum(I, off, gw, gh, gx - rc, gy - rc, gx + rc + 1, gy + rc + 1) / n1
          const sr = boxSum(I, off, gw, gh, gx - rs, gy - rs, gx + rs + 1, gy + rs + 1) / n2
          d2 += (c - sr) * (c - sr)
        }
        s += Math.sqrt(d2)
      }
      total += s
      const cx = (gx + 0.5) * cell
      if (cx >= third.x0 && cx < third.x1) inThird += s
    }
  // Below a hundredth of a ΔE per cell there is nothing to look at.
  if (!(total > cells * 0.01)) return null
  return inThird / total
}

// --- thumbnail read --------------------------------------------------------------------

/** sRGB byte to linear light. */
const LIN = (() => {
  const t = new Float64Array(256)
  for (let i = 0; i < 256; i++) {
    const s = i / 255
    t[i] = s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4
  }
  return t
})()

/**
 * Each subject against its surround at thumbnail size: the picture boxed
 * down by `factor` (image px per thumbnail px, a whole number from 1), then
 * the mean relative luminance of the subject's square (its center, `half`
 * either side, image px) against the ring around it out to three times
 * that, as a WCAG ratio (1 when they match, 21 for black on white). Null
 * for a subject whose square or ring is wholly off the picture.
 */
export function thumbnailRead(px: Pixels, subjects: readonly { x: number; y: number; half: number }[], factor: number): (number | null)[] {
  const f = Math.max(1, Math.floor(Number.isFinite(factor) ? factor : 1))
  const tw = Math.floor(px.w / f)
  const th = Math.floor(px.h / f)
  if (tw < 1 || th < 1) return subjects.map(() => null)
  // The thumbnail's luminance as an integral image, (tw+1) x (th+1).
  const s = tw + 1
  const I = grow("thumb", s * (th + 1))
  I.fill(0, 0, s)
  const d = px.data
  const per = f * f
  for (let ty = 1; ty <= th; ty++) {
    let row = 0
    I[ty * s] = 0
    for (let tx = 1; tx <= tw; tx++) {
      let sum = 0
      for (let y = (ty - 1) * f; y < ty * f; y++) {
        let j = (y * px.w + (tx - 1) * f) * 4
        for (let x = 0; x < f; x++, j += 4) sum += 0.2126 * LIN[d[j]!]! + 0.7152 * LIN[d[j + 1]!]! + 0.0722 * LIN[d[j + 2]!]!
      }
      row += sum / per
      I[ty * s + tx] = I[(ty - 1) * s + tx]! + row
    }
  }
  const box = (x0: number, y0: number, x1: number, y1: number): [number, number] => {
    const a = Math.max(0, Math.min(tw, x0))
    const b = Math.max(0, Math.min(th, y0))
    const c = Math.max(a, Math.min(tw, x1))
    const e = Math.max(b, Math.min(th, y1))
    return [I[e * s + c]! - I[b * s + c]! - I[e * s + a]! + I[b * s + a]!, (c - a) * (e - b)]
  }
  return subjects.map((sub) => {
    if (![sub.x, sub.y, sub.half].every(Number.isFinite)) return null
    const cx = sub.x / f
    const cy = sub.y / f
    const hh = Math.max(1, sub.half / f)
    const [si, ni] = box(Math.round(cx - hh), Math.round(cy - hh), Math.round(cx + hh), Math.round(cy + hh))
    const [so, no] = box(Math.round(cx - 3 * hh), Math.round(cy - 3 * hh), Math.round(cx + 3 * hh), Math.round(cy + 3 * hh))
    const ring = no - ni
    if (ni <= 0 || ring <= 0) return null
    const a = si / ni
    const b = (so - si) / ring
    return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05)
  })
}

// --- banding ----------------------------------------------------------------------------

export interface BandRun {
  /** Length of the longest band, image px (0 when there is none). */
  run: number
  /** A pixel in it, image px, and the axis it is measured along (across the band). */
  x: number
  y: number
  axis: "row" | "column" | null
}

function set(b: BandRun, run: number, x: number, y: number, axis: BandRun["axis"]) {
  b.run = run
  b.x = x
  b.y = y
  b.axis = axis
}

/**
 * Whether two packed 0xBBGGRR colors are one stair apart: every channel
 * within 2 levels, at least one apart. Returns the direction (the sign of
 * the channels' summed difference b − a) or 0 when they are not.
 */
function stairStep(a: number, b: number): number {
  const dr = (b & 255) - (a & 255)
  const dg = ((b >> 8) & 255) - ((a >> 8) & 255)
  const db = ((b >> 16) & 255) - ((a >> 16) & 255)
  const m = Math.max(Math.abs(dr), Math.abs(dg), Math.abs(db))
  return m >= 1 && m <= 2 ? Math.sign(dr + dg + db) : 0
}

/**
 * The widest band of one 8-bit color in a smooth gradient, measured across
 * the band. Through each pixel, the run of its color along its row and
 * along its column; the shorter of the two crosses the band (a vertical
 * gradient's rows are one color edge to edge), and it counts when it is a
 * stair: entered and left by a step of 1 or 2 levels the same way. A flat
 * field and hard edges score 0. Measure before grain, which dithers the
 * stairs away. Three sequential passes over pooled arrays.
 */
export function bandingRun(px: Pixels): BandRun {
  const { w, h, data: d } = px
  const best: BandRun = { run: 0, x: 0, y: 0, axis: null }
  const n = w * h
  const packed = grow("packed", n)
  for (let i = 0, j = 0; i < n; i++, j += 4) packed[i] = d[j]! | (d[j + 1]! << 8) | (d[j + 2]! << 16)
  // Each pixel's row run and whether it is a stair.
  const rowRun = grow("rowRun", n)
  const rowOk = grow("mask", n)
  for (let y = 0; y < h; y++) {
    const row = y * w
    const end = row + w
    let start = row
    for (let i = row + 1; i <= end; i++) {
      if (i < end && packed[i] === packed[i - 1]) continue
      let ok = 0
      if (start > row && i < end) {
        const into = stairStep(packed[start - 1]!, packed[start]!)
        ok = into !== 0 && into === stairStep(packed[i - 1]!, packed[i]!) ? 1 : 0
      }
      const len = i - start
      for (let k = start; k < i; k++) {
        rowRun[k] = len
        rowOk[k] = ok
      }
      start = i
    }
  }
  // Each pixel's column run and whether it is a stair, row by row (each column's open run kept in colStart).
  const colRun = grow("colRun", n)
  const colOk = grow("mask2", n)
  const colStart = grow("colStart", w)
  colStart.fill(0, 0, w)
  for (let y = 1; y <= h; y++) {
    for (let x = 0; x < w; x++) {
      const i = y * w + x
      if (y < h && packed[i] === packed[i - w]) continue
      const s0 = colStart[x]!
      let ok = 0
      if (s0 > 0 && y < h) {
        const first = s0 * w + x
        const into = stairStep(packed[first - w]!, packed[first]!)
        ok = into !== 0 && into === stairStep(packed[i - w]!, packed[i]!) ? 1 : 0
      }
      const len = y - s0
      for (let k = s0 * w + x; k < i; k += w) {
        colRun[k] = len
        colOk[k] = ok
      }
      colStart[x] = y
    }
  }
  // The shorter run through each pixel crosses its band; on a tie either may.
  for (let i = 0; i < n; i++) {
    const r = rowRun[i]!
    const c = colRun[i]!
    if (c <= r && colOk[i] && c > best.run) set(best, c, i % w, Math.floor(i / w), "column")
    else if (r <= c && rowOk[i] && r > best.run) set(best, r, i % w, Math.floor(i / w), "row")
  }
  return best
}
