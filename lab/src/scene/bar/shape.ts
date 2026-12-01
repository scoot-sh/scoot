// The bar's shape and module chrome, as scootbar draws them
// (crates/scootbar/src/render/shape.rs; tests/bar-shape.test.ts reads that
// file to keep these numbers equal).

import type { BarChrome } from "../../tokens/desktop"

/** The least space between two chips, px (half a spacing step). */
export const CHIP_GAP = 4
/** How far a chip sits in from the bar's top and bottom, px (cut back to the text line). */
export const CHIP_INSET = 4
/** The space between sections inside one island, px (the one gap). */
export const SECTION_GAP = 12
/** The underline's thickness, px (crates/scootbar/src/modules/workspaces/pill.rs UNDERLINE). */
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
