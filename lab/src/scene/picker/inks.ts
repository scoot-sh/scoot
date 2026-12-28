// The picker's fill and quiet ink, measured: the twin of
// crates/scootlaunch/src/looks/inks.rs. The tint is FROSTED's, raised to the
// least opacity at which the foreground and dim read at 4.5:1 over any
// wallpaper, the foreground on a focused column's lift too (or the foreground
// alone when no opacity gets dim there); the quiet ink is dim, stepped toward the foreground until it reads on every
// ground the picker puts it on.

import { contrastRatio, mix } from "../../tokens/color"
import { FROSTED } from "../../tokens/surface"
import { worstOverAnyWallpaper } from "../../tokens/wallpaper-contrast"

export const FIELD_MIX = 24
export const SEL_MIX = 40
export const LIFT_ALPHA = 18
export const HAIRLINE_ALPHA = 26
export const BAR = 4.5
const QUIET_STEP = 8

export interface PickerInks {
  /** The surface's alpha over the backdrop, out of 255. */
  tint: number
  field: string
  sel: string
  quiet: string
}

export function pickerInks(p: { surface: string; foreground: string; dim: string }): PickerInks {
  const lifted = (ink: string, ground: string) => contrastRatio(ink, mix(ground, p.foreground, LIFT_ALPHA))
  const wordsRead = (tint: number) => {
    const [worst, ground] = worstOverAnyWallpaper(p.foreground, p.surface, tint / 255)
    return worst >= BAR && lifted(p.foreground, ground) >= BAR
  }
  const dimReads = (tint: number) => worstOverAnyWallpaper(p.dim, p.surface, tint / 255)[0] >= BAR
  const tints = Array.from({ length: 256 }, (_, t) => t)
  const floor = tints.find((t) => wordsRead(t) && dimReads(t)) ?? tints.find(wordsRead) ?? 255
  const tint = Math.max(FROSTED.tint, floor)
  const field = mix(p.surface, p.foreground, FIELD_MIX)
  const sel = mix(p.surface, p.foreground, SEL_MIX)
  const reads = (ink: string) => {
    const [worst, ground] = worstOverAnyWallpaper(ink, p.surface, tint / 255)
    return worst >= BAR && contrastRatio(ink, field) >= BAR && lifted(ink, ground) >= BAR
  }
  let quiet = p.dim
  let step = 0
  while (!reads(quiet) && step <= 255) {
    step += QUIET_STEP
    quiet = mix(p.dim, p.foreground, Math.min(255, step))
  }
  return { tint, field, sel, quiet }
}
