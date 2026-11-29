// Notification cards. The first half is the research reference: Hokum's
// default template (github.com/anomalyco/hokum, MIT), which inspired
// scootnotify's card (geometry, derived colors, its per-app accent); the
// launcher's app-accents gap still draws from it. The second half is the
// card scootnotify draws natively. Pure, so tests pin the numbers;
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

// --- scootnotify's own card (crates/scootnotify/src/view/layout.rs) -------
//
// The card scootnotify draws natively: a header row (a 20 px app tile, the
// app name, the absolute time, a close glyph), a hairline, the summary and
// body, a rounded progress bar, quiet buttons, and a "N more · Clear all"
// pill under a stack of two or more. Every length is logical px at the
// look's 13 px text; the header and button text scale with it.

/** scootnotify's card geometry, logical px (view/layout.rs constants). */
export const NATIVE_CARD = {
  width: 400,
  pad: 16,
  ring: 1,
  /** The app tile at the card's left, and its radius. */
  tile: 36,
  tileRadius: 11,
  /** Between the tile and the text column. */
  tileGap: 14,
  /** The close box: in the top-right corner, shown under the pointer. */
  close: 26,
  closeInset: 8,
  closeGlyph: 10,
  /** Above the meta line ("app · now"). */
  metaAbove: 8,
  /** Meta text over the body text (11 px at 13). */
  metaScale: 11 / 13,
  /** The halo under the tile: blur, pull-in, alpha out of 255 (dark, light). */
  glow: { blur: 16, inset: 4, alpha: 191, alphaLight: 120 },
  /** The app color across the card's left: out of 255 at the edge, gone this % across. */
  wash: 56,
  /** A critical card's "!" badge on an icon tile: across, and how far past the tile's corner. */
  badge: { size: 16, overlap: 5 },
  washReach: 58,
  image: { size: 44, gap: 10, radius: 8 },
  progress: { above: 6, height: 6 },
  button: { above: 10, height: 26, padX: 12, gap: 6, radius: 7, scale: 12 / 13 },
  gap: 12,
  pill: { height: 26, padX: 12 },
} as const

/**
 * scootnotify's notification center (crates/scootnotify/src/center/layout.rs
 * constants), logical px at the look's 13 px text: one panel under the bar's
 * edge, right-aligned at the stack's margin, holding history grouped by app.
 * Groups reuse the card's header anatomy (tile, app name, hairline) and its
 * quiet buttons; rows take the ladder's selected step when focused.
 */
export const NATIVE_CENTER = {
  width: 400,
  pad: 14,
  ring: 1,
  /** Title row: "Notifications", Clear all, the do-not-disturb switch. */
  header: 28,
  clear: { height: 24, padX: 10 },
  toggle: { width: 34, height: 20, knob: 14 },
  /** The status line under the title (do-not-disturb, quiet hours), meta size. */
  status: 18,
  ruleAbove: 8,
  ruleBelow: 6,
  /** One group per app: its header row reuses the card header. */
  group: { header: 28, tile: 20, tileRadius: 6, gap: 8, chevron: 22, close: 22, between: 6 },
  /** Entries hang under the app name (tile + gap). */
  entry: { indent: 28, gap: 8, padY: 6, bodyLines: 2, dot: 6 },
  button: { above: 6, height: 24, padX: 10, gap: 6, radius: 7 },
  /** The focused row's fill reaches this far past the text either side. */
  focusInset: 6,
  focusRadius: 8,
  /** The empty state's height. */
  empty: 72,
  /** Slide from the bar edge on the look's motion (frame-callback driven, none when settled). */
  slide: 12,
} as const

/** The state ladder's default steps out of 255 (scootui theme.rs StateColors). */
export const LADDER = { hover: 20, pressed: 56, selected: 46, hairline: 26, highlight: 15 } as const

/**
 * The app name's hash: 32-bit FNV-1a over the trimmed, ASCII-lowercased
 * UTF-8 bytes, then murmur3's fmix32 so short, similar names land far
 * apart. scootnotify's look/style.rs name_hash is the twin.
 */
export function appHash(app: string): number {
  let h = 0x811c9dc5
  for (const byte of new TextEncoder().encode(app.trim())) {
    const lower = byte >= 0x41 && byte <= 0x5a ? byte + 32 : byte
    h = Math.imul(h ^ lower, 0x01000193) >>> 0
  }
  h ^= h >>> 16
  h = Math.imul(h, 0x85ebca6b) >>> 0
  h ^= h >>> 13
  h = Math.imul(h, 0xc2b2ae35) >>> 0
  h ^= h >>> 16
  return h >>> 0
}

/** The accent's chroma and the lightness the search starts from. */
export const ACCENT_CHROMA = 0.14

/** look/style.rs KNOWN_HUES: hand-picked hues for the apps seen most. */
export const KNOWN_HUES: ReadonlyArray<readonly [string, number]> = [
  ["foot", 345], ["kitty", 345], ["alacritty", 345], ["wezterm", 345],
  ["scoot", 285], ["scootnotify", 285], ["claude", 45], ["firefox", 15],
  ["thunderbird", 255], ["slack", 315], ["discord", 225], ["spotify", 135],
  ["signal", 195], ["upower", 75], ["notify-send", 165], ["code", 225],
]
/** look/style.rs HUE_STEPS: an unknown app's hash lands on one of these. */
export const HUE_STEPS = 12
/** look/style.rs HUE_OFFSET: the first step, 15, 45, ... 345 degrees. */
export const HUE_OFFSET = 15

/** look/style.rs app_hue: the table, else one of HUE_STEPS steps of the hash. */
export function appHue(app: string): number {
  const name = app.trim().toLowerCase()
  const tail = name.split(".").pop() ?? name
  const known = KNOWN_HUES.find(([k]) => k === name || k === tail)
  return known ? known[1] : (appHash(app) % HUE_STEPS) * (360 / HUE_STEPS) + HUE_OFFSET
}

/**
 * An app's tile color and the letter ink on it: oklch(L, ACCENT_CHROMA, hue) with
 * the hue from the app's name. L is the nearest to 0.60 (0.30 to 0.85, in
 * 0.01 steps, nearer first, the lower first on a tie) where the tile
 * reaches 3:1 on the card surface and the better of the look's foreground
 * and the surface itself reaches 4.5:1 on the tile. null for a name with
 * nothing in it. scootnotify's look/style.rs app_accent is the twin.
 */
export function cardAccent(app: string, surface: string, fg: string): { fill: string; ink: string } | null {
  if (!app.trim()) return null
  const hue = appHue(app)
  let best: { fill: string; ink: string } | null = null
  for (let step = 0; step <= 60; step++) {
    const k = Math.ceil(step / 2) * (step % 2 === 1 ? -1 : 1)
    const centi = 60 + k
    if (centi < 30 || centi > 85) continue
    const l = centi / 100
    const fill = oklchToHex({ l, c: ACCENT_CHROMA, h: hue })
    const ink = contrastRatio(fg, fill) >= contrastRatio(surface, fill) ? fg : surface
    best ??= { fill, ink }
    if (contrastRatio(fill, surface) >= 3 && contrastRatio(ink, fill) >= 4.5) return { fill, ink }
  }
  return best
}

/** The native card's colors over its opaque surface (view/render.rs). */
export interface NativeColors {
  surface: string
  fg: string
  /** The body, the app name: dim when it reads at 4.5:1, else fg. */
  body: string
  /** The time and the close glyph: dim. */
  faint: string
  /** The ring and the header rule: fg at the ladder's hairline step. */
  hairline: string
  /** A hovered button or close: fg at the hover step. */
  hover: string
}

export function nativeColors(surface: string, fg: string, dim: string): NativeColors {
  return {
    surface,
    fg,
    body: contrastRatio(dim, surface) >= 4.5 ? dim : fg,
    faint: dim,
    hairline: mix255(surface, fg, LADDER.hairline),
    hover: mix255(surface, fg, LADDER.hover),
  }
}

/** The first button's fill: the app accent at the ladder's selected step; hovered, one hover step more. */
export function primaryFill(surface: string, accent: string, hovered = false): string {
  return mix255(surface, accent, LADDER.selected + (hovered ? LADDER.hover : 0))
}

