// The header-first notification card (gap:notify-header-card), after
// Hokum's default template (github.com/anomalyco/hokum, MIT): geometry,
// derived colors and the per-app accent. Pure, so tests pin the numbers;
// NotifyStack draws from it. Every color is resolved against the opaque
// card fill once, the way scootui would at look load (no per-pixel alpha).

import { contrastRatio, mix as mix255, oklchToHex } from "./color"

/** scootui's Color::mix with `t` as a fraction 0..1 of `toward`. */
const mix = (a: string, toward: string, t: number) => mix255(a, toward, t * 255)

/** Card geometry in logical px (spec §10). */
export const HEADER_CARD = {
  width: 400,
  radius: 20,
  padding: 16,
  rowGap: 8,
  spacing: 12,
  header: 20,
  icon: 20,
  iconRadius: 6,
  close: 22,
  closeGlyph: 14,
  image: 44,
  imageRadius: 8,
  title: { size: 13, line: 20 },
  meta: { size: 11, line: 16 },
  button: { height: 26, padX: 10, radius: 8, gap: 4, size: 12 },
  progress: { height: 6, radius: 3 },
  pill: { height: 28, padX: 12 },
  /** Enter: slide from the anchored side, fade, scale (spring 380 ms, bounce 0.12). */
  enter: { offset: 48, scale: 0.97, ms: 380, bounce: 0.12 },
} as const

/** FNV-1a (32-bit) of a string's UTF-16 code units, as Hokum hashes the app name. */
export function fnv1a(text: string): number {
  let h = 0x811c9dc5
  for (let i = 0; i < text.length; i++) {
    h ^= text.charCodeAt(i)
    h = Math.imul(h, 0x01000193) >>> 0
  }
  return h >>> 0
}

/** A stable color per sender: oklch(0.64, 0.13, fnv1a(app) % 360). */
export function appAccent(app: string): string {
  return oklchToHex({ l: 0.64, c: 0.13, h: fnv1a(app) % 360 })
}

/**
 * Darken an accent until white text on it reaches 4.5:1 (Hokum's
 * `accent-deep`), for the letter badge.
 */
export function deepAccent(accent: string): string {
  let c = accent
  for (let i = 0; i < 40 && contrastRatio("#ffffff", c) < 4.5; i++) c = mix(c, "#000000", 0.06)
  return c
}

/** The card's derived roles, as opaque colors over `fill`. */
export interface CardColors {
  fill: string
  fg: string
  muted: string
  /** About 3:1 on the fill: time stamps and the close glyph. */
  faint: string
  /** fg@8 %: the hairline ring and the first button's fill. */
  hairline: string
  /** fg@16 %: the progress track. */
  track: string
}

export function cardColors(fill: string, fg: string, dim: string): CardColors {
  // faint: halfway from dim to the fill, then back toward dim until 3:1.
  let faint = mix(dim, fill, 0.45)
  for (let i = 0; i < 20 && contrastRatio(faint, fill) < 3; i++) faint = mix(faint, dim, 0.15)
  return {
    fill,
    fg,
    muted: dim,
    faint,
    hairline: mix(fill, fg, 0.08),
    track: mix(fill, fg, 0.16),
  }
}
