// Notification cards. The first half is the research reference: Hokum's
// default template (github.com/anomalyco/hokum, MIT), which inspired
// scootnotify's card (geometry, derived colors, its per-app accent). The
// second half is the card scootnotify draws natively. Pure, so tests pin the numbers;
// NotifyStack draws from it. Every color is resolved against the opaque
// card fill once, the way scootui would at look load (no per-pixel alpha).

import { contrastRatio, mix as mix255 } from "./color"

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
// The card scootnotify draws natively: a 36 px app tile at the left, the
// summary and body, a rounded progress bar, quiet buttons, a quiet meta
// line ("app · now") last, and a "N more · Clear all" pill under a stack
// of two or more, all inside a hairline ring. An image, when present, is a
// 44 px square at the right. Every length is logical px at the look's
// 13 px text; the meta and button text scale with it.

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
  /**
   * The capsule a card with a `value` hint draws as (view/layout.rs
   * CAPSULE_*): one row, a 24 px tile, one summary line and a 20 px ring
   * before the reserved close box, then the action row and the tether like
   * a card. The horizontal pad stays the card's 16.
   */
  capsule: { padY: 12, tile: 24, gap: 12, ring: 20, ringStroke: 2, ringGap: 8 },
  button: { above: 10, height: 26, padX: 12, gap: 6, radius: 7, scale: 12 / 13 },
  gap: 12,
  pill: { height: 26, padX: 12 },
} as const

/**
 * scootnotify's notification center (crates/scootnotify/src/center/layout.rs
 * constants), logical px at the look's 13 px text: one panel under the bar's
 * edge, right-aligned at the stack's margin, holding history grouped by app.
 * Each group is a block on the desktop's one 12 px gap (no hairlines): the
 * panel's fill lifted half a hover step, the app's wash, the card's glowing
 * 36 px tile, a head line beside it and its entries in the text column.
 */
export const NATIVE_CENTER = {
  width: 400,
  /** The title row's pad from the ring above it. */
  pad: 16,
  /** A block's edge from the ring, between blocks, and under the title area. */
  gap: 12,
  ring: 1,
  /** Title row: "Notifications", Clear all, the do-not-disturb switch. */
  header: 28,
  clear: { height: 24, padX: 10 },
  toggle: { width: 34, height: 20, knob: 14 },
  /** The status line under the title (do-not-disturb, quiet hours), meta size. */
  status: 18,
  statusAbove: 4,
  /** A block's pad inside its edge. */
  block: { pad: 12 },
  /** A group: the card's tile, the head line beside it, a collapsed group's peek. */
  group: { head: 20, tile: 36, tileRadius: 11, tileGap: 14, icon: 22, peek: 22 },
  /** Entries in the text column (tile + gap in): pads, body lines, the meta line's marks. */
  entry: { indent: 50, padY: 6, bodyLines: 2, dot: 6, badge: 16, markGap: 6, metaAbove: 4 },
  progress: { above: 6, height: 6 },
  button: { above: 8, height: 24, padX: 10, gap: 6, radius: 7 },
  /** A critical entry's urgent tint, out of 255. */
  urgentTint: 28,
  /** A row's fill past its text either side, and its radius. */
  focusInset: 6,
  focusRadius: 8,
  /** The empty state's height. */
  empty: 72,
  /** Slide from the bar edge on the look's motion (frame-callback driven, none when settled). */
  slide: 12,
  /** A dismissed row slides this far toward the near edge as it fades; the gap closes once it is half out. */
  leave: { slide: 56 },
} as const

/**
 * Where the center opens across its edge (center/anchor.rs side_margin):
 * the distance from its right side that centers a `width` panel under a
 * bell whose center is `bell` px from an `output`-wide output's left,
 * held `margin` from either side; null (the configured corner) without a
 * bell, for a bell off the output, or on an output too narrow to move on.
 */
export function centerSideMargin(bell: number | null, output: number, margin: number, width: number): number | null {
  if (bell === null || !Number.isFinite(bell) || bell < 0 || bell > output) return null
  const room = output - 2 * margin - width
  if (room < 0) return null
  const left = Math.min(Math.max(Math.trunc(bell - Math.trunc(width / 2)), margin), margin + room)
  return output - left - width
}

/**
 * The state ladder's default steps out of 255, keyed by the `[state]`
 * table's names (scoot-look ladder.rs STATE_KEYS and DEFAULT_*; scootui
 * theme.rs StateColors). tests/ladder.test.ts reads ladder.rs and holds the
 * keys, their order and the bytes equal.
 */
export const LADDER = { hover: 20, pressed: 56, selected: 46, hairline: 26, highlight: 15 } as const

// The app color moved to ./app-color (the twin of scoot-look's
// app_color.rs, shared by every surface that shows an app); the card
// reads it from there.
export { ACCENT_CHROMA, appHash, appHue, HUE_OFFSET, HUE_STEPS, KNOWN_HUES, appColor as cardAccent } from "./app-color"

/** The native card's colors over its opaque surface (view/render.rs). */
export interface NativeColors {
  surface: string
  fg: string
  /** The body, the app name: dim when it reads at 4.5:1, else fg. */
  body: string
  /** The time and the close glyph: dim. */
  faint: string
  /** The ring: fg at the ladder's hairline step. */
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


/** How much of the foreground the capsule's ring track mixes in (look.rs RING_TRACK_ALPHA, of 255). */
export const RING_TRACK_ALPHA = 56

/** Whether a card draws as the capsule: a value hint, and not critical. */
export function isCapsule(c: { progress?: number; urgency: string }): boolean {
  return c.progress !== undefined && c.urgency !== "critical"
}

/**
 * What Rust's `str::trim` strips (the White_Space property): JavaScript's
 * `trim` also strips U+FEFF, which native keeps.
 */
const SPACE = "\\t-\\r \\u0085\\u00a0\\u1680\\u2000-\\u200a\\u2028\\u2029\\u202f\\u205f\\u3000"
const TRIM = new RegExp(`^[${SPACE}]+|[${SPACE}]+$`, "g")

/** The characters that end a line (view/layout.rs is_line_break): LF, CR, VT, FF and NEL. */
const LINE_BREAK = /[\n\r\v\f\u0085]/g

/** `text` cut at its line breaks. */
const cut = (text: string): string[] => text.split(LINE_BREAK)

/**
 * A summary as its one line (view/layout.rs one_line): a line break reads
 * as a space, and each part is trimmed (what native's `trim` strips).
 */
export function oneLine(summary: string): string {
  const parts = cut(summary)
  if (parts.length === 1) return summary
  return parts
    .map((part) => part.replace(TRIM, ""))
    .filter(Boolean)
    .join(" ")
}

/**
 * Mark-up as the parser leaves it (markup.rs): an `img` is gone and its
 * `alt` stays as text; the other tags are left for the page to read.
 */
const IMG = /<img\b(?:[^>"']|"[^"]*"|'[^']*')*>/gi
const ALT = /\balt\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]*))/i
function withAlt(text: string): string {
  return text.replace(IMG, (tag) => {
    const alt = ALT.exec(tag)
    return alt ? (alt[1] ?? alt[2] ?? alt[3] ?? "") : ""
  })
}

/**
 * The capsule's one line (view/layout.rs stand_in_line): the summary, else
 * the body's first line of text without mark-up, else the app's name.
 */
export function capsuleLine(c: { summary: string; body?: string; app: string }): string {
  if (c.summary.replace(TRIM, "")) return oneLine(c.summary)
  const lines = cut(withAlt(c.body ?? "").replace(/<[^>]*>/g, ""))
  return lines.map((line) => line.replace(TRIM, "")).find(Boolean) ?? c.app
}

/**
 * A body as its lines draw (view/layout.rs wrap_spans): a line break
 * (LF, CR, VT, FF, NEL) breaks, blank lines and the spaces and tabs around a
 * break are dropped (a line of other white space, such as NBSP, is a line).
 * Mark-up stays, except that an `img` is its alt text; a line of tags alone
 * joins its neighbor.
 */
export function bodyLines(body: string): string {
  let out = ""
  let tags = ""
  let said = false
  for (const raw of cut(withAlt(body))) {
    const line = raw.replace(/^[ \t]+|[ \t]+$/g, "")
    if (!line.replace(/<[^>]*>/g, "").replace(/[ \t]/g, "")) {
      tags += line
      continue
    }
    // Tags waiting from blank lines: closers belong to the text before.
    const closers = /^(?:<\/[^>]*>)*/.exec(tags)![0]
    out += closers + (said ? "\n" : "") + tags.slice(closers.length) + line
    tags = ""
    said = true
  }
  return out + tags
}

/**
 * Each card's time label, top to bottom, blank when the card above says the
 * same (view/layout.rs dedupe_times). A capsule says no time: it neither
 * shows one nor suppresses the next card's.
 */
export function dedupeTimes<T extends { id: string; progress?: number; urgency: string }>(cards: T[], label: (c: T) => string): Record<string, string> {
  const out: Record<string, string> = {}
  let last = ""
  for (const c of cards) {
    if (isCapsule(c)) continue
    const text = label(c)
    out[c.id] = text === last ? "" : text
    last = text
  }
  return out
}

/**
 * The battery icon UPower sends in the samples (the native shots send the
 * same drawing as a PNG, scratch battery-icon.py): on its card, and on its
 * group's tile in the notification center when `state.center.icons` is on.
 */
export const BATTERY_ICON = `url("data:image/svg+xml,${encodeURIComponent("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 36 36'><rect width='36' height='36' rx='9' fill='#2f9e5b'/><rect x='7' y='12' width='19' height='12' rx='2.5' fill='none' stroke='#fff' stroke-width='2'/><rect x='27' y='15.5' width='2.5' height='5' rx='1' fill='#fff'/><rect x='9.5' y='14.5' width='3.5' height='7' rx='1' fill='#ff5a4e'/></svg>")}") center / cover`
