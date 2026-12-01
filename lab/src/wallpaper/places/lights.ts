// Seeded window light: the lit and unlit windows of a group of buildings,
// shared by every "places" primitive that draws architecture (skyline now;
// town, rooftop and street next). A helper, not a layer.
//
// What it does, per building:
//   - one light color, hashed from the building, out of 1 to 3 resolved
//     colors (a scene passes palette roles such as glow, sun and star, so
//     the city re-themes with the look);
//   - a lit density hashed from the building, 10% to 50% at density 0.5
//     (scaled linearly by `density`, so 1 doubles it and 0 lights nothing),
//     unless the facade names its own;
//   - a two-level draw for runs, not noise: per floor a chance the floor is
//     "occupied", then per window inside it. `clusters` 0 makes every floor
//     occupied (windows scattered); 1 makes the per-window chance 1 (whole
//     floors lit together). The expected density is the same either way.
// Every decision is an integer hash of (seed, building, floor, column), so
// it never depends on the order buildings or windows are visited in.
//
// These are the rules of window light in every scoot wallpaper, and any
// other renderer of lit windows (a 3D city on the scene3d layer, a shader)
// follows them so the two read as one city: one color per building from
// palette roles; a hashed density of 10 to 50% at 0.5; the floor-then-window
// draw with the same `clusters` meaning; integer hashes of (seed, building,
// floor, column), never a float sine hash; a lit window brighter at its top
// than its sill; unlit windows a faint trace of the first light color.
//
// What it emits: all lit windows of one color as ONE <path> of
// `M x y h w v h h -w z` subpaths, filled by ONE linearGradient for that
// color (brighter at each window's top, darker toward its sill), and every
// unlit window as one more path at low opacity (a trace of light, never pure
// black). The gradient is in user space and repeats every floor, so it is
// one gradient for thousands of windows; that needs the windows of one call
// to share a floor grid (`Rows`): the same pitch and phase. A caller with
// several floor grids (skyline's depth bands) calls once per grid.
//
// Everything is in whole OUTPUT pixels (the bake's, not the 1920-wide design
// space): the caller draws the markup inside `pixelGroup`, so every window
// edge lands on a pixel and thousands of 2-4 px windows do not shimmer into
// gray. Windows are never smaller than 2 px.

import { mixOklab } from "../../tokens/color.ts"
import type { Ctx } from "../svg.ts"

/** Output px per design px, as the SVG document maps them (preserveAspectRatio slice). */
export function pixelScale(c: Ctx, frame: { w: number; h: number }): number {
  const s = Math.max(frame.w / c.W, frame.h / c.H)
  return Number.isFinite(s) && s > 0 ? s : 1
}

/** Wrap output-px markup so it draws in design space (one plain group: no offscreen layer). */
export function pixelGroup(s: number, body: string): string {
  return body ? `<g transform="scale(${1 / s})">${body}</g>` : ""
}

/** A 32-bit integer hash of four integers, as a fraction in [0, 1). */
export function hash4(a: number, b: number, c: number, d: number): number {
  let h = step(step(step(step(0x2545f491, a), b), c), d)
  h = Math.imul(h ^ (h >>> 16), 0x7feb352d)
  h ^= h >>> 15
  h = Math.imul(h, 0x846ca68b)
  h ^= h >>> 16
  return (h >>> 0) / 4294967296
}
function step(h: number, v: number): number {
  h = Math.imul(h ^ (v | 0), 0x9e3779b1)
  h ^= h >>> 15
  h = Math.imul(h, 0x85ebca6b)
  return h ^ (h >>> 13)
}

/**
 * A floor grid in output px: floor k's window spans from `base - k * pitch - h`
 * down to `base - k * pitch` (floor 0 sits on `base`).
 */
export interface Rows {
  base: number
  pitch: number
  h: number
}

/** One facade: a rect in output px and its window size; its windows are the grid's floors and the columns that fit. */
export interface Facade {
  /** The building: its color, density and every window are hashed from it (tiers of one tower share it). */
  id: number
  x0: number
  x1: number
  top: number
  bottom: number
  /** Window width and the gap between columns, output px. */
  winW: number
  gapX: number
  /** This building's lit density 0..1, instead of the one hashed from it (a landmark's stronger run). */
  density?: number
  /** This building's own `clusters`, overriding the options' (a landmark lit in whole floors). */
  clusters?: number
}

export interface LightOptions {
  seed: number
  /** Resolved light colors, 1 to 3. */
  colors: readonly string[]
  /** Overall density 0..1 (0.5: 10% to 50% of a building's windows). */
  density: number
  /** 0 scattered .. 1 whole floors lit together. */
  clusters: number
  /** Peak opacity of a lit window. */
  opacity: number
  /** The unlit windows' color and opacity, or null to draw none. */
  dim: { color: string; opacity: number } | null
  rows: Rows
}

export interface Lights {
  svg: string
  lit: number
  unlit: number
  /** Elements emitted (paths). */
  elements: number
}

/** Ids of the building-level hashes (negative: never a floor or column). */
const H_COLOR = -2
const H_DENSITY = -3
const H_FLOOR = -1

/** A building's lit density, 0..1. */
export function buildingDensity(seed: number, id: number, density: number): number {
  return Math.min(1, Math.max(0, (0.1 + 0.4 * hash4(seed, id, H_DENSITY, H_DENSITY)) * 2 * density))
}

/**
 * Draw the windows of `facades` on one floor grid. Returns the markup (in
 * output px, for pixelGroup) and the counts.
 */
export function litWindows(c: Ctx, facades: readonly Facade[], o: LightOptions): Lights {
  const n = Math.max(1, Math.min(3, o.colors.length))
  const lit: string[] = Array.from({ length: n }, () => "")
  let dim = ""
  let litCount = 0
  let unlit = 0
  const pitch = Math.max(3, Math.round(o.rows.pitch))
  const h = Math.max(2, Math.min(pitch - 1, Math.round(o.rows.h)))
  const base = Math.round(o.rows.base)
  for (const fa of facades) {
    const k = Math.max(0, Math.min(1, fa.clusters ?? o.clusters))
    const winW = Math.max(2, Math.round(fa.winW))
    const gapX = Math.max(1, Math.round(fa.gapX))
    const x0 = Math.round(fa.x0)
    const x1 = Math.round(fa.x1)
    const w = x1 - x0
    // Columns that fit with a gap at both edges.
    const cols = Math.floor((w - gapX) / (winW + gapX))
    if (cols < 1) continue
    const left = x0 + Math.floor((w - (cols * winW + (cols - 1) * gapX)) / 2)
    // Floors whose window lies inside the facade with a gap above and below.
    const gapY = pitch - h
    const kLo = Math.max(0, Math.ceil((base - fa.bottom + gapY) / pitch))
    const kHi = Math.floor((base - h - fa.top - gapY) / pitch)
    if (kHi < kLo) continue
    const d = fa.density !== undefined ? Math.min(1, Math.max(0, fa.density)) : buildingDensity(o.seed, fa.id, o.density)
    // Occupied floors: every floor at clusters 0, the density's share at 1.
    const q = d + (1 - d) * (1 - k)
    const p = q > 0 ? d / q : 0
    const ci = Math.min(n - 1, Math.floor(hash4(o.seed, fa.id, H_COLOR, H_COLOR) * n))
    let run = lit[ci]!
    for (let f = kLo; f <= kHi; f++) {
      const y = base - f * pitch - h
      const occupied = d > 0 && hash4(o.seed, fa.id, f, H_FLOOR) < q
      for (let col = 0; col < cols; col++) {
        const x = left + col * (winW + gapX)
        const rect = `M${x} ${y}h${winW}v${h}h-${winW}z`
        if (occupied && hash4(o.seed, fa.id, f, col) < p) {
          run += rect
          litCount++
        } else {
          if (o.dim) dim += rect
          unlit++
        }
      }
    }
    lit[ci] = run
  }
  let svg = ""
  let elements = 0
  if (o.dim && dim && o.dim.opacity > 0) {
    svg += `<path d="${dim}" fill="${o.dim.color}" fill-opacity="${o.dim.opacity}"/>`
    elements++
  }
  const top = (base - h) % pitch
  for (let i = 0; i < n; i++) {
    if (!lit[i]) continue
    const color = o.colors[i]!
    const id = windowGradient(c, color, o.opacity, top, pitch, h)
    svg += `<path d="${lit[i]}" fill="url(#${id})"/>`
    elements++
  }
  return { svg, lit: litCount, unlit, elements }
}

/**
 * One light color's window gradient: in user space (output px), repeating
 * every floor, brightest at a window's top (a touch whiter) and darker toward
 * its sill. Past the window (the gap below it) nothing is drawn.
 */
function windowGradient(c: Ctx, color: string, opacity: number, top: number, pitch: number, h: number): string {
  const id = c.uid("win")
  const sill = h / pitch
  const op = (v: number) => Number(v.toFixed(3))
  c.defs.push(
    `<linearGradient id="${id}" gradientUnits="userSpaceOnUse" spreadMethod="repeat" x1="0" y1="${top}" x2="0" y2="${top + pitch}">` +
      `<stop offset="0" stop-color="${mixOklab(color, "#ffffff", 0.22)}" stop-opacity="${op(opacity)}"/>` +
      `<stop offset="${Number(sill.toFixed(4))}" stop-color="${color}" stop-opacity="${op(opacity * 0.62)}"/>` +
      `<stop offset="1" stop-color="${color}" stop-opacity="${op(opacity * 0.62)}"/>` +
      `</linearGradient>`,
  )
  return id
}
