// The G-buffer: the scene's structure map, one RGBA8 pixel per output
// pixel, drawn from the ID-mode SVG (idmap.ts):
//
// - R: the layer's index in the spec + 1 (0: no solid layer there);
// - G: pseudo-depth, 0 far .. 255 near (the sky 0; the other solid layers 1..255, each
//   a step of the stack, a banded layer one step per band; terrain3d and
//   scene3d their true view depth inside their step);
// - B: the sub-index inside the layer (a ridge band, a tree, a window);
// - A: coverage (255 where a solid layer is drawn, 0 where none is).
//
// The ID raster is drawn without anti-aliasing, so nearly every covered
// pixel holds an exact ID; Chromium still anti-aliases a clip path's edge
// (an emblem's highlight, a planet's print dots). resolveIds replaces each
// such blend with its nearer neighbor's ID, including a blend whose bytes
// happen to name another layer's ID, so a stage never sees a pixel the
// scene did not draw as that ID. Also here: a stage's layer scope as the
// mask the runner tests per pixel, and the false-color view of the map.
//
// Pure and DOM-free: the runner calls it in the page, the tests in Node.

import type { IdEntry, LayerScope } from "./types.ts"

/** The most IDs the G-buffer can name (R is a byte; 0 is "none"). */
export const MAX_IDS = 255

/** An ID pixel's color as SVG hex. */
export function idHex(r: number, g: number, b: number): string {
  const n = ((r & 255) << 16) | ((g & 255) << 8) | (b & 255)
  return `#${n.toString(16).padStart(6, "0")}`
}

/** A depth 0 (far) .. 1 (near) as G's byte. */
export const depthByte = (d: number) => Math.round(255 * Math.min(1, Math.max(0, d)))

/** What scoping needs to know of a spec's layers: each one's type and whether it writes an ID. */
export interface ScopeLayer {
  type: string
  solid: boolean
}

/** The IDs a scope names (bit r of 256). */
function scopeIds(sel: LayerScope, layers: readonly ScopeLayer[]): Uint8Array {
  const on = new Uint8Array(256)
  if (sel === "all") on.fill(1)
  else if (sel === "solid") on.fill(1, 1)
  else
    for (const item of sel) {
      if (typeof item === "number") {
        if (Number.isInteger(item) && item >= 0 && item < layers.length && item < MAX_IDS && layers[item]!.solid) on[item + 1] = 1
      } else
        layers.forEach((l, i) => {
          if (l.type === item && l.solid && i < MAX_IDS) on[i + 1] = 1
        })
    }
  return on
}

/**
 * A stage's scope as 8 uint32 words (bit r of word r >> 5: the stage
 * applies to pixels of ID r), or null when it has none. `exceptLayers`
 * is the complement of what it names.
 */
export function scopeMask(s: { layers?: LayerScope; exceptLayers?: LayerScope }, layers: readonly ScopeLayer[]): number[] | null {
  const sel = s.layers ?? s.exceptLayers
  if (sel === undefined) return null
  const on = scopeIds(sel, layers)
  const invert = s.layers === undefined
  const words = [0, 0, 0, 0, 0, 0, 0, 0]
  for (let r = 0; r < 256; r++) if ((on[r] === 1) !== invert) words[r >> 5] = (words[r >> 5]! | (1 << (r & 31))) >>> 0
  return words
}

/** Whether a mask covers ID r. */
export const inScope = (mask: readonly number[], r: number) => ((mask[r >> 5]! >>> (r & 31)) & 1) === 1

/** Per R, how many sub-indices it may hold (0: not an ID of this scene), and the G span it may hold. */
function idTable(ids: readonly IdEntry[]): { subs: Uint16Array; gLo: Uint8Array; gHi: Uint8Array; clip: Uint8Array; clipped: boolean } {
  const subs = new Uint16Array(256)
  const gLo = new Uint8Array(256)
  const gHi = new Uint8Array(256)
  const clip = new Uint8Array(256)
  let clipped = false
  for (const e of ids)
    if (e.r >= 1 && e.r <= MAX_IDS) {
      subs[e.r] = Math.max(1, Math.min(256, e.subs))
      gLo[e.r] = Math.min(e.depth[0], e.depth[1])
      gHi[e.r] = Math.max(e.depth[0], e.depth[1])
      if (e.clipped) clip[e.r] = 1
      clipped ||= !!e.clipped
    }
  return { subs, gLo, gHi, clip, clipped }
}

/** The 8 neighbors, in the order a tie between equally near ones is broken. */
const NEIGHBORS: readonly [number, number][] = [
  [-1, 0],
  [1, 0],
  [0, -1],
  [0, 1],
  [-1, -1],
  [1, -1],
  [-1, 1],
  [1, 1],
]

/**
 * Whether ID pixel p (R, G, B at `p`) is a blend of the IDs at `a` and `b`:
 * on the segment between them, every channel within 1 (rounding) of one
 * common mix, strictly inside it. Chromium anti-aliases a clip path's edge
 * by mixing the bytes linearly, so such a pixel can be another layer's exact
 * ID: an emblem part (5, 255, 0) over the sky (1, 0, 0) at a third is
 * (2, 85, 0), the sun's ID in that scene. Returns the mix (0 at a, 1 at b),
 * or -1.
 */
export function blendOf(px: Uint8Array | Uint8ClampedArray, p: number, a: number, b: number): number {
  let span = 0
  let c = 0
  for (let k = 0; k < 3; k++) {
    const d = Math.abs(px[b + k]! - px[a + k]!)
    if (d > span) {
      span = d
      c = k
    }
  }
  if (span < 2) return -1
  const t = (px[p + c]! - px[a + c]!) / (px[b + c]! - px[a + c]!)
  if (!(t > 0 && t < 1)) return -1
  for (let k = 0; k < 3; k++) if (Math.abs(px[a + k]! + t * (px[b + k]! - px[a + k]!) - px[p + k]!) > 1) return -1
  return t
}

/** A pixel's state in resolveIds' first pass. */
const NONE = 0
const INVALID = 1
const LONE = 2
const TRUSTED = 3

/**
 * Check every pixel of an ID raster (RGBA, w x h, rows top-down) against
 * the IDs the scene holds, in place:
 *
 * - no coverage (A 0): all four channels 0;
 * - a valid ID (R in `ids`, B under its sub count, G in its depth span) in a
 *   2 x 2 block of that ID (trusted): kept as is;
 * - a valid ID in no such block (lone) that is a blend of two trusted
 *   8-neighbors' IDs (blendOf: a clip-path edge whose mix happens to name an
 *   ID), at least one of them a clipped layer's (IdEntry.clipped), of two
 *   layers or of two parts of one layer at one depth: the nearer of the two;
 *   any other lone pixel (a one-pixel shape, a thin ridge band, terrain3d's
 *   per-pixel depth: everything not clipped is drawn crisp) is kept;
 * - anything else (a blend that names no ID of the scene): the trusted
 *   neighbor, or failing one the lone valid neighbor, whose R, G, B are
 *   nearest (sum of absolute differences; ties in a fixed order), with full
 *   coverage; with no valid neighbor, no coverage.
 *
 * A pixel is only ever replaced by a value read from a pixel this call
 * never changes before reading it, so the result does not depend on the scan
 * order. `state` is scratch of at least w * h bytes (allocated when absent).
 * Returns how many pixels it replaced.
 */
export function resolveIds(px: Uint8Array | Uint8ClampedArray, w: number, h: number, ids: readonly IdEntry[], state?: Uint8Array): number {
  const { subs, gLo, gHi, clip, clipped } = idTable(ids)
  const valid = (i: number) => {
    const r = px[i]!
    const g = px[i + 1]!
    return px[i + 3]! > 0 && subs[r]! > px[i + 2]! && g >= gLo[r]! && g <= gHi[r]!
  }
  const n = w * h
  const st = state && state.length >= n ? state : new Uint8Array(n)
  // Pixels as words, to compare R, G, B in one test (a copy only when the bytes are not word-aligned).
  const u = px.byteOffset % 4 === 0 ? new Uint32Array(px.buffer, px.byteOffset, n) : new Uint32Array(px.slice(0, n * 4).buffer)
  const RGB = new Uint8Array(new Uint32Array([1]).buffer)[0] === 1 ? 0x00ffffff : 0xffffff00
  const COVER = ~RGB >>> 0
  // Whether word j is covered and has RGB c.
  const eq = (j: number, c: number) => (u[j]! & RGB) === c && (u[j]! & COVER) !== 0
  // Pass 1: every pixel's state, from the raster as drawn, and the few to look at again. With no
  // clipped layer every valid pixel is trusted: there is no lone pixel to resolve (pass 2), so the
  // 2 x 2 test is skipped. An uncovered pixel is zeroed here: no pass reads its R, G, B.
  const lone: number[] = []
  const bad: number[] = []
  for (let y = 0; y < h; y++)
    for (let x = 0; x < w; x++) {
      const q = y * w + x
      // The common case, a pixel inside a region: the same word as its left neighbor, already found
      // valid (so this one is), and as the two above it (a uniform 2 x 2 block: trusted).
      const v = u[q]!
      if (x > 0 && v === u[q - 1] && st[q - 1]! >= LONE && (!clipped || (y > 0 && v === u[q - w] && v === u[q - w - 1]))) {
        st[q] = TRUSTED
        continue
      }
      const i = q * 4
      if (px[i + 3] === 0) {
        st[q] = NONE
        px[i] = px[i + 1] = px[i + 2] = 0
        continue
      }
      if (!valid(i)) {
        st[q] = INVALID
        bad.push(q)
        continue
      }
      if (!clipped) {
        st[q] = TRUSTED
        continue
      }
      // Trusted: one of the four 2 x 2 blocks it is in holds only its ID. An anti-aliased edge is one pixel
      // wide and its mix changes along it, so a blend is never in one, even where a run of them along a
      // 45-degree or flat edge holds the same bytes.
      const c = u[q]! & RGB
      const l = x > 0 && eq(q - 1, c)
      const up = y > 0 && eq(q - w, c)
      if (l && up && eq(q - w - 1, c)) {
        st[q] = TRUSTED
        continue
      }
      const r = x + 1 < w && eq(q + 1, c)
      const dn = y + 1 < h && eq(q + w, c)
      if ((r && up && eq(q - w + 1, c)) || (l && dn && eq(q + w - 1, c)) || (r && dn && eq(q + w + 1, c))) st[q] = TRUSTED
      else {
        st[q] = LONE
        lone.push(q)
      }
    }
  let fixed = 0
  // Pass 2: lone pixels that are blends, from trusted neighbors (never changed). Only next to a clipped
  // layer: everything else is drawn crisp, so a lone pixel there is a shape exactly as drawn.
  for (const q of lone) {
    const x = q % w
    const y = (q - x) / w
    const i = q * 4
    let best = -1
    for (let a = 0; a < NEIGHBORS.length && best < 0; a++) {
      const ax = x + NEIGHBORS[a]![0]
      const ay = y + NEIGHBORS[a]![1]
      if (ax < 0 || ay < 0 || ax >= w || ay >= h || st[ay * w + ax] !== TRUSTED) continue
      const ia = (ay * w + ax) * 4
      for (let b = a + 1; b < NEIGHBORS.length; b++) {
        const bx = x + NEIGHBORS[b]![0]
        const by = y + NEIGHBORS[b]![1]
        if (bx < 0 || by < 0 || bx >= w || by >= h || st[by * w + bx] !== TRUSTED) continue
        const ib = (by * w + bx) * 4
        // Two IDs of one layer that differ in depth (two ridge bands, two terrain3d depths) are left to
        // be: a pixel between them is that layer's own gradient or a thin band, never another layer.
        if (px[ia] === px[ib] && px[ia + 1] !== px[ib + 1]) continue
        // Only a clip path's edge is anti-aliased: one of the two must be a clipped layer's.
        if (!clip[px[ia]!] && !clip[px[ib]!]) continue
        const t = blendOf(px, i, ia, ib)
        if (t >= 0) {
          best = t < 0.5 ? ia : ib
          break
        }
      }
    }
    if (best < 0) continue
    px[i] = px[best]!
    px[i + 1] = px[best + 1]!
    px[i + 2] = px[best + 2]!
    px[i + 3] = 255
    fixed++
  }
  // Pass 3: invalid pixels, from trusted neighbors, else lone valid ones (pass 2 may have changed a lone
  // one, but only to a trusted neighbor's ID: valid either way).
  for (const q of bad) {
    const x = q % w
    const y = (q - x) / w
    const i = q * 4
    let best = -1
    let bestD = Infinity
    let bestTrusted = false
    for (const [dx, dy] of NEIGHBORS) {
      const nx = x + dx
      const ny = y + dy
      if (nx < 0 || ny < 0 || nx >= w || ny >= h) continue
      const s = st[ny * w + nx]
      if (s !== TRUSTED && s !== LONE) continue
      const trusted = s === TRUSTED
      if (bestTrusted && !trusted) continue
      const j = (ny * w + nx) * 4
      const d = Math.abs(px[j]! - px[i]!) + Math.abs(px[j + 1]! - px[i + 1]!) + Math.abs(px[j + 2]! - px[i + 2]!)
      if (d < bestD || (trusted && !bestTrusted)) {
        bestD = d
        best = j
        bestTrusted = trusted
      }
    }
    fixed++
    if (best < 0) {
      px[i] = px[i + 1] = px[i + 2] = px[i + 3] = 0
    } else {
      px[i] = px[best]!
      px[i + 1] = px[best + 1]!
      px[i + 2] = px[best + 2]!
      px[i + 3] = 255
    }
  }
  return fixed
}

/** An ID's hue, degrees: neighbors in the stack far apart on the wheel. */
const hueOf = (r: number) => (r * 137.508) % 360

function hsl(h: number, s: number, l: number): [number, number, number] {
  const k = (n: number) => (n + h / 30) % 12
  const a = s * Math.min(l, 1 - l)
  const ch = (n: number) => Math.round(255 * (l - a * Math.max(-1, Math.min(k(n) - 3, 9 - k(n), 1))))
  return [ch(0), ch(8), ch(4)]
}

/**
 * A false-color view of a resolved ID raster, for people and agents
 * designing a styled scene: a hue per layer, lighter where nearer (G),
 * alternate sub-indices a shade apart, a dark line where the layer or the
 * sub-index changes, and a dark checker where no solid layer is. Returns
 * a new RGBA array (w x h).
 */
export function idView(px: Uint8Array | Uint8ClampedArray, w: number, h: number): Uint8ClampedArray {
  const out = new Uint8ClampedArray(w * h * 4)
  const key = (i: number) => (px[i + 3] === 0 ? -1 : px[i]! * 256 + px[i + 2]!)
  const cache = new Map<number, [number, number, number]>()
  for (let y = 0; y < h; y++)
    for (let x = 0; x < w; x++) {
      const i = (y * w + x) * 4
      let c: [number, number, number]
      if (px[i + 3] === 0) {
        const v = ((x >> 3) + (y >> 3)) & 1 ? 34 : 24
        c = [v, v, v]
      } else {
        const r = px[i]!
        const g = px[i + 1]!
        const b = px[i + 2]!
        const ck = (r << 16) | (g << 8) | (b & 1)
        let hit = cache.get(ck)
        if (!hit) {
          hit = hsl(hueOf(r), 0.62, 0.3 + 0.45 * (g / 255) + (b & 1 ? 0.07 : 0))
          if (cache.size < 65536) cache.set(ck, hit)
        }
        c = hit
      }
      const k = key(i)
      const edge = (x + 1 < w && key(i + 4) !== k) || (y + 1 < h && key(i + w * 4) !== k)
      const dim = edge ? 0.35 : 1
      out[i] = c[0] * dim
      out[i + 1] = c[1] * dim
      out[i + 2] = c[2] * dim
      out[i + 3] = 255
    }
  return out
}
