// Wallpaper transitions as an arrival field: the math the lab mocks and
// scootbg carries out natively (crates/scootbg/src/transition/field.rs; the
// two change together), with no DOM, so each piece is a unit test
// (tests/transition.test.ts).
//
// Once per change, `arrivalField` computes a low-resolution field A (one
// value in [0, 1] per CELL x CELL output px, sampled bilinearly between cell
// centers) saying when each part of the screen turns over. Each frame at
// eased progress t, a pixel whose field value is A takes the new wallpaper
// with weight
//
//   w = smoothstep(0, 1, (t * (1 + F) - A) / F)
//
// for a feather F (a fraction of the arrival range): exactly 0 everywhere
// at t = 0 and exactly 1 everywhere at t = 1, whatever the field. Inside the
// feather band (0 < w < 1) an optional lead light screens the incoming
// look's accent over the blend, strongest mid-band: k * 4w(1 - w). scootbg
// calls it the transition's `glow`.
//
// The kinds differ only in how A is made:
//
// - fade: no field; every pixel takes w = t (scootbg's fade, unchanged).
// - wipe: projection on the sweep direction (scootbg's angle convention).
// - grow: distance from a point (the pointer, or the center).
// - bloom: distance from the wallpaper's subject (the look's `position`),
//   else its brightest region, else the center, pulled earlier where the
//   incoming picture is bright, so the front follows its light.
// - dawn / dusk: the incoming picture's own light, softened. Dawn turns
//   highlights (and the sky) first, dusk shadows (and the ground) first.
//   Rank-equalized over a 4096-bin histogram, so the same share of the
//   screen turns over per unit of t on any image.
// - curtain: the projection on the sweep direction (wipe's angle; from the
//   top by default), lightly perturbed by luma.
//
// A "focus" kind (rounded-rect distance from the focused window) was mocked
// in phase 1 and dropped: it read as a wipe from the window.

/** Output px per field cell. 240 x 135 cells at 1080p, 480 x 270 at 4K. */
export const CELL = 8

export const KINDS = ["fade", "wipe", "grow", "bloom", "dawn", "dusk", "curtain"] as const
export type Kind = (typeof KINDS)[number]

export function isKind(v: unknown): v is Kind {
  return typeof v === "string" && (KINDS as readonly string[]).includes(v)
}

export type Easing = "linear" | "ease-in" | "ease-out" | "ease-in-out" | "smooth"

/** scootbg's `transition::ease`, the same five curves. */
export function ease(easing: Easing, x: number): number {
  const t = Math.min(1, Math.max(0, x))
  switch (easing) {
    case "linear":
      return t
    case "ease-in":
      return t * t * t
    case "ease-out":
      return 1 - (1 - t) ** 3
    case "ease-in-out":
      return t < 0.5 ? 4 * t * t * t : 1 - (-2 * t + 2) ** 3 / 2
    case "smooth":
      return t * t * (3 - 2 * t)
  }
}

export function smoothstep(x: number): number {
  const t = x <= 0 ? 0 : x >= 1 ? 1 : x
  return t * t * (3 - 2 * t)
}

/** `t` remapped so [a, b] spans [0, 1], smoothed: a lead window for chrome. */
export function windowed(t: number, a: number, b: number): number {
  return b <= a ? (t >= b ? 1 : 0) : smoothstep((t - a) / (b - a))
}

/** One value per cell; cell (i, j) is centered on ((i + 0.5) * cell, (j + 0.5) * cell). */
export interface Grid {
  gw: number
  gh: number
  cell: number
  v: Float32Array
}

export function gridFor(w: number, h: number, cell = CELL): Grid {
  const gw = Math.max(1, Math.ceil(w / cell))
  const gh = Math.max(1, Math.ceil(h / cell))
  return { gw, gh, cell, v: new Float32Array(gw * gh) }
}

/** The grid sampled bilinearly between cell centers at output px (x, y), clamped at the edges. */
export function sample(g: Grid, x: number, y: number): number {
  const fx = Math.min(g.gw - 1, Math.max(0, x / g.cell - 0.5))
  const fy = Math.min(g.gh - 1, Math.max(0, y / g.cell - 0.5))
  const i0 = Math.floor(fx)
  const j0 = Math.floor(fy)
  const i1 = Math.min(g.gw - 1, i0 + 1)
  const j1 = Math.min(g.gh - 1, j0 + 1)
  const ax = fx - i0
  const ay = fy - j0
  const v = g.v
  const top = v[j0 * g.gw + i0]! + (v[j0 * g.gw + i1]! - v[j0 * g.gw + i0]!) * ax
  const bot = v[j1 * g.gw + i0]! + (v[j1 * g.gw + i1]! - v[j1 * g.gw + i0]!) * ax
  return top + (bot - top) * ay
}

/** Separable box blur of `radius` cells, in place (edges clamp). */
export function blurGrid(g: Grid, radius: number, passes = 2): void {
  if (radius <= 0) return
  const { gw, gh, v } = g
  const tmp = new Float32Array(Math.max(gw, gh))
  const run = (len: number, at: (k: number) => number, put: (k: number, x: number) => void) => {
    for (let k = 0; k < len; k++) tmp[k] = at(k)
    const n = 2 * radius + 1
    let acc = 0
    for (let k = -radius; k <= radius; k++) acc += tmp[Math.min(len - 1, Math.max(0, k))]!
    for (let k = 0; k < len; k++) {
      put(k, acc / n)
      acc += tmp[Math.min(len - 1, k + radius + 1)]! - tmp[Math.max(0, k - radius)]!
    }
  }
  for (let p = 0; p < passes; p++) {
    for (let j = 0; j < gh; j++) run(gw, (i) => v[j * gw + i]!, (i, x) => (v[j * gw + i] = x))
    for (let i = 0; i < gw; i++) run(gh, (j) => v[j * gw + i]!, (j, x) => (v[j * gw + i] = x))
  }
}

/**
 * The light of an RGBA image, `w` x `h`: per cell, the mean of
 * 54 R + 183 G + 19 B (Rec.709's weights in 256ths) rounded to a byte, as
 * scootbg's worker makes it (`Light::of_xrgb`), then as a fraction lightly
 * blurred (`blur` cells, twice), as its field reads it.
 */
export function lumaGrid(rgba: ArrayLike<number>, w: number, h: number, cell = CELL, blur = 1): Grid {
  const g = gridFor(w, h, cell)
  const sum = new Float64Array(g.v.length)
  const count = new Float64Array(g.v.length)
  for (let y = 0; y < h; y++) {
    const row = Math.floor(y / cell) * g.gw
    for (let x = 0; x < w; x++) {
      const o = (y * w + x) * 4
      const k = row + Math.floor(x / cell)
      sum[k]! += 54 * rgba[o]! + 183 * rgba[o + 1]! + 19 * rgba[o + 2]!
      count[k]! += 1
    }
  }
  for (let k = 0; k < g.v.length; k++) {
    const den = count[k]! * 256
    g.v[k] = den ? Math.min(255, Math.floor((sum[k]! + Math.floor(den / 2)) / den)) / 255 : 0
  }
  blurGrid(g, blur)
  return g
}

export interface Pt {
  x: number
  y: number
}

/**
 * The brightest region of a luma grid (heavily blurred, with a mild pull
 * toward the center so an evenly bright sky does not win at the top edge),
 * or null when the picture has no region brighter than its mean to speak of.
 */
export function brightestPoint(luma: Grid): Pt | null {
  const g: Grid = { ...luma, v: Float32Array.from(luma.v) }
  blurGrid(g, Math.max(2, Math.round(Math.min(g.gw, g.gh) / 24)), 3)
  let mean = 0
  for (const x of g.v) mean += x
  mean /= g.v.length
  let best = -1
  let bestScore = -Infinity
  const cx = g.gw / 2
  const cy = g.gh / 2
  const far = Math.hypot(cx, cy)
  for (let j = 0; j < g.gh; j++)
    for (let i = 0; i < g.gw; i++) {
      const k = j * g.gw + i
      const score = g.v[k]! - CENTER_PULL * (Math.hypot(i + 0.5 - cx, j + 0.5 - cy) / far)
      if (score > bestScore) {
        bestScore = score
        best = k
      }
    }
  if (best < 0 || g.v[best]! - mean < 0.08) return null
  return { x: ((best % g.gw) + 0.5) * g.cell, y: (Math.floor(best / g.gw) + 0.5) * g.cell }
}

/** How much brightness a cell at the corner gives up against one at the center, choosing a bloom origin. */
export const CENTER_PULL = 0.25

export interface FieldInputs {
  /** Output size in px. */
  w: number
  h: number
  /** The incoming picture's luma at field resolution (lumaGrid), or null (treated as flat mid-grey). */
  luma: Grid | null
  /** grow: the pointer; bloom: the subject anchor. Absent: the center (bloom: the brightest region first). */
  origin?: Pt | null
  /** wipe, curtain: degrees clockwise from +x, y down (scootbg's convention). Absent: 0 for a wipe, 90 (from the top) for a curtain. */
  angleDeg?: number
}

export interface Field extends Grid {
  kind: Kind
  /** The px one unit of A spans, where A is a plain distance (wipe, grow), else 0. */
  rangePx: number
  /** The point the field grows from, where it has one (grow, bloom). */
  origin: Pt | null
}

/** How far each kind pulls bright cells earlier (a fraction of the range). */
export const LUMA_PULL: Record<Kind, number> = { fade: 0, wipe: 0, grow: 0, bloom: 0.15, dawn: 0, dusk: 0, curtain: 0.08 }

/** How much the dawn / dusk vertical bias weighs against the luma. */
export const LIGHT_TILT = 0.25

/** The feather of the kinds whose field is not in px, as a fraction of the range (scootbg's BLOOM_FEATHER, CURTAIN_FEATHER, LIGHT_FEATHER). */
export const FEATHER: Record<Kind, number> = { fade: 0, wipe: 0, grow: 0, bloom: 0.12, dawn: 0.22, dusk: 0.22, curtain: 0.1 }

/** The widest feather, a fraction of the range: past it the band costs more than a fade (scootbg's MAX_FEATHER). */
export const MAX_FEATHER = 0.35

/** The glow's peak strength per kind, mid-band (scootbg's glow_strength). */
export const GLOW_STRENGTH: Record<Kind, number> = { fade: 0, wipe: 0.08, grow: 0.08, bloom: 0.1, dawn: 0.06, dusk: 0.06, curtain: 0.06 }

/** How far dawn and dusk soften the light before ranking it, in cells: a twelfth of the shorter side (11 cells at 1080p), at least 1, so a small dark patch turns with its surroundings rather than last (scootbg's soften_radius). */
export function softenRadius(gw: number, gh: number): number {
  return Math.max(1, Math.round(Math.min(gw, gh) / 12))
}

/** Rescale `v` to span [0, 1]; a flat field becomes all zeros. */
export function normalize(v: Float32Array): void {
  let lo = Infinity
  let hi = -Infinity
  for (const x of v) {
    if (x < lo) lo = x
    if (x > hi) hi = x
  }
  const span = hi - lo
  for (let k = 0; k < v.length; k++) v[k] = span > 1e-9 ? (v[k]! - lo) / span : 0
}

/** The histogram bins equalize ranks over (scootbg's BINS). */
export const BINS = 4096

/**
 * Replace each value by its rank over a BINS-bin histogram (a bin's cells
 * share its middle rank), rescaled to span [0, 1]: the same share of cells
 * arrives per unit of A whatever the picture's histogram, in one pass and
 * no sort (scootbg's `equalize`). A flat input becomes all zeros.
 */
export function equalize(v: Float32Array): void {
  const n = v.length
  let lo = Infinity
  let hi = -Infinity
  for (const x of v) {
    if (x < lo) lo = x
    if (x > hi) hi = x
  }
  if (n < 2 || !(hi - lo > 1e-9)) {
    v.fill(0)
    return
  }
  const bin = (x: number) => Math.min(BINS - 1, Math.floor(((x - lo) / (hi - lo)) * BINS))
  const counts = new Uint32Array(BINS)
  for (const x of v) counts[bin(x)]!++
  const ranks = new Float32Array(BINS)
  let below = 0
  for (let b = 0; b < BINS; b++) {
    ranks[b] = below + (Math.max(1, counts[b]!) - 1) / 2
    below += counts[b]!
  }
  for (let k = 0; k < n; k++) v[k] = ranks[bin(v[k]!)]!
  normalize(v)
}

function corners(w: number, h: number): Pt[] {
  return [
    { x: 0, y: 0 },
    { x: w, y: 0 },
    { x: 0, y: h },
    { x: w, y: h },
  ]
}

/** The arrival field for `kind`. `fade` returns a flat field (blendFrame ignores it). */
export function arrivalField(kind: Kind, inp: FieldInputs, cell = CELL): Field {
  const w = Math.max(1, inp.w)
  const h = Math.max(1, inp.h)
  const g = gridFor(w, h, cell)
  const field: Field = { ...g, kind, rangePx: 0, origin: null }
  const luma = (i: number, j: number) => (inp.luma ? sample(inp.luma, (i + 0.5) * cell, (j + 0.5) * cell) : 0.5)
  const each = (f: (p: Pt, i: number, j: number) => number) => {
    for (let j = 0; j < g.gh; j++)
      for (let i = 0; i < g.gw; i++) g.v[j * g.gw + i] = f({ x: Math.min(w, (i + 0.5) * cell), y: Math.min(h, (j + 0.5) * cell) }, i, j)
  }
  const pull = LUMA_PULL[kind]
  switch (kind) {
    case "fade":
      return field
    case "wipe": {
      const a = ((inp.angleDeg ?? 0) * Math.PI) / 180
      const dx = Math.cos(a)
      const dy = Math.sin(a)
      const proj = corners(w, h).map((c) => c.x * dx + c.y * dy)
      const lo = Math.min(...proj)
      const span = Math.max(1e-9, Math.max(...proj) - lo)
      each((p) => (p.x * dx + p.y * dy - lo) / span)
      field.rangePx = span
      return field
    }
    case "grow": {
      const o = inp.origin ?? { x: w / 2, y: h / 2 }
      const far = Math.max(1e-9, ...corners(w, h).map((c) => Math.hypot(c.x - o.x, c.y - o.y)))
      each((p) => Math.hypot(p.x - o.x, p.y - o.y) / far)
      field.rangePx = far
      field.origin = o
      return field
    }
    case "bloom": {
      const o = inp.origin ?? (inp.luma && brightestPoint(inp.luma)) ?? { x: w / 2, y: h / 2 }
      const far = Math.max(1e-9, ...corners(w, h).map((c) => Math.hypot(c.x - o.x, c.y - o.y)))
      each((p, i, j) => Math.hypot(p.x - o.x, p.y - o.y) / far - pull * luma(i, j))
      normalize(g.v)
      field.origin = o
      return field
    }
    case "dawn":
    case "dusk": {
      const dawn = kind === "dawn"
      // Softened first, so a small dark patch turns with its surroundings
      // rather than late, as a cut-out; equalized so a low-contrast picture
      // still spreads the front over the whole range; then tilted, smoothed
      // once more and ranked again.
      const L: Grid = { ...g, v: new Float32Array(g.v.length) }
      for (let j = 0; j < g.gh; j++) for (let i = 0; i < g.gw; i++) L.v[j * g.gw + i] = luma(i, j)
      blurGrid(L, softenRadius(g.gw, g.gh), 2)
      equalize(L.v)
      each((p, i, j) => {
        const l = L.v[j * g.gw + i]!
        const y = p.y / h
        return dawn ? 1 - l + LIGHT_TILT * y : l + LIGHT_TILT * (1 - y)
      })
      blurGrid(g, 1, 1)
      equalize(g.v)
      return field
    }
    case "curtain": {
      const a = ((inp.angleDeg ?? 90) * Math.PI) / 180
      const dx = Math.cos(a)
      const dy = Math.sin(a)
      const proj = corners(w, h).map((c) => c.x * dx + c.y * dy)
      const lo = Math.min(...proj)
      const span = Math.max(1e-9, Math.max(...proj) - lo)
      each((p, i, j) => (p.x * dx + p.y * dy - lo) / span - pull * luma(i, j))
      normalize(g.v)
      return field
    }
  }
}

/** A frame's feather as a fraction of the arrival range: `px` for a plain distance field (wipe, grow), else `fraction`; clamped to [1/65535, MAX_FEATHER] as scootbg clamps it. */
export function featherOf(field: Field, fraction: number, px?: number): number {
  const f = px !== undefined && field.rangePx > 0 ? px / field.rangePx : fraction
  return Math.min(MAX_FEATHER, Math.max(1 / 65535, f))
}

/** The new picture's weight at field value `a`, progress `t`, feather `f`. */
export function weight(a: number, t: number, f: number): number {
  if (t <= 0) return 0
  if (t >= 1) return 1
  return smoothstep((t * (1 + f) - a) / f)
}

export interface Frame {
  /** Eased progress, 0..1. */
  t: number
  /** Feather, a fraction of the range (featherOf). */
  feather: number
  /** The lead light (scootbg's `glow`): its color as [r, g, b] bytes and its peak strength (0: off; GLOW_STRENGTH per kind). */
  lead?: { rgb: readonly [number, number, number]; k: number }
}

/**
 * Blend one frame into `dst` (RGBA, `w` x `h` buffer px) from `oldPx` and
 * `newPx` (same size). `scale` is output px per buffer px (2 for a half-size
 * preview). `rowA` is scratch for one row of field values (length >= field.gw),
 * reused across frames. Returns how many pixels sat in the feather band.
 */
export function blendFrame(
  dst: Uint8ClampedArray,
  oldPx: ArrayLike<number>,
  newPx: ArrayLike<number>,
  w: number,
  h: number,
  field: Field,
  frame: Frame,
  scale = 1,
  rowA: Float32Array = new Float32Array(field.gw),
): number {
  const t = Math.min(1, Math.max(0, frame.t))
  if (field.kind === "fade" || t <= 0 || t >= 1) {
    const k = field.kind === "fade" ? t : t >= 1 ? 1 : 0
    for (let o = 0; o < w * h * 4; o += 4) {
      dst[o] = oldPx[o]! + (newPx[o]! - oldPx[o]!) * k
      dst[o + 1] = oldPx[o + 1]! + (newPx[o + 1]! - oldPx[o + 1]!) * k
      dst[o + 2] = oldPx[o + 2]! + (newPx[o + 2]! - oldPx[o + 2]!) * k
      dst[o + 3] = 255
    }
    return field.kind === "fade" && k > 0 && k < 1 ? w * h : 0
  }
  const f = frame.feather
  const front = t * (1 + f)
  const lead = frame.lead && frame.lead.k > 0 ? frame.lead : null
  const lr = lead ? lead.rgb[0] / 255 : 0
  const lg = lead ? lead.rgb[1] / 255 : 0
  const lb = lead ? lead.rgb[2] / 255 : 0
  const { gw, gh, cell, v } = field
  let band = 0
  for (let y = 0; y < h; y++) {
    // One vertical lerp per field column per row, then one horizontal lerp per pixel.
    const fy = Math.min(gh - 1, Math.max(0, ((y + 0.5) * scale) / cell - 0.5))
    const j0 = Math.floor(fy)
    const j1 = Math.min(gh - 1, j0 + 1)
    const ay = fy - j0
    for (let i = 0; i < gw; i++) rowA[i] = v[j0 * gw + i]! + (v[j1 * gw + i]! - v[j0 * gw + i]!) * ay
    for (let x = 0; x < w; x++) {
      const fx = Math.min(gw - 1, Math.max(0, ((x + 0.5) * scale) / cell - 0.5))
      const i0 = Math.floor(fx)
      const i1 = Math.min(gw - 1, i0 + 1)
      const a = rowA[i0]! + (rowA[i1]! - rowA[i0]!) * (fx - i0)
      const u = (front - a) / f
      const o = (y * w + x) * 4
      if (u <= 0) {
        dst[o] = oldPx[o]!
        dst[o + 1] = oldPx[o + 1]!
        dst[o + 2] = oldPx[o + 2]!
      } else if (u >= 1) {
        dst[o] = newPx[o]!
        dst[o + 1] = newPx[o + 1]!
        dst[o + 2] = newPx[o + 2]!
      } else {
        band++
        const k = u * u * (3 - 2 * u)
        let r = oldPx[o]! + (newPx[o]! - oldPx[o]!) * k
        let g = oldPx[o + 1]! + (newPx[o + 1]! - oldPx[o + 1]!) * k
        let b = oldPx[o + 2]! + (newPx[o + 2]! - oldPx[o + 2]!) * k
        if (lead) {
          const s = lead.k * 4 * k * (1 - k)
          r += (255 - r) * lr * s
          g += (255 - g) * lg * s
          b += (255 - b) * lb * s
        }
        dst[o] = r
        dst[o + 1] = g
        dst[o + 2] = b
      }
      dst[o + 3] = 255
    }
  }
  return band
}

/**
 * How many field cells a frame from `prev` to `now` must repaint: the cells
 * with A in [lo * (1 + F) - F, hi * (1 + F)], grown by one cell because a
 * pixel's A is interpolated from its four nearest cell centers. Native
 * damage is these cells as row spans, so a frame repaints only the band.
 */
export function changedCells(field: Field, prev: number, now: number, feather: number): number {
  if (field.kind === "fade") return prev === now ? 0 : field.v.length
  const lo = Math.min(prev, now)
  const hi = Math.max(prev, now)
  if (lo === hi) return 0
  const a0 = lo <= 0 ? -Infinity : lo * (1 + feather) - feather
  const a1 = hi >= 1 ? Infinity : hi * (1 + feather)
  const { gw, gh, v } = field
  const inBand = (k: number) => v[k]! >= a0 - 1e-6 && v[k]! <= a1 + 1e-6
  let n = 0
  for (let j = 0; j < gh; j++)
    for (let i = 0; i < gw; i++) {
      let hit = false
      for (let dj = -1; dj <= 1 && !hit; dj++)
        for (let di = -1; di <= 1 && !hit; di++) {
          const ii = i + di
          const jj = j + dj
          if (ii >= 0 && jj >= 0 && ii < gw && jj < gh && inBand(jj * gw + ii)) hit = true
        }
      if (hit) n++
    }
  return n
}
