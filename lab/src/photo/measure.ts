// Text contrast measured on composited pixels: a screenshot of a surface,
// and a screenshot of exactly what lies under it (the same scene without
// that surface). Used by scripts/photo-contrast.mjs over the zero-config
// photo shots (scripts/default-desktop-shot.sh with MEASURE=1), and unit
// tested on synthetic composites in tests/photo-measure.test.ts.
//
// The model: inside a small tile, every backdrop pixel of the surface is
// an affine function of the pixel under it, per channel,
//
//   shot = a + k·(under − mean)
//
// which is exactly what a flat fill at alpha α over the scene gives
// (k = 1 − α, a = α·fill + k·mean). A gentle gradient in the fill (a
// card's app wash) moves a few levels across one tile, well inside the
// inlier cut.
// The fit is least squares, refit on its inliers: glyphs and icons are the
// outliers. With the fit, the backdrop under every pixel is known, glyph
// cores included, so each mark's contrast is measured against what is
// actually behind it, not against the look's nominal fill.

export interface Image {
  width: number
  height: number
  /** RGBA, 4 bytes a pixel, row by row. */
  data: Uint8Array
}

export interface Rect {
  x: number
  y: number
  width: number
  height: number
}

/** A color a surface draws text or marks in, and the ratio it must keep. */
export interface Ink {
  name: string
  rgb: [number, number, number]
  threshold: number
  /**
   * The fewest marks the surface must show in this ink. Text that fades into
   * its backdrop stops being found at all, so a surface that should carry
   * text (the bar's clock, a card's title) fails with fewer marks than this
   * rather than passing on nothing measured. Unset: none required.
   */
  min?: number
}

/** One mark (a glyph run, an icon) found on the surface. */
export interface Mark {
  /** The mark's pixels, as indices into the measured region. */
  pixels: Uint32Array
  /** The pixel of the mark that contrasts most with what is behind it. */
  core: [number, number]
  coreRgb: [number, number, number]
  backdropRgb: [number, number, number]
  /** Contrast of the core pixel against the backdrop under it. */
  ratio: number
  bbox: Rect
  area: number
  /** The ink the core color is nearest to, or null past INK_MATCH. */
  ink: string | null
}

export interface InkVerdict {
  ink: Ink
  /** Marks matched to this ink. */
  marks: number
  /** The worst measured core ratio among them (Infinity with no marks). */
  measured: number
  /**
   * The ink's own color against the worst backdrop pixel next to any of
   * its marks: what the text would read at where it reads worst.
   */
  bound: number
  boundBackdrop: [number, number, number] | null
  /** The mark the bound was found next to, and the pixel it was read at. */
  boundMark: Mark | null
  boundAt: [number, number] | null
  /** Fewer marks than the ink's `min`: the text is gone (or never drawn). */
  missing: boolean
  pass: boolean
}

export interface SurfaceVerdict {
  /** The fitted opacity, 1 − k, averaged over the body's tiles. */
  alpha: number
  tiles: number
  unreliableTiles: number
  marks: Mark[]
  inks: InkVerdict[]
  /** Marks no listed ink matched: icons, app tiles, decorations. */
  other: Mark[]
}

const LUT = new Float64Array(256)
for (let v = 0; v < 256; v++) {
  const c = v / 255
  LUT[v] = c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4
}

/** WCAG relative luminance of 8-bit sRGB (scootui's 0.03928 knee). */
export function lum(r: number, g: number, b: number): number {
  const q = (v: number) => LUT[Math.max(0, Math.min(255, Math.round(v)))] ?? 0
  return 0.2126 * q(r) + 0.7152 * q(g) + 0.0722 * q(b)
}

export function ratioRgb(a: readonly number[], b: readonly number[]): number {
  const x = lum(a[0] ?? 0, a[1] ?? 0, a[2] ?? 0)
  const y = lum(b[0] ?? 0, b[1] ?? 0, b[2] ?? 0)
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05)
}

/** The tile edge, in pixels. */
export const TILE = 24
/** A pixel is ink when some channel sits this far off the fitted backdrop. */
export const INK_RESIDUAL = 36
/** A tile is unreliable under this share of inliers, or past this rms. */
export const MIN_INLIERS = 0.5
export const MAX_RMS = 7
/** A mark's core matches an ink within this RGB distance of its ramp. */
export const INK_MATCH = 32
/** The tallest mark that can be text, in pixels (a line of 16 px type with
 * its descenders is about 22). */
export const TEXT_MAX_HEIGHT = 40
/** How far from a mark's own pixels its backdrop is read, in pixels. */
export const HALO = 2

interface Fit {
  /** Per channel: a, k. */
  coef: Float64Array
  meanU: Float64Array
  alpha: number
  reliable: boolean
}

function px(img: Image, x: number, y: number, c: number): number {
  return img.data[(y * img.width + x) * 4 + c] ?? 0
}

/**
 * Fits one tile; `ink` marks the pixels left out (outliers). The first
 * pass is the robust start: k = 0 and `a` the per-channel median, which
 * glyphs covering under half the tile cannot move. Every later pass is
 * least squares on the previous pass's inliers, with k held to 0..1 (a
 * fill's `1 − α`: nothing composites outside it).
 */
function fitTile(shot: Image, under: Image, t: Rect, ink: Uint8Array, region: Rect): Fit {
  const coef = new Float64Array(6)
  const meanU = new Float64Array(3)
  const idx = (x: number, y: number) => (y - region.y) * region.width + (x - region.x)
  const total = t.width * t.height
  const residual = new Float64Array(total)
  const sorted = new Float64Array(total)
  for (let c = 0; c < 3; c++) {
    let i = 0
    for (let y = t.y; y < t.y + t.height; y++) for (let x = t.x; x < t.x + t.width; x++) sorted[i++] = px(shot, x, y, c)
    coef[c * 2] = sorted.sort()[total >> 1] ?? 0
    coef[c * 2 + 1] = 0
  }
  let reliable = false
  for (let pass = 0; pass < 5; pass++) {
    if (pass > 0) {
      meanU.fill(0)
      let n = 0
      for (let y = t.y; y < t.y + t.height; y++)
        for (let x = t.x; x < t.x + t.width; x++) {
          if (ink[idx(x, y)]) continue
          n++
          for (let c = 0; c < 3; c++) meanU[c]! += px(under, x, y, c)
        }
      if (n < 8) break
      for (let c = 0; c < 3; c++) {
        meanU[c]! /= n
        let su = 0, ss = 0, suu = 0, sus = 0
        for (let y = t.y; y < t.y + t.height; y++)
          for (let x = t.x; x < t.x + t.width; x++) {
            if (ink[idx(x, y)]) continue
            const u = px(under, x, y, c) - meanU[c]!
            const s = px(shot, x, y, c)
            su += u; ss += s; suu += u * u; sus += u * s
          }
        // Centered u: a is the inliers' mean shot, k their slope. Under
        // pixels all one color say nothing about k: keep 0.
        // A k that moves the tile by under one level (k times the spread
        // of what is under it) is fit noise on an opaque surface: 0.
        const fitted = suu > n ? Math.max(0, Math.min(1, (sus - (su * ss) / n) / suu)) : 0
        const k = fitted * Math.sqrt(suu / n) < 1 ? 0 : fitted
        // The level: the median of what is left once k is taken out, not
        // the mean, so the faint antialiasing beside glyphs (inside the
        // cut, all on the ink's side) cannot pull it toward the ink.
        let m = 0
        for (let y = t.y; y < t.y + t.height; y++)
          for (let x = t.x; x < t.x + t.width; x++) {
            if (ink[idx(x, y)]) continue
            sorted[m++] = px(shot, x, y, c) - k * (px(under, x, y, c) - meanU[c]!)
          }
        coef[c * 2] = sorted.subarray(0, m).sort()[m >> 1] ?? ss / n
        coef[c * 2 + 1] = k
      }
    }
    for (let y = t.y, i = 0; y < t.y + t.height; y++)
      for (let x = t.x; x < t.x + t.width; x++, i++) {
        let worst = 0
        for (let c = 0; c < 3; c++) worst = Math.max(worst, Math.abs(px(shot, x, y, c) - predict(coef, meanU, under, x, y, c)))
        residual[i] = worst
      }
    sorted.set(residual)
    const median = sorted.sort()[total >> 1] ?? 0
    // A floor of 6 levels: tight enough that a glyph's faint antialiasing
    // never joins the fit and pulls the backdrop toward the ink.
    const cut = Math.max(6, 3 * median)
    let inliers = 0
    let sq = 0
    for (let y = t.y, i = 0; y < t.y + t.height; y++)
      for (let x = t.x; x < t.x + t.width; x++, i++) {
        const out = residual[i]! > cut ? 1 : 0
        ink[idx(x, y)] = out
        inliers += 1 - out
        if (!out) sq += residual[i]! * residual[i]!
      }
    const rms = inliers ? Math.sqrt(sq / inliers) : Infinity
    reliable = pass > 0 && inliers / total >= MIN_INLIERS && rms <= MAX_RMS
  }
  return { coef, meanU, alpha: 1 - (coef[1]! + coef[3]! + coef[5]!) / 3, reliable }
}

function predict(coef: Float64Array, meanU: Float64Array, under: Image, x: number, y: number, c: number): number {
  return coef[c * 2]! + coef[c * 2 + 1]! * (px(under, x, y, c) - meanU[c]!)
}

/** Clamps `r` to the image. */
export function clampRect(r: Rect, img: Image): Rect {
  const x = Math.max(0, Math.min(img.width, Math.round(r.x)))
  const y = Math.max(0, Math.min(img.height, Math.round(r.y)))
  const x2 = Math.max(x, Math.min(img.width, Math.round(r.x + r.width)))
  const y2 = Math.max(y, Math.min(img.height, Math.round(r.y + r.height)))
  return { x, y, width: x2 - x, height: y2 - y }
}

/**
 * Measures the marks on one surface: `shot` with the surface, `under`
 * without it, `rect` where it is, `inks` the colors its text uses.
 * `opts.minAlpha` is the least fitted opacity a tile needs to count as
 * the surface's body: a rectangle found by differencing two shots also holds
 * the surface's shadow (a shadow composites as a dark fill at its own
 * alpha, at most 0.55 for `deep`) and anything else that changed (a
 * window's focus ring losing focus to the launcher). Marks there are not
 * the surface's text.
 */
export interface Options {
  /** The least fitted opacity a tile needs to count as the body. */
  minAlpha?: number
  /**
   * For an exact rectangle: marks inside a corner square this many pixels
   * on a side are dropped (a rounded corner shows what is under it, which
   * reads as a mark).
   */
  corner?: number
  /**
   * For a rectangle found by differencing: the bound reads only body tiles
   * whose four neighbors are body tiles too, so a tile straddling the
   * surface's rounded edge (part surface, part what is under it) never
   * stands in for the backdrop.
   */
  erode?: boolean
  tile?: number
}

export function measureSurface(shot: Image, under: Image, rect: Rect, inks: Ink[], opts: Options = {}): SurfaceVerdict {
  const minAlpha = opts.minAlpha ?? 0
  const tile = opts.tile ?? TILE
  if (shot.width !== under.width || shot.height !== under.height) throw new Error("shot and under differ in size")
  const region = clampRect(rect, shot)
  const n = region.width * region.height
  const ink = new Uint8Array(n)
  const backdrop = new Float32Array(n * 3)
  const reliable = new Uint8Array(n)
  let tiles = 0
  let unreliableTiles = 0
  let alphaSum = 0
  let bodyTiles = 0
  const cols = Math.ceil(region.width / tile)
  const rows = Math.ceil(region.height / tile)
  const body = new Uint8Array(cols * rows)
  for (let ty = region.y; ty < region.y + region.height; ty += tile)
    for (let tx = region.x; tx < region.x + region.width; tx += tile) {
      const t = { x: tx, y: ty, width: Math.min(tile, region.x + region.width - tx), height: Math.min(tile, region.y + region.height - ty) }
      if (t.width < 4 || t.height < 4) continue
      tiles++
      const fit = fitTile(shot, under, t, ink, region)
      if (fit.reliable && fit.alpha >= minAlpha) {
        alphaSum += fit.alpha
        bodyTiles++
        body[((ty - region.y) / tile) * cols + (tx - region.x) / tile] = 1
      } else if (!fit.reliable) unreliableTiles++
      for (let y = t.y; y < t.y + t.height; y++)
        for (let x = t.x; x < t.x + t.width; x++) {
          const i = (y - region.y) * region.width + (x - region.x)
          reliable[i] = fit.reliable && fit.alpha >= minAlpha ? 1 : 0
          for (let c = 0; c < 3; c++)
            backdrop[i * 3 + c] = Math.max(0, Math.min(255, predict(fit.coef, fit.meanU, under, x, y, c)))
          // A pixel is ink only well off the backdrop, not merely an outlier.
          if (ink[i]) {
            let worst = 0
            for (let c = 0; c < 3; c++) worst = Math.max(worst, Math.abs(px(shot, x, y, c) - backdrop[i * 3 + c]!))
            if (worst < INK_RESIDUAL) ink[i] = 0
          }
        }
    }
  // Marks are found on the body (every pixel in a body tile); with
  // `erode`, their backdrop is then read only in the body's interior.
  let marks = components(shot, region, ink, backdrop, reliable, inks)
  if (opts.erode) {
    const interior = (c: number, r: number) =>
      [[0, 0], [1, 0], [-1, 0], [0, 1], [0, -1]].every(([dc, dr]) => {
        const cc = c + dc!
        const rr = r + dr!
        return cc >= 0 && rr >= 0 && cc < cols && rr < rows && body[rr * cols + cc] === 1
      })
    for (let y = 0; y < region.height; y++)
      for (let x = 0; x < region.width; x++) {
        if (!interior(Math.floor(x / tile), Math.floor(y / tile))) reliable[y * region.width + x] = 0
      }
  }
  if (opts.corner) {
    const k = opts.corner
    const inCorner = (m: Mark) => {
      const nearX = m.bbox.x < region.x + k || m.bbox.x + m.bbox.width > region.x + region.width - k
      const nearY = m.bbox.y < region.y + k || m.bbox.y + m.bbox.height > region.y + region.height - k
      return nearX && nearY
    }
    marks = marks.filter((m) => !inCorner(m))
  }
  const verdicts: InkVerdict[] = inks.map((k) => {
    let mine = marks.filter((m) => m.ink === k.name)
    let measured = Infinity
    let bound = Infinity
    let boundBackdrop: [number, number, number] | null = null
    let boundMark: Mark | null = null
    let boundAt: [number, number] | null = null
    for (const m of mine) {
      measured = Math.min(measured, m.ratio)
      // The worst backdrop within HALO of the mark's own pixels, glyph
      // pixels included: the fitted backdrop is what lies under them. (The
      // composited pixels beside a glyph are no better a reading: within
      // a few pixels sit other marks the model leaves out.)
      halo(m, region, (i) => {
        if (!reliable[i]) return
        const b: [number, number, number] = [backdrop[i * 3]!, backdrop[i * 3 + 1]!, backdrop[i * 3 + 2]!]
        const r = ratioRgb(k.rgb, b)
        if (r < bound) {
          bound = r
          boundBackdrop = b.map(Math.round) as [number, number, number]
          boundMark = m
          boundAt = [(i % region.width) + region.x, Math.floor(i / region.width) + region.y]
        }
      })
    }
    if (opts.erode) {
      // A mark with no interior backdrop beside it sits on the edge.
      mine = mine.filter((m) => near(m, region, reliable))
      measured = mine.reduce((a, m) => Math.min(a, m.ratio), Infinity)
    }
    const missing = mine.length < (k.min ?? 0)
    return { ink: k, marks: mine.length, measured, bound, boundBackdrop, boundMark, boundAt, missing, pass: !missing && (mine.length === 0 || bound >= k.threshold) }
  })
  return {
    alpha: bodyTiles ? alphaSum / bodyTiles : NaN,
    tiles,
    unreliableTiles,
    marks,
    inks: verdicts,
    other: marks.filter((m) => m.ink === null),
  }
}

/**
 * The distance from `core` to the blend from `backdrop` to `ink`, over
 * the part of it where the ink covers at least half the pixel; Infinity
 * when the core is not even halfway to the ink.
 */
export function rampDistance(core: readonly number[], backdrop: readonly number[], ink: readonly number[]): number {
  const d = [0, 1, 2].map((c) => (ink[c] ?? 0) - (backdrop[c] ?? 0))
  const len = d[0]! * d[0]! + d[1]! * d[1]! + d[2]! * d[2]!
  const raw = len > 0 ? [0, 1, 2].reduce((s, c) => s + ((core[c] ?? 0) - (backdrop[c] ?? 0)) * d[c]!, 0) / len : 1
  // Under half the way to the ink: an edge or a tint, not a glyph's core.
  if (raw < 0.5) return Infinity
  const t = Math.min(1, raw)
  return Math.hypot(...[0, 1, 2].map((c) => (core[c] ?? 0) - ((backdrop[c] ?? 0) + t * d[c]!)))
}

/** Calls `f` with every region index within HALO of the mark's pixels. */
function halo(m: Mark, region: Rect, f: (i: number) => void): void {
  for (const p of m.pixels) {
    const x = p % region.width
    const y = (p - x) / region.width
    for (let dy = -HALO; dy <= HALO; dy++)
      for (let dx = -HALO; dx <= HALO; dx++) {
        const nx = x + dx
        const ny = y + dy
        if (nx >= 0 && ny >= 0 && nx < region.width && ny < region.height) f(ny * region.width + nx)
      }
  }
}

/** Whether any reliable pixel lies within HALO of the mark. */
function near(m: Mark, region: Rect, reliable: Uint8Array): boolean {
  let found = false
  halo(m, region, (i) => {
    if (reliable[i]) found = true
  })
  return found
}

/**
 * 8-connected ink components, each reduced to its core pixel. A component
 * with any pixel off the body (an unreliable tile, a shadow, what is
 * under the surface) is an edge, not a mark, and is dropped.
 */
function components(shot: Image, region: Rect, ink: Uint8Array, backdrop: Float32Array, reliable: Uint8Array, inks: Ink[]): Mark[] {
  const seen = new Uint8Array(ink.length)
  const marks: Mark[] = []
  const stack: number[] = []
  for (let start = 0; start < ink.length; start++) {
    if (!ink[start] || seen[start]) continue
    stack.length = 0
    stack.push(start)
    seen[start] = 1
    let x0 = Infinity, y0 = Infinity, x1 = -1, y1 = -1, area = 0
    let best = -1
    let bestRatio = 0
    let unreliable = false
    const members: number[] = []
    while (stack.length) {
      const i = stack.pop()!
      members.push(i)
      const lx = i % region.width
      const ly = (i - lx) / region.width
      area++
      x0 = Math.min(x0, lx); x1 = Math.max(x1, lx); y0 = Math.min(y0, ly); y1 = Math.max(y1, ly)
      if (!reliable[i]) unreliable = true
      const gx = lx + region.x
      const gy = ly + region.y
      const r = ratioRgb([px(shot, gx, gy, 0), px(shot, gx, gy, 1), px(shot, gx, gy, 2)], [backdrop[i * 3]!, backdrop[i * 3 + 1]!, backdrop[i * 3 + 2]!])
      if (r > bestRatio) {
        bestRatio = r
        best = i
      }
      for (let dy = -1; dy <= 1; dy++)
        for (let dx = -1; dx <= 1; dx++) {
          const nx = lx + dx
          const ny = ly + dy
          if (nx < 0 || ny < 0 || nx >= region.width || ny >= region.height) continue
          const j = ny * region.width + nx
          if (ink[j] && !seen[j]) {
            seen[j] = 1
            stack.push(j)
          }
        }
    }
    const w = x1 - x0 + 1
    const h = y1 - y0 + 1
    // Specks, edges (a surface's own outline, a hairline, a separator) and
    // marks in tiles the model could not fit are not text.
    if (area < 4 || unreliable || (w >= 40 && h <= 3) || (h >= 40 && w <= 3) || best < 0) continue
    // Taller than any line of text the desktop draws: an edge, a panel,
    // a progress track. Kept as a mark, never matched to a text ink.
    const textLike = h <= TEXT_MAX_HEIGHT
    const cx = best % region.width
    const cy = (best - cx) / region.width
    const coreRgb: [number, number, number] = [0, 1, 2].map((c) => px(shot, cx + region.x, cy + region.y, c)) as [number, number, number]
    const backdropRgb = [0, 1, 2].map((c) => Math.round(backdrop[best * 3 + c]!)) as [number, number, number]
    // The ink whose antialiasing ramp (from the backdrop to the ink) the
    // core sits on: a thin stroke's core is a blend, never the full ink,
    // so matching the core to the nearest ink color alone would call a
    // thin dark-gray stroke of black text "dim".
    let match: string | null = null
    let near = INK_MATCH
    for (const k of textLike ? inks : []) {
      const d = rampDistance(coreRgb, backdropRgb, k.rgb)
      if (d < near) {
        near = d
        match = k.name
      }
    }
    marks.push({
      pixels: Uint32Array.from(members),
      core: [cx + region.x, cy + region.y],
      coreRgb,
      backdropRgb,
      ratio: bestRatio,
      bbox: { x: x0 + region.x, y: y0 + region.y, width: w, height: h },
      area,
      ink: match,
    })
  }
  return marks
}

/**
 * The bounding box of pixels that differ between two shots by more than
 * `threshold` in some channel, inside `within`; null when none do.
 */
export function diffBox(a: Image, b: Image, within: Rect, threshold = 6): Rect | null {
  const r = clampRect(within, a)
  let x0 = Infinity, y0 = Infinity, x1 = -1, y1 = -1
  for (let y = r.y; y < r.y + r.height; y++)
    for (let x = r.x; x < r.x + r.width; x++) {
      const o = (y * a.width + x) * 4
      if (Math.abs(a.data[o]! - b.data[o]!) > threshold || Math.abs(a.data[o + 1]! - b.data[o + 1]!) > threshold || Math.abs(a.data[o + 2]! - b.data[o + 2]!) > threshold) {
        x0 = Math.min(x0, x); x1 = Math.max(x1, x); y0 = Math.min(y0, y); y1 = Math.max(y1, y)
      }
    }
  return x1 < 0 ? null : { x: x0, y: y0, width: x1 - x0 + 1, height: y1 - y0 + 1 }
}

export function hexRgb(hex: string): [number, number, number] {
  return [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16)) as [number, number, number]
}
