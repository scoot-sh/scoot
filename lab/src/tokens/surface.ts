// The surface language every floating surface shares (bar popups, the
// notification cards and center, the launcher, later the pickers and
// toasts): the twin of crates/scootui/src/surface.rs. tests/surface.test.ts
// reads the Rust file to keep the numbers equal.

import { mix as mix255 } from "./color"

/** The desktop's one gap, logical px: between and around windows, under the bar, the bar's inset and the card stack's (scoot-core's default layout gap). */
export const GAP = 12
/** The spacing step, logical px. */
export const STEP = 8
/** A floating surface's content pad: two steps (cards, center). */
export const PAD = 2 * STEP
/** A compact surface's content pad: one step (bar popups, dmenu). */
export const PAD_COMPACT = STEP
/** A surface's corner radius when the look names none. */
export const RADIUS = 8
/** A row's or focus fill's radius inside a surface. */
export const ROW_RADIUS = 8
/** How far a row's fill reaches past its content on each side. */
export const ROW_INSET = 6
/** A button's corner radius. */
export const CONTROL_RADIUS = 7
/** The app's color washed across a surface's left, out of 255. */
export const WASH_ALPHA = 56
/** How far across the wash reaches, percent of the width. */
export const WASH_REACH_PCT = 58

/** How far the wash reaches into a surface `width` wide (surface.rs wash_reach). */
export const washReach = (width: number) => Math.floor((width * WASH_REACH_PCT) / 100)

/** The wash's strength `x` px into a surface `width` wide (surface.rs wash_at). */
export function washAt(x: number, width: number): number {
  const reach = Math.max(1, washReach(width))
  return Math.floor((WASH_ALPHA * Math.max(0, reach - x)) / reach)
}

/** The inner radius of a shape `inset` px inside one rounded by `outer`. */
export const innerRadiusOf = (outer: number, inset: number) => Math.max(0, outer - inset)

/** A surface under the pointer: half the ladder's hover step of `ink` over `fill` (surface.rs lift). */
export const lift = (fill: string, ink: string, hover = 20) => mix255(fill, ink, Math.floor(hover / 2))

/** The frosted backdrop's default when a look turns it on without numbers (scootui surface.rs FROSTED): blur px (the Gaussian's deviation), and the fill's alpha over it out of 255. */
export const FROSTED = { blur: 30, tint: 204 } as const
