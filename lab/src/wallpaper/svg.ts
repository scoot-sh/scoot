// The wallpaper generator's foundation: a seeded PRNG, 1D value noise, the
// drawing context every primitive writes into, and number formatting.
//
// Pure and DOM-free: the lab imports it to draw wallpapers client-side as
// SVG, and the engine's check scripts (scripts/gl-determinism.cjs and the
// *-check.cjs) import the same files under Node (which strips the types).
// Relative imports in
// src/wallpaper/ carry the `.ts` extension for that reason.

/** mulberry32: a small seeded PRNG, so a wallpaper is the same every run. */
export function rng(seed: number): () => number {
  let a = seed >>> 0
  return () => {
    a = (a + 0x6d2b79f5) >>> 0
    let t = a
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

/** Seeded 1D value noise with smoothstep interpolation, in -1..1. */
export function noise1(seed: number): (x: number) => number {
  const r = rng(seed)
  const n = 256
  const v = Array.from({ length: n }, () => r() * 2 - 1)
  return (x: number) => {
    const i = Math.floor(x)
    const t = x - i
    const s = t * t * (3 - 2 * t)
    const a = v[((i % n) + n) % n]!
    const b = v[(((i + 1) % n) + n) % n]!
    return a + (b - a) * s
  }
}

/** Fractal 1D noise: `octaves` of value noise, each twice the frequency and `gain` the amplitude. */
export function fbm1(seed: number, octaves = 4, gain = 0.5): (x: number) => number {
  const layers = Array.from({ length: octaves }, (_, i) => noise1(seed * 31 + i * 977))
  let norm = 0
  for (let i = 0, a = 1; i < octaves; i++, a *= gain) norm += a
  return (x: number) => {
    let sum = 0
    for (let i = 0, a = 1, f = 1; i < octaves; i++, a *= gain, f *= 2) sum += layers[i]!(x * f) * a
    return sum / norm
  }
}

/** One decimal place: enough for 4K, short enough to keep the SVG small. */
export const f = (n: number) => Number(n.toFixed(1))

export type Pt = [number, number]
export const pts = (p: readonly Pt[]) => p.map(([x, y]) => `${f(x)},${f(y)}`).join(" ")

/**
 * Where a scene composes its subject, in design space (the SVG's viewBox:
 * 1920 wide, height by aspect). Scenes put their subject at `focus` and keep
 * everything above `barBottom` calm.
 */
export interface Composition {
  W: number
  H: number
  /** Bottom of the bar's band (0 when there is no top bar). */
  barBottom: number
  /** The third of the canvas the scene's composition names (render.ts focusSpan). */
  open: { x0: number; x1: number }
  /** Where the subject goes. */
  focus: { x: number; y: number }
  /** Where land meets sky. */
  horizon: number
  /** The `open` anchor: the center of the widest area scoot's default layouts leave uncovered (anchors.ts openPoint). */
  free: { x: number; y: number }
  /** The scene's `outputs.fit` when "horizontal": a terrain3d layer keeps the 16:9 frame's horizontal field of view. */
  fit?: "horizontal"
}

/** The drawing context: size, composition, seeded randomness and a defs list with unique ids. */
export interface Ctx extends Composition {
  rand: () => number
  /** Random in [a, b). */
  between: (a: number, b: number) => number
  defs: string[]
  uid: (prefix: string) => string
}

export function makeCtx(comp: Composition, seed: number): Ctx {
  const rand = rng(seed)
  let n = 0
  return {
    ...comp,
    rand,
    between: (a, b) => a + (b - a) * rand(),
    defs: [],
    uid: (p) => `${p}${++n}`,
  }
}

/** A Gaussian blur filter in user space wide enough never to clip; returns its id. */
export function blurFilter(c: Ctx, std: number): string {
  const id = c.uid("b")
  c.defs.push(
    `<filter id="${id}" filterUnits="userSpaceOnUse" x="${-c.W}" y="${-c.H}" width="${3 * c.W}" height="${3 * c.H}"><feGaussianBlur stdDeviation="${std}"/></filter>`,
  )
  return id
}

/** A vertical (or angled) linear gradient; stops as [offset, color, opacity?]. */
export function linear(c: Ctx, stops: readonly (readonly [number, string, number?])[], x2 = 0, y2 = 1): string {
  const id = c.uid("l")
  c.defs.push(
    `<linearGradient id="${id}" x1="0" y1="0" x2="${x2}" y2="${y2}">${stops
      .map(([o, col, op]) => `<stop offset="${o}" stop-color="${col}"${op !== undefined ? ` stop-opacity="${op}"` : ""}/>`)
      .join("")}</linearGradient>`,
  )
  return id
}

/** A radial gradient in object space; stops as [offset, color, opacity?]. */
export function radial(c: Ctx, stops: readonly (readonly [number, string, number?])[]): string {
  const id = c.uid("r")
  c.defs.push(
    `<radialGradient id="${id}">${stops
      .map(([o, col, op]) => `<stop offset="${o}" stop-color="${col}"${op !== undefined ? ` stop-opacity="${op}"` : ""}/>`)
      .join("")}</radialGradient>`,
  )
  return id
}

/** Wrap a body in the SVG document at `w`×`h` pixels over the design-space viewBox. */
export function document(c: Ctx, body: string, w: number, h: number): string {
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${w}" height="${h}" viewBox="0 0 ${c.W} ${f(c.H)}" preserveAspectRatio="xMidYMid slice"><defs>${c.defs.join("")}</defs>${body}</svg>`
}
