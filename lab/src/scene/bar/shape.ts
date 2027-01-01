// The bar's shape and module chrome, as scootbar draws them
// (src/scootbar/chrome.blood; tests/bar-shape.test.ts reads that
// file to keep these numbers equal).

import type { BarChrome } from "../../tokens/desktop"

/** The least space between two chips, px (half a spacing step). */
export const CHIP_GAP = 4
/** How far a chip sits in from the bar's top and bottom, px (cut back to the text line). */
export const CHIP_INSET = 4
/** The space between sections inside one island, px (the one gap). */
export const SECTION_GAP = 12
/** The underline's thickness, px (src/scootbar/painter.blood). */
export const UNDERLINE = 2

/** scootui StateColors: the ladder's hover, selected and hairline steps, out of 255. */
export const LADDER = { hover: 20, selected: 46, hairline: 26 } as const

/** shape::spacing: the configured spacing, widened to what the chrome needs to stay visible. */
export function chromeSpacing(spacing: number, separator: number, chrome: BarChrome): number {
  if (chrome === "chips") return Math.max(spacing, CHIP_GAP)
  if (chrome === "separators") return Math.max(spacing, Math.max(separator, 1))
  return spacing
}

/** shape::separator_line: the line's width, and whether it is the hairline (else `dim`). */
export function separatorLine(separator: number, chrome: BarChrome): { width: number; hairline: boolean } {
  if (chrome === "separators") return { width: Math.max(separator, 1), hairline: true }
  if (chrome === "chips") return { width: 0, hairline: false }
  return { width: separator, hairline: false }
}

/** shape::chip_rows: the chip's inset from the bar's top and bottom, never shorter than the line. */
export function chipInset(height: number, line: number): number {
  return Math.min(CHIP_INSET, Math.floor(Math.max(0, height - line) / 2))
}

/**
 * The bell badge's cutout, as scootbar cuts it (modules/bell.rs): a ring
 * around the badge, `max(1, height / 8)` wide, through which whatever is
 * under the badge shows (the bar's fill, a chip), never an opaque ring.
 * The lab masks that hole out of the bell icon. The badge is the `.badge`
 * pill (0.72 of the bar's em, 1.02 em tall, 0.2 em padding, digits about
 * 0.6 em each, its left edge at 52 % of the icon and its top 22 % above
 * it); the hole is the ellipse through the ring's outer edge, which is
 * the native round ring for one digit (see LAB_APPROXIMATIONS
 * `bell-badge-cutout` for two).
 */
export function badgeHole(barFontSize: number, iconSize: number, label: string): { cx: number; cy: number; rx: number; ry: number; ring: number } {
  const em = 0.72 * barFontSize
  const height = 1.02 * em
  const width = Math.max(0.62 * em, 0.6 * em * Math.max(1, label.length)) + 0.4 * em
  const ring = Math.max(1, height / 8)
  return { cx: 0.52 * iconSize + width / 2, cy: -0.22 * iconSize + height / 2, rx: width / 2 + ring, ry: height / 2 + ring, ring }
}

/** The CSS mask that cuts `badgeHole` out of the icon under it. */
export function badgeMask(hole: ReturnType<typeof badgeHole>): string {
  const f = (v: number) => `${Math.round(v * 100) / 100}px`
  return `radial-gradient(ellipse ${f(hole.rx)} ${f(hole.ry)} at ${f(hole.cx)} ${f(hole.cy)}, transparent 99%, #000 100%)`
}

/** What `pillSpan` needs of the workspaces row, px: numbers of one advance, `gap` spaces between two. */
export interface PillRow {
  /** One number's advance, and one space's. */
  digit: number
  space: number
  gap: number
  count: number
  /** The module's padding, and its width with all in it. */
  pad: number
  width: number
  /** The pill's height, which a circle or square is at least as wide as. */
  tall: number
  wide: boolean
}

/**
 * src/scootbar/pill.blood Row.pill: the active pill's left and right edge
 * from the module's left. Half the padding past its number each side, or
 * the height for a circle or square, if there is room: a quarter of a
 * space, at least 1 px, stays clear before the next number.
 */
export function pillSpan(r: PillRow, active: number): { lo: number; hi: number } {
  const step = r.digit + r.gap * r.space
  const at = { lo: r.pad + active * step, hi: r.pad + active * step + r.digit }
  const clear = Math.max(Math.floor(r.space / 4), 1)
  const left = Math.min(active > 0 ? at.lo - r.gap * r.space + clear : 0, at.lo)
  const right = Math.max(active + 1 < r.count ? Math.min(at.hi + r.gap * r.space - clear, r.width) : r.width, at.hi)
  const half = Math.floor(r.pad / 2)
  const lo = Math.max(at.lo - half, left)
  const hi = Math.min(at.hi + half, right)
  const want = Math.min(r.tall, right - left)
  if (!r.wide || want <= hi - lo) return { lo, hi }
  const from = Math.max(left, Math.min((at.lo + at.hi) / 2 - want / 2, right - want))
  return { lo: from, hi: from + want }
}
