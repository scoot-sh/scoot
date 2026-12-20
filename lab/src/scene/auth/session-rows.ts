// How many sessions the open session popup shows when it opens upward: as
// many as fit between the chip and the screen's top inset, the rest
// scrolled. The twin of scootui's SessionPickerPainter::popup_rows_within
// (crates/scootui/src/entry/session_picker_paint.rs).

import { PAD_COMPACT } from "../../tokens/surface"

/** A popup row's height and the gap between rows, px. */
export const SESSION_ROW = 32
export const SESSION_ROW_GAP = 2
/** The gap between the chip and the popup, px. */
export const SESSION_POPUP_GAP = 8
/** How far the popup's shadow (0 8px 24px) reaches above it, px. */
export const SESSION_SHADOW_TOP = 24 - 8

/**
 * The rows an open popup shows with `space` px between the chip and the
 * edge it opens toward: its gap, pads and shadow taken out first. At least
 * one. `px` scales a logical size, as the auth theme's does.
 */
export function popupRowsWithin(space: number, px: (n: number) => number = (n) => n): number {
  const fixed = px(SESSION_POPUP_GAP) + 2 * px(PAD_COMPACT) + px(SESSION_SHADOW_TOP)
  const gap = px(SESSION_ROW_GAP)
  return Math.max(1, Math.floor((Math.max(0, space - fixed) + gap) / (px(SESSION_ROW) + gap)))
}

/**
 * The open popup's height cap for `count` sessions when `fit` rows fit:
 * none when they all fit, else the height of `fit` rows and their pads,
 * scrolled. `pad` is the popup's own (PAD_COMPACT, scaled).
 */
export function popupCap(count: number, fit: number, pad: number, px: (n: number) => number = (n) => n): { maxHeight?: string; overflowY?: "auto" } {
  const shown = Math.min(count, fit)
  if (shown >= count) return {}
  return { maxHeight: `${2 * pad + shown * px(SESSION_ROW) + (shown - 1) * px(SESSION_ROW_GAP)}px`, overflowY: "auto" }
}
