// A whole look from a wallpaper's pixels: the port of scoot-look's
// `from_image` (crates/scoot-look/src/from_image.rs and its oklab, cluster,
// palette and terminal modules), the generator behind
// `scoot look new NAME --from-image PATH`.
//
// Given the same downsampled pixels, this and the Rust produce the same
// palette: every expression below has a twin there, with the same operations
// in the same order (`h * Math.PI / 180`, `Math.floor(x + 0.5)` for rounding),
// pixel colors are quantized to integers before clustering (so the clustering
// is exact integer arithmetic), and every choice breaks ties by the same
// fixed order. tests/from-image.test.ts checks this against fixtures the Rust
// binary wrote (`scoot-look from-pixels`); tests/parity.test.ts re-runs the
// binary over the same pixels in CI. Change both sides together.

import { contrastRatio, mix } from "./color"

// --- oklab ---------------------------------------------------------------

export const SCALE = 10000

export const roundHalfUp = (x: number) => Math.floor(x + 0.5)
const clamp = (v: number, lo: number, hi: number) => Math.min(Math.max(v, lo), hi)

export function srgbToLinear(byte: number): number {
  const v = byte / 255
  return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4
}

export function linearToSrgbByte(v: number): number {
  const x = clamp(v, 0, 1)
  const encoded = x <= 0.0031308 ? 12.92 * x : 1.055 * x ** (1 / 2.4) - 0.055
  return clamp(roundHalfUp(encoded * 255), 0, 255)
}

export function linearToOklab(r: number, g: number, b: number): [number, number, number] {
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b)
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b)
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b)
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ]
}

export function oklabToLinear(l: number, a: number, b: number): [number, number, number] {
  const l_ = l + 0.3963377774 * a + 0.2158037573 * b
  const m_ = l - 0.1055613458 * a - 0.0638541728 * b
  const s_ = l - 0.0894841775 * a - 1.291485548 * b
  const l3 = l_ * l_ * l_
  const m3 = m_ * m_ * m_
  const s3 = s_ * s_ * s_
  return [
    4.0767416621 * l3 - 3.3077115913 * m3 + 0.2309699292 * s3,
    -1.2684380046 * l3 + 2.6097574011 * m3 - 0.3413193965 * s3,
    -0.0041960863 * l3 - 0.7034186147 * m3 + 1.707614701 * s3,
  ]
}

export function quantize(r: number, g: number, b: number): [number, number, number] {
  const lab = linearToOklab(srgbToLinear(r), srgbToLinear(g), srgbToLinear(b))
  return [roundHalfUp(lab[0] * SCALE), roundHalfUp(lab[1] * SCALE), roundHalfUp(lab[2] * SCALE)]
}

export interface Lch {
  l: number
  c: number
  h: number
}

export function lchFromLab(l: number, a: number, b: number): Lch {
  const c = Math.sqrt(a * a + b * b)
  let h = (Math.atan2(b, a) * 180) / Math.PI
  if (h < 0) h += 360
  return { l, c, h }
}

export const lchFromQuantized = (q: readonly number[]): Lch => lchFromLab(q[0]! / SCALE, q[1]! / SCALE, q[2]! / SCALE)

function rgbOf(hex: string): [number, number, number] {
  const ok = /^#[0-9a-fA-F]{6}$/.test(hex)
  if (!ok) return [0, 0, 0]
  return [parseInt(hex.slice(1, 3), 16), parseInt(hex.slice(3, 5), 16), parseInt(hex.slice(5, 7), 16)]
}

export function lchFromHex(hex: string): Lch {
  const [r, g, b] = rgbOf(hex)
  const lab = linearToOklab(srgbToLinear(r), srgbToLinear(g), srgbToLinear(b))
  return lchFromLab(lab[0], lab[1], lab[2])
}

const inGamut = (rgb: [number, number, number]) => rgb.every((v) => v >= -1e-9 && v <= 1 + 1e-9)

/** `#rrggbb` gamut-mapped by lowering chroma (24 bisection steps), and the chroma kept. */
export function toHex(lch: Lch): [string, number] {
  const l = clamp(lch.l, 0, 1)
  const c = Math.max(lch.c, 0)
  const rad = (lch.h * Math.PI) / 180
  const ca = Math.cos(rad)
  const sa = Math.sin(rad)
  const at = (chroma: number) => oklabToLinear(l, chroma * ca, chroma * sa)
  let kept = c
  let rgb = at(c)
  if (!inGamut(rgb)) {
    let lo = 0
    let hi = c
    for (let i = 0; i < 24; i++) {
      const mid = (lo + hi) / 2
      if (inGamut(at(mid))) lo = mid
      else hi = mid
    }
    kept = lo
    rgb = at(lo)
  }
  const hex = "#" + rgb.map((v) => linearToSrgbByte(v).toString(16).padStart(2, "0")).join("")
  return [hex, kept]
}

export function hueDelta(from: number, to: number): number {
  const d = (to - from) % 360
  return d > 180 ? d - 360 : d <= -180 ? d + 360 : d
}

export function wrapHue(h: number): number {
  const w = h % 360
  return w < 0 ? w + 360 : w
}

export function deltaE(x: string, y: string): number {
  const lab = (hex: string) => {
    const [r, g, b] = rgbOf(hex)
    return linearToOklab(srgbToLinear(r), srgbToLinear(g), srgbToLinear(b))
  }
  const p = lab(x)
  const q = lab(y)
  const dl = p[0] - q[0]
  const da = p[1] - q[1]
  const db = p[2] - q[2]
  return Math.sqrt(dl * dl + da * da + db * db)
}

// --- cluster ---------------------------------------------------------------

export const K = 8
export const ITERATIONS = 12
export const BAR_PERCENT = 4
export const BAR_WEIGHT = 4
export const EDGE_PERCENT = 3
export const EDGE_WEIGHT = 2

export const band = (n: number, percent: number) => Math.max(1, Math.floor((n * percent + 99) / 100))

export function weight(x: number, y: number, w: number, h: number): number {
  const ex = band(w, EDGE_PERCENT)
  const ey = band(h, EDGE_PERCENT)
  if (y < band(h, BAR_PERCENT)) return BAR_WEIGHT
  if (x < ex || x >= Math.max(0, w - ex) || y >= Math.max(0, h - ey)) return EDGE_WEIGHT
  return 1
}

export interface Cluster {
  lab: [number, number, number]
  weight: number
}

/** floor(a / b) for integers (b > 0), exact for |a| < 2^53. */
function floorDiv(a: number, b: number): number {
  let q = Math.floor(a / b)
  if (q * b > a) q--
  else if ((q + 1) * b <= a) q++
  return q
}

/** round(sum / weight), half up: floor((2·sum + weight) / (2·weight)). */
export const mean = (sum: number, w: number) => floorDiv(2 * sum + w, 2 * w)

function dist2(p: readonly number[], q: readonly number[]): number {
  const a = p[0]! - q[0]!
  const b = p[1]! - q[1]!
  const c = p[2]! - q[2]!
  return a * a + b * b + c * c
}

function centroid(members: number[], labs: readonly (readonly number[])[], weights: readonly number[]): [number, number, number] {
  const sum = [0, 0, 0]
  let total = 0
  for (const i of members) {
    const w = weights[i]!
    total += w
    for (let axis = 0; axis < 3; axis++) sum[axis]! += w * labs[i]![axis]!
  }
  total = Math.max(total, 1)
  return [mean(sum[0]!, total), mean(sum[1]!, total), mean(sum[2]!, total)]
}

function widest(members: number[], labs: readonly (readonly number[])[]): [number, number] {
  let best: [number, number] = [0, -1]
  for (let axis = 0; axis < 3; axis++) {
    let lo = Infinity
    let hi = -Infinity
    for (const i of members) {
      lo = Math.min(lo, labs[i]![axis]!)
      hi = Math.max(hi, labs[i]![axis]!)
    }
    const range = hi - lo
    if (range > best[1]) best = [axis, range]
  }
  return best
}

export function cluster(labs: readonly (readonly number[])[], weights: readonly number[]): Cluster[] {
  const n = Math.min(labs.length, weights.length)
  if (n === 0) return []
  const boxes: number[][] = [Array.from({ length: n }, (_, i) => i)]
  while (boxes.length < K) {
    let pick: [number, number, number] | null = null
    for (let index = 0; index < boxes.length; index++) {
      const members = boxes[index]!
      if (members.length < 2) continue
      const [axis, range] = widest(members, labs)
      let total = 0
      for (const i of members) total += weights[i]!
      const score = range * total
      if (score > 0 && (pick === null || score > pick[2])) pick = [index, axis, score]
    }
    if (pick === null) break
    const [index, axis] = pick
    const members = boxes[index]!.slice().sort((a, b) => labs[a]![axis]! - labs[b]![axis]! || a - b)
    let total = 0
    for (const i of members) total += weights[i]!
    let running = 0
    let cut = members.length - 1
    for (let position = 0; position < members.length; position++) {
      running += weights[members[position]!]!
      if (2 * running >= total) {
        cut = position + 1
        break
      }
    }
    cut = clamp(cut, 1, members.length - 1)
    boxes[index] = members.slice(0, cut)
    boxes.push(members.slice(cut))
  }
  const centers = boxes.map((m) => centroid(m, labs, weights))

  const assign = new Array<number>(n).fill(-1)
  for (let iter = 0; iter < ITERATIONS; iter++) {
    let changed = false
    for (let i = 0; i < n; i++) {
      let bestC = 0
      let bestD = Infinity
      for (let c = 0; c < centers.length; c++) {
        const d = dist2(labs[i]!, centers[c]!)
        if (d < bestD) {
          bestC = c
          bestD = d
        }
      }
      if (assign[i] !== bestC) {
        assign[i] = bestC
        changed = true
      }
    }
    if (!changed) break
    const sums = centers.map(() => [0, 0, 0])
    const totals = centers.map(() => 0)
    for (let i = 0; i < n; i++) {
      const c = assign[i]!
      const w = weights[i]!
      totals[c]! += w
      for (let axis = 0; axis < 3; axis++) sums[c]![axis]! += w * labs[i]![axis]!
    }
    for (let c = 0; c < centers.length; c++) {
      const t = totals[c]!
      if (t > 0) centers[c] = [mean(sums[c]![0]!, t), mean(sums[c]![1]!, t), mean(sums[c]![2]!, t)]
    }
  }
  const totals = centers.map(() => 0)
  for (let i = 0; i < n; i++) {
    const c = assign[i]!
    if (c >= 0 && c < totals.length) totals[c]! += weights[i]!
  }
  const out: Cluster[] = centers.map((lab, c) => ({ lab, weight: totals[c]! })).filter((c) => c.weight > 0)
  out.sort((x, y) => y.weight - x.weight || x.lab[0] - y.lab[0] || x.lab[1] - y.lab[1] || x.lab[2] - y.lab[2])
  return out
}

// --- palette ---------------------------------------------------------------

export const STEP = 0.01
export const MAX_STEPS = 100
export const DARK_BG: [number, number] = [0.2, 0.3]
export const LIGHT_BG: [number, number] = [0.93, 0.975]
export const DARK_BG_CHROMA = 0.045
export const LIGHT_BG_CHROMA = 0.025
export const ACCENT_SOURCE_CHROMA = 0.04
export const ACCENT_CHROMA: [number, number] = [0.11, 0.22]
export const ACCENT_MIN_CHROMA = 0.08
export const DARK_ACCENT_L: [number, number] = [0.7, 0.88]
export const LIGHT_ACCENT_L: [number, number] = [0.4, 0.58]
export const FALLBACK_HUES = [250, 145, 25]
/** palette.rs FAINT_CAST: the least cast chroma whose hue a gray image's fallback accent follows. */
export const FAINT_CAST = 0.006
/** palette.rs NEAR_L: a near-gray background borrows the cast of clusters this close in lightness. */
export const NEAR_L = 0.25
export const FALLBACK_CHROMA = 0.14
export const URGENT_HUES = [25, 5, 45, 350]
export const URGENT_SEPARATION = 30
/** The `[state]` ladder's default alphas as mix bytes (round(alpha × 255)): hover 0.08, pressed 0.22, selected 0.18. */
const HOVER = Math.round(0.08 * 255)
const PRESSED = Math.round(0.22 * 255)
const SELECTED = Math.round(0.18 * 255)

export type AccentSource = { cluster: number } | { hue: number } | "foreground"

export interface Roles {
  background: string
  surface: string
  foreground: string
  dim: string
  border: string
  accent: string
  "accent-fg": string
  urgent: string
}

export function walk(start: Lch, dir: number, pass: (hex: string, kept: number) => boolean): [string, boolean] {
  let last = toHex(start)[0]
  for (let i = 0; i <= MAX_STEPS; i++) {
    const l = start.l + dir * i * STEP
    if (!(l >= 0 && l <= 1)) break
    const [hex, kept] = toHex({ ...start, l })
    if (pass(hex, kept)) return [hex, true]
    last = hex
  }
  return [last, false]
}

export function cast(clusters: readonly Cluster[]): Lch {
  let a = 0
  let b = 0
  let total = 0
  for (const c of clusters) {
    a += c.lab[1] * c.weight
    b += c.lab[2] * c.weight
    total += c.weight
  }
  if (total <= 0) return { l: 0, c: 0, h: 0 }
  return lchFromLab(0, a / total / SCALE, b / total / SCALE)
}

/** palette.rs `cast_near`: the cast of the clusters within NEAR_L of lightness `l`. */
export function castNear(clusters: readonly Cluster[], l: number): Lch {
  return cast(clusters.filter((c) => Math.abs(lchFromQuantized(c.lab).l - l) <= NEAR_L))
}

export function roles(clusters: readonly Cluster[], dark: boolean): { roles: Roles; accentSource: AccentSource } {
  const dir = dark ? 1 : -1
  let total = 0
  for (const c of clusters) total += c.weight

  let pick: Cluster | null = null
  for (const c of clusters) {
    if (c.weight * 10 < total) continue
    const better = pick === null || (dark ? c.lab[0] < pick.lab[0] : c.lab[0] > pick.lab[0])
    if (better) pick = c
  }
  pick ??= clusters[0] ?? null
  const base = pick ? lchFromQuantized(pick.lab) : { l: 0.5, c: 0, h: 0 }
  const range = dark ? DARK_BG : LIGHT_BG
  const maxC = dark ? DARK_BG_CHROMA : LIGHT_BG_CHROMA
  const tone = cast(clusters)
  const near = castNear(clusters, base.l)
  const [bc, bh] = base.c >= 0.02 ? [base.c, base.h] : [Math.max(base.c, near.c * 0.5), near.h]
  const bgLch: Lch = { l: clamp(base.l, range[0], range[1]), c: Math.min(bc, maxC), h: bh }
  const background = toHex(bgLch)[0]
  const surface = toHex({ ...bgLch, l: clamp(bgLch.l + (dark ? 0.045 : 0.025), 0, 1) })[0]
  const surfaceHex = surface

  const tint = (fg: string, k: number) => mix(background, fg, k)

  const [foreground] = walk({ l: dark ? 0.93 : 0.24, c: Math.min(bgLch.c, 0.015), h: bgLch.h }, dir, (hex) => {
    return contrastRatio(hex, background) >= 7.0 && contrastRatio(hex, tint(hex, HOVER)) >= 4.5 && contrastRatio(hex, tint(hex, PRESSED)) >= 4.5
  })
  const fgLch = lchFromHex(foreground)
  const selected = tint(foreground, SELECTED)
  const pressed = tint(foreground, PRESSED)

  const [dim] = walk({ l: bgLch.l + (fgLch.l - bgLch.l) * 0.6, c: Math.min(bgLch.c * 1.2, 0.03), h: bgLch.h }, dir, (hex) => {
    return contrastRatio(hex, surfaceHex) >= 4.5 && contrastRatio(hex, background) >= 3.0
  })

  const accentPass = (hex: string, kept: number) =>
    kept >= ACCENT_MIN_CHROMA && contrastRatio(hex, background) >= 3.0 && contrastRatio(hex, selected) >= 3.0 && contrastRatio(hex, pressed) >= 3.0
  const accentL = dark ? DARK_ACCENT_L : LIGHT_ACCENT_L
  const candidates = clusters
    .map((c, i) => ({ i, lch: lchFromQuantized(c.lab), w: c.weight }))
    .filter((x) => x.lch.c >= ACCENT_SOURCE_CHROMA)
    .map((x) => ({ i: x.i, lch: x.lch, score: x.lch.c * x.w }))
  candidates.sort((x, y) => (y.score > x.score ? 1 : y.score < x.score ? -1 : x.i - y.i))
  let accent: [string, AccentSource] | null = null
  for (const { i, lch } of candidates) {
    const start: Lch = { l: clamp(lch.l, accentL[0], accentL[1]), c: clamp(lch.c, ACCENT_CHROMA[0], ACCENT_CHROMA[1]), h: lch.h }
    const [hex, ok] = walk(start, dir, accentPass)
    if (ok) {
      accent = [hex, { cluster: i }]
      break
    }
  }
  if (!accent) {
    const hues = [...(tone.c >= FAINT_CAST ? [tone.h] : []), ...FALLBACK_HUES]
    for (const h of hues) {
      const [hex, ok] = walk({ l: dark ? 0.75 : 0.5, c: FALLBACK_CHROMA, h }, dir, accentPass)
      if (ok) {
        accent = [hex, { hue: h }]
        break
      }
    }
  }
  const [accentHex, accentSource] = accent ?? [foreground, "foreground" as const]
  const accentLch = lchFromHex(accentHex)

  const order = dark ? [background, "#000000", "#ffffff"] : [background, "#ffffff", "#000000"]
  const accentFg =
    order.find((c) => contrastRatio(c, accentHex) >= 4.5) ??
    (contrastRatio("#000000", accentHex) >= contrastRatio("#ffffff", accentHex) ? "#000000" : "#ffffff")

  const [border] = walk(
    { l: bgLch.l + (fgLch.l - bgLch.l) * 0.4, c: Math.min(accentLch.c * 0.3, 0.05), h: accentLch.h },
    dir,
    (hex) => contrastRatio(hex, background) >= 3.0,
  )
  const urgentH = URGENT_HUES.find((h) => accentLch.c < ACCENT_SOURCE_CHROMA || Math.abs(hueDelta(accentLch.h, h)) >= URGENT_SEPARATION) ?? URGENT_HUES[0]!
  const [urgent] = walk({ l: dark ? 0.7 : 0.52, c: 0.17, h: urgentH }, dir, (hex) => contrastRatio(hex, background) >= 3.0)

  return {
    roles: { background, surface, foreground, dim, border, accent: accentHex, "accent-fg": accentFg, urgent },
    accentSource,
  }
}

// --- terminal --------------------------------------------------------------

export const HUES = [25, 145, 90, 255, 330, 200]
export const PULL = 50
export const BUDGET = 15
export const MIN_DELTA_E = 0.07
const ROUNDS = 8

function hued(h: number, bright: boolean, dark: boolean, background: string): string {
  const start: Lch = dark ? (bright ? { l: 0.8, c: 0.14, h } : { l: 0.72, c: 0.13, h }) : bright ? { l: 0.46, c: 0.14, h } : { l: 0.52, c: 0.13, h }
  return walk(start, dark ? 1 : -1, (hex) => contrastRatio(hex, background) >= 3.0)[0]
}

function shift(base: number, imageHues: [number, number][]): number {
  let best: [number, number] | null = null
  for (const [h, w] of imageHues) {
    const d = hueDelta(base, h)
    const better = best === null || Math.abs(d) < Math.abs(best[0]) || (Math.abs(d) === Math.abs(best[0]) && w > best[1])
    if (better) best = [d, w]
  }
  return best && Math.abs(best[0]) <= PULL ? clamp(best[0], -BUDGET, BUDGET) : 0
}

export function terminalColors(clusters: readonly Cluster[], r: Roles, dark: boolean): string[] {
  const imageHues: [number, number][] = clusters
    .map((c) => [lchFromQuantized(c.lab), c.weight] as const)
    .filter(([lch]) => lch.c >= ACCENT_SOURCE_CHROMA)
    .map(([lch, w]) => [lch.h, w])
  const shifts = HUES.map((b) => shift(b, imageHues))
  const place = () => [0, 1].map((row) => HUES.map((b, i) => hued(wrapHue(b + shifts[i]!), row === 1, dark, r.background)))
  let rows = place()
  for (let round = 0; round < ROUNDS; round++) {
    const close = new Array<boolean>(6).fill(false)
    for (const row of rows)
      for (let i = 0; i < 6; i++)
        for (let j = i + 1; j < 6; j++)
          if (deltaE(row[i]!, row[j]!) < MIN_DELTA_E) {
            close[i] = true
            close[j] = true
          }
    if (!close.some((c, i) => c && shifts[i] !== 0)) break
    for (let i = 0; i < 6; i++) if (close[i]) shifts[i] = Math.abs(shifts[i]!) <= 1 ? 0 : shifts[i]! / 2
    rows = place()
  }
  const [normal, bright] = rows as [string[], string[]]
  const bg = lchFromHex(r.background)
  const fg = lchFromHex(r.foreground)
  const dir = dark ? 1 : -1
  const black = toHex({ ...bg, l: clamp(bg.l + dir * 0.07, 0, 1) })[0]
  const gray = walk({ ...bg, l: bg.l + (fg.l - bg.l) * 0.45 }, dir, (hex) => contrastRatio(hex, r.background) >= 3.0)[0]
  return [black, ...normal, r.dim, gray, ...bright, r.foreground]
}

// --- the whole generation --------------------------------------------------

export const MAX_SIDE = 256
export const LIGHT_MEAN = 6600
export const BAR_WINDOW = 8
export const BUSY_LOCAL = 0.06

export interface Pixels {
  width: number
  height: number
  /** width × height × 3 bytes, row by row. */
  rgb: Uint8Array | Uint8ClampedArray | number[]
}

export interface BarBand {
  rows: number
  stdev: number
  local: number
  busy: boolean
}

export interface Generated {
  polarity: "dark" | "light"
  polarity_from_image: boolean
  mean_lightness: number
  palette: Roles
  accent_source: AccentSource
  terminal: string[]
  bar: BarBand
  clusters: { color: string; share: number }[]
}

/** Throws on a zero side, a side past MAX_SIDE, or the wrong byte count (as `Image::new`). */
export function checkPixels(p: Pixels): void {
  const { width: w, height: h } = p
  if (!Number.isInteger(w) || !Number.isInteger(h) || w < 1 || h < 1 || w > MAX_SIDE || h > MAX_SIDE)
    throw new Error(`a ${w}x${h} image: each side must be 1 to ${MAX_SIDE} pixels (downsample it first)`)
  if (p.rgb.length !== w * h * 3) throw new Error(`a ${w}x${h} image needs ${w * h * 3} bytes of RGB, not ${p.rgb.length}`)
}

function variance(n: number, sum: number, sumSq: number): number {
  return n === 0 ? 0 : (n * sumSq - sum * sum) / (n * n)
}

function barBand(labs: readonly (readonly number[])[], w: number, h: number): BarBand {
  const rows = band(h, BAR_PERCENT)
  const windows = Math.ceil(w / BAR_WINDOW)
  const stats = Array.from({ length: windows }, () => [0, 0, 0])
  let n = 0
  let s = 0
  let sq = 0
  for (let y = 0; y < Math.min(rows, h); y++)
    for (let x = 0; x < w; x++) {
      const lab = labs[y * w + x]
      if (!lab) continue
      const l = lab[0]!
      n += 1
      s += l
      sq += l * l
      const win = stats[Math.floor(x / BAR_WINDOW)]
      if (win) {
        win[0]! += 1
        win[1]! += l
        win[2]! += l * l
      }
    }
  let meanVar = 0
  for (const [wn, ws, wsq] of stats) meanVar += variance(wn!, ws!, wsq!)
  if (windows > 0) meanVar /= windows
  const local = Math.sqrt(meanVar) / SCALE
  return { rows, stdev: Math.sqrt(variance(n, s, sq)) / SCALE, local, busy: local > BUSY_LOCAL }
}

export function generate(p: Pixels, polarity?: "dark" | "light"): Generated {
  checkPixels(p)
  const { width: w, height: h, rgb } = p
  const n = w * h
  const labs: [number, number, number][] = new Array(n)
  const weights: number[] = new Array(n)
  let sumWl = 0
  let sumW = 0
  for (let i = 0; i < n; i++) {
    const x = i % w
    const y = Math.floor(i / w)
    const lab = quantize(rgb[i * 3]!, rgb[i * 3 + 1]!, rgb[i * 3 + 2]!)
    const wt = weight(x, y, w, h)
    sumWl += wt * lab[0]
    sumW += wt
    labs[i] = lab
    weights[i] = wt
  }
  const clusters = cluster(labs, weights)
  const fromImage = sumWl >= sumW * LIGHT_MEAN ? "light" : "dark"
  const chosen = polarity ?? fromImage
  const dark = chosen === "dark"
  const { roles: palette, accentSource } = roles(clusters, dark)
  const terminal = terminalColors(clusters, palette, dark)
  let total = 0
  for (const c of clusters) total += c.weight
  total = Math.max(total, 1)
  return {
    polarity: chosen,
    polarity_from_image: polarity === undefined,
    mean_lightness: sumW > 0 ? sumWl / sumW / SCALE : 0,
    palette,
    accent_source: accentSource,
    terminal,
    bar: barBand(labs, w, h),
    clusters: clusters.map((c) => ({ color: toHex(lchFromQuantized(c.lab))[0], share: c.weight / total })),
  }
}

/** Reads `P6\n<w> <h>\n255\n` + pixels, as scoot-look's `parse_ppm` (no comments, maxval 255, exact length). */
export function parsePpm(bytes: Uint8Array): Pixels {
  if (bytes[0] !== 0x50 || bytes[1] !== 0x36) throw new Error("not a binary pixel map (no `P6` header)")
  let pos = 2
  const ws = (b: number | undefined) => b === 0x20 || b === 0x0a || b === 0x0d || b === 0x09 || b === 0x0c
  const field = (what: string) => {
    const start = pos
    while (ws(bytes[pos])) pos++
    if (pos === start) throw new Error(`pixel map: no whitespace before the ${what}`)
    const digits = pos
    while (bytes[pos] !== undefined && bytes[pos]! >= 0x30 && bytes[pos]! <= 0x39 && pos - digits < 6) pos++
    if (pos === digits) throw new Error(`pixel map: the ${what} is not a number`)
    return Number(new TextDecoder().decode(bytes.subarray(digits, pos)))
  }
  const width = field("width")
  const height = field("height")
  const maxval = field("maximum value")
  if (maxval !== 255) throw new Error(`pixel map: maximum value ${maxval}, not 255`)
  if (!ws(bytes[pos])) throw new Error("pixel map: no whitespace after the header")
  const p = { width, height, rgb: bytes.subarray(pos + 1) }
  checkPixels(p)
  return p
}

/** The size an image is sampled at: long edge at most `max`, aspect kept (scootbg's `target_size`). */
export function targetSize(width: number, height: number, max = MAX_SIDE): [number, number] {
  const long = Math.max(width, height)
  if (long <= max || long === 0) return [width, height]
  const scale = (side: number) => clamp(Math.floor((side * max + Math.floor(long / 2)) / long), 1, max)
  return [scale(width), scale(height)]
}

/** Area-averages RGBA pixels to `tw` × `th` RGB (scootbg's box filter: exact, rounded means). */
export function boxDownsample(rgba: Uint8ClampedArray | Uint8Array, w: number, h: number, tw: number, th: number): Uint8Array {
  const out = new Uint8Array(tw * th * 3)
  const edge = (t: number, src: number, dst: number) => Math.floor((t * src) / dst)
  for (let ty = 0; ty < th; ty++) {
    const y0 = edge(ty, h, th)
    const y1 = edge(ty + 1, h, th)
    for (let tx = 0; tx < tw; tx++) {
      const x0 = edge(tx, w, tw)
      const x1 = edge(tx + 1, w, tw)
      let r = 0
      let g = 0
      let b = 0
      let n = 0
      for (let y = y0; y < y1; y++)
        for (let x = x0; x < x1; x++) {
          const i = (y * w + x) * 4
          r += rgba[i]!
          g += rgba[i + 1]!
          b += rgba[i + 2]!
          n++
        }
      n = Math.max(n, 1)
      const o = (ty * tw + tx) * 3
      out[o] = Math.floor((r + Math.floor(n / 2)) / n)
      out[o + 1] = Math.floor((g + Math.floor(n / 2)) / n)
      out[o + 2] = Math.floor((b + Math.floor(n / 2)) / n)
    }
  }
  return out
}
