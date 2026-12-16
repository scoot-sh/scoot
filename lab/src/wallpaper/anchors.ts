// Named points a layer's position can resolve to (the `pos` param kind):
// the composition's focus, the horizon and the bar, the rule-of-thirds and
// golden-section points, the open area scoot's default layouts leave, and a
// mirror of the scene's subject across the canvas center (a counterweight).
// Pure: the renderer resolves positions with it, the validator's keep-clear
// rules (keepclear.ts) estimate where layers land with the same numbers.

import { defaultLayouts } from "../scene/visibility.ts"
import type { Composition } from "./svg.ts"

/** Every anchor name a position accepts, alone or as `{ at, d }`. */
export const ANCHORS = ["focus", "horizon", "bar", "open", "thirds.tl", "thirds.tr", "thirds.bl", "thirds.br", "golden.l", "golden.r"] as const
export type Anchor = (typeof ANCHORS)[number]

export const isAnchor = (v: unknown): v is Anchor => typeof v === "string" && (ANCHORS as readonly string[]).includes(v)

/**
 * One more anchor, taken only by params marked `sun` (a shader's sunX and
 * sunY; spec.ts): the scene's sun. render.ts resolves it (sunLayer) and
 * passes the point to resolvePos. It is not in ANCHORS, so no other layer
 * can name it, and a sun layer's own position never resolves through it.
 */
export const SUN_ANCHOR = "sun"
export const SUN_ANCHOR_HELP = "the scene's first sun, crescent or sun emblem layer, at that layer's own position (else where a default sun stands: the focus, 12% of the height above the horizon)"

/** What each anchor is, for the catalog an agent reads. */
export const ANCHOR_HELP: Record<Anchor, string> = {
  focus: "the middle of the third the scene's composition names (right unless composition says left or center); y: 0.2 of the height above the horizon, and at least 120 px below the bar",
  horizon: "the horizon line (x: the canvas center)",
  bar: "the bottom of the bar band (x: the canvas center)",
  open: "the center of the widest area scoot's default layouts leave uncovered (an empty workspace and one window at the default 1/2 width: right of that window); y: the middle of the height below the bar. It follows the output's aspect and the bar, so it is the same place relative to the first window on a 16:10 laptop and an ultrawide",
  "thirds.tl": "the upper-left rule-of-thirds point (1/3 across, 1/3 down)",
  "thirds.tr": "the upper-right rule-of-thirds point (2/3 across, 1/3 down)",
  "thirds.bl": "the lower-left rule-of-thirds point (1/3 across, 2/3 down)",
  "thirds.br": "the lower-right rule-of-thirds point (2/3 across, 2/3 down)",
  "golden.l": "the upper-left golden-section point (0.382 across, 0.382 down)",
  "golden.r": "the upper-right golden-section point (0.618 across, 0.382 down)",
}

/** The golden section's smaller part, 1 - 1/phi. */
const GOLDEN = (3 - Math.sqrt(5)) / 2

/**
 * scoot's default layout config (defaultDesktop().layout; tests keep the two
 * equal): kept here so the wallpaper modules stay free of the token parser.
 */
export const DEFAULT_LAYOUT = { gap: 12, columnWidths: [1 / 3, 1 / 2, 2 / 3], defaultColumn: 1 } as const

/**
 * The `open` anchor in output px: the center of the widest vertical band
 * that no default layout which leaves wallpaper showing covers (the empty
 * workspace and the one-window layout; two columns fill the width, so
 * nothing composes around them), between the bar band and the bottom edge.
 * The default layouts are full-height columns, so the open areas are the
 * x spans between them. Ties go to the rightmost band (the side scoot's
 * columns leave open). Deterministic for an output size and bar.
 */
export function openPoint(g: { w: number; h: number; barBottom: number }): { x: number; y: number } {
  const key = `${g.w}x${g.h}:${g.barBottom}`
  if (lastOpen?.key !== key) lastOpen = { key, at: computeOpen(g) }
  return { ...lastOpen.at }
}

/** The last output's open point: every validation and render asks for the same few outputs. */
let lastOpen: { key: string; at: { x: number; y: number } } | null = null

function computeOpen(g: { w: number; h: number; barBottom: number }): { x: number; y: number } {
  const w = Number.isFinite(g.w) && g.w > 0 ? g.w : 1
  const h = Number.isFinite(g.h) && g.h > 0 ? g.h : 1
  const bar = Number.isFinite(g.barBottom) ? Math.min(h, Math.max(0, g.barBottom)) : 0
  const covered: [number, number][] = []
  for (const l of defaultLayouts({ w, h }, bar > 0 ? { edge: "top", exclusive: bar } : null, DEFAULT_LAYOUT))
    if (!l.fills) for (const r of l.windows) covered.push([Math.max(0, r.x), Math.min(w, r.x + r.w)])
  covered.sort((a, b) => a[0] - b[0])
  let best: [number, number] = [0, w]
  let bestW = -1
  let x = 0
  const consider = (x0: number, x1: number) => {
    // `>=`: a later (further right) band wins a tie.
    if (x1 - x0 >= bestW) {
      bestW = x1 - x0
      best = [x0, x1]
    }
  }
  for (const [a, b] of covered) {
    if (a > x) consider(x, a)
    x = Math.max(x, b)
  }
  if (x < w) consider(x, w)
  // Every column covered (cannot happen with the defaults): the canvas center.
  if (bestW <= 0) best = [0, w]
  return { x: (best[0] + best[1]) / 2, y: (bar + h) / 2 }
}

/** An anchor's point in design space. */
export function anchorPoint(a: Anchor, comp: Composition): { x: number; y: number } {
  const { W, H } = comp
  switch (a) {
    case "focus":
      return comp.focus
    case "horizon":
      return { x: W / 2, y: comp.horizon }
    case "bar":
      return { x: W / 2, y: comp.barBottom }
    case "open":
      return comp.free
    case "thirds.tl":
      return { x: W / 3, y: H / 3 }
    case "thirds.tr":
      return { x: (2 * W) / 3, y: H / 3 }
    case "thirds.bl":
      return { x: W / 3, y: (2 * H) / 3 }
    case "thirds.br":
      return { x: (2 * W) / 3, y: (2 * H) / 3 }
    case "golden.l":
      return { x: W * GOLDEN, y: H * GOLDEN }
    case "golden.r":
      return { x: W * (1 - GOLDEN), y: H * GOLDEN }
  }
}

/** The counterweight position: `{ mirror: "subject", scale }`. */
export interface MirrorPos {
  mirror: "subject"
  /** How far from the center, as a share of the subject's distance from it (1 = the exact mirror). Default 1. */
  scale?: number
}

/** A point a scene3d layer exports: prop:<id>, prop:<id>.<anchor>, set:window, set:window.tl, set:window.br. */
export type NamedAnchor = `prop:${string}` | `set:${string}`
export const NAMED = /^(prop:[a-z][a-z0-9-]{0,23}(\.[a-z][a-z0-9-]{0,23})?|set:window(\.(tl|br))?)$/
export const isNamed = (v: unknown): v is NamedAnchor => typeof v === "string" && NAMED.test(v)

/** A position: a fraction of the canvas, an anchor (or an exported point), either plus an offset, or the subject's mirror. */
export type Pos = number | Anchor | NamedAnchor | { at: Anchor | NamedAnchor; d: number } | MirrorPos

export const MIRROR_SCALE = { min: 0, max: 1, default: 1 } as const

/**
 * A position on one axis, in design px. `subject` is the point the scene's
 * subject sits at (keepclear.ts subjectPoint), for a mirrored position;
 * without one a mirror resolves to the canvas center. `named` holds the
 * points the scene's scene3d layers export (prop:<id>, set:window), in
 * design px; a name it lacks resolves to the canvas center. `sun` is the
 * sun anchor's point (render.ts sunLayer); without one it resolves to the
 * canvas center. Anything malformed (the validator refuses it first)
 * resolves to the canvas center rather than NaN.
 */
export function resolvePos(v: unknown, axis: "x" | "y", comp: Composition, subject: { x: number; y: number } | null = null, named?: ReadonlyMap<string, [number, number]>, sun: { x: number; y: number } | null = null): number {
  const span = axis === "x" ? comp.W : comp.H
  const exported = (n: NamedAnchor) => named?.get(n)?.[axis === "x" ? 0 : 1] ?? span / 2
  if (typeof v === "number") return Number.isFinite(v) ? v * span : span / 2
  if (isAnchor(v)) return anchorPoint(v, comp)[axis]
  if (isNamed(v)) return exported(v)
  // The sun anchor (SUN_ANCHOR): without its point (a caller that has none), the canvas center.
  if (v === SUN_ANCHOR) return sun ? sun[axis] : span / 2
  if (v && typeof v === "object") {
    const o = v as { at?: unknown; d?: unknown; mirror?: unknown; scale?: unknown }
    const d = (typeof o.d === "number" && Number.isFinite(o.d) ? o.d : 0) * span
    if (isAnchor(o.at)) return anchorPoint(o.at, comp)[axis] + d
    if (isNamed(o.at)) return exported(o.at) + d
    if (o.at === SUN_ANCHOR) return (sun ? sun[axis] : span / 2) + d
    if (o.mirror === "subject") {
      const c = span / 2
      if (!subject) return c
      const s = typeof o.scale === "number" && Number.isFinite(o.scale) ? o.scale : MIRROR_SCALE.default
      return c - s * (subject[axis] - c)
    }
  }
  return span / 2
}
