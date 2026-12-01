// The G-buffer: the scene's structure map, one RGBA8 pixel per output
// pixel, drawn from the ID-mode SVG (idmap.ts):
//
// - R: the layer's index in the spec + 1 (0: no solid layer there);
// - G: pseudo-depth, 0 far .. 255 near (the sky 0; each other solid layer
//   a step of the stack, a banded layer one step per band; terrain3d its
//   true view depth inside its step);
// - B: the sub-index inside the layer (a ridge band, a tree, a window);
// - A: coverage (255 where a solid layer is drawn, 0 where none is).
//
// The ID raster is drawn without anti-aliasing, so nearly every covered
// pixel holds an exact ID; Chromium still anti-aliases a clip path's edge
// (an emblem's highlight). resolveIds checks every pixel against the IDs the
// scene can hold and replaces one that is not (a blend) with its nearest
// valid neighbor, so a stage never sees an ID that is not in the scene. Also here: a stage's layer scope as the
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
function idTable(ids: readonly IdEntry[]): { subs: Uint16Array; gLo: Uint8Array; gHi: Uint8Array } {
  const subs = new Uint16Array(256)
  const gLo = new Uint8Array(256)
  const gHi = new Uint8Array(256)
  for (const e of ids)
    if (e.r >= 1 && e.r <= MAX_IDS) {
      subs[e.r] = Math.max(1, Math.min(256, e.subs))
      gLo[e.r] = Math.min(e.depth[0], e.depth[1])
      gHi[e.r] = Math.max(e.depth[0], e.depth[1])
    }
  return { subs, gLo, gHi }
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
 * Check every pixel of an ID raster (RGBA, w x h, rows top-down) against
 * the IDs the scene holds, in place:
 *
 * - no coverage (A 0): all four channels 0;
 * - a valid ID (R in `ids`, B under its sub count, G in its depth span): kept as is;
 * - anything else (a blend of two IDs at an edge, an ID the scene does not
 *   hold): the valid neighbor (8-connected, read before any change) whose
 *   R, G, B are nearest (sum of absolute differences; ties in a fixed
 *   order), with full coverage; with no valid neighbor, no coverage.
 *
 * Returns how many pixels it replaced. Deterministic: a pixel's result
 * depends only on the raster as drawn.
 */
export function resolveIds(px: Uint8Array | Uint8ClampedArray, w: number, h: number, ids: readonly IdEntry[]): number {
  const { subs, gLo, gHi } = idTable(ids)
  // An ID of the scene, its sub-index under the layer's count and its depth in the layer's span:
  // a blend of two IDs (an edge a browser anti-aliased after all, such as a clip path's) fails one of them.
  const valid = (i: number) => {
    const r = px[i]!
    const g = px[i + 1]!
    return px[i + 3]! > 0 && subs[r]! > px[i + 2]! && g >= gLo[r]! && g <= gHi[r]!
  }
  let fixed = 0
  for (let y = 0; y < h; y++)
    for (let x = 0; x < w; x++) {
      const i = (y * w + x) * 4
      if (px[i + 3] === 0) {
        px[i] = px[i + 1] = px[i + 2] = 0
        continue
      }
      if (valid(i)) continue
      let best = -1
      let bestD = Infinity
      for (const [dx, dy] of NEIGHBORS) {
        const nx = x + dx
        const ny = y + dy
        if (nx < 0 || ny < 0 || nx >= w || ny >= h) continue
        const j = (ny * w + nx) * 4
        // A neighbor read here is valid, so it was never changed: the scan order does not matter.
        if (!valid(j)) continue
        const d = Math.abs(px[j]! - px[i]!) + Math.abs(px[j + 1]! - px[i + 1]!) + Math.abs(px[j + 2]! - px[i + 2]!)
        if (d < bestD) {
          bestD = d
          best = j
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
