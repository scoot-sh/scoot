// The color each app carries across the desktop: the twin of
// src/scootkit/hue.blood (the one source of truth: the hue
// table, the name hash and the per-look contrast search), the same for all
// shell apps. tests/signature.test.ts
// reads that file to keep the table, steps and chroma equal, and pins
// the same hashes and accents as its tests.
//
// Drawn on: a notification's tile, halo, wash and first button; the
// notification center's group tiles and wash; the launcher's letter tiles
// and its selected row's wash.

import { contrastRatio, hexToOklch, mix as mix255, oklchToHex } from "./color"
import { WASH_ALPHA, washReach } from "./surface"

/**
 * The app name's hash: 32-bit FNV-1a over the trimmed, ASCII-lowercased
 * UTF-8 bytes, then murmur3's fmix32 so short, similar names land far
 * apart. app_color.rs name_hash is the twin.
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

/** app_color.rs ACCENT_CHROMA. */
export const ACCENT_CHROMA = 0.14

/**
 * hue.blood KNOWN: hand-picked hues for the apps seen most, by short name,
 * or by the whole id where its last part says nothing (`com.spotify.Client`).
 */
export const KNOWN_HUES: ReadonlyArray<readonly [string, number]> = [
  ["foot", 345], ["kitty", 345], ["alacritty", 345], ["wezterm", 345],
  ["scoot", 285], ["scootnotify", 285], ["claude", 45], ["firefox", 15],
  ["thunderbird", 255], ["slack", 315], ["discord", 225], ["spotify", 135],
  ["upower", 75], ["code", 165],
  ["telegram", 225], ["org.telegram.desktop", 225], ["com.spotify.client", 135], ["com.obsproject.studio", 75], ["com.bitwarden.desktop", 105],
]
/** app_color.rs HUE_STEPS: an app's hue lands on one of these. */
export const HUE_STEPS = 12
/** app_color.rs HUE_OFFSET: the first step, 15, 45, ... 345 degrees. */
export const HUE_OFFSET = 15

/** A name without its `.desktop` suffix. */
function appStem(name: string): string {
  return name.length > 8 && name.toLowerCase().endsWith(".desktop") ? name.slice(0, -".desktop".length) : name
}

/**
 * app_color.rs app_key: the trimmed identity without a `.desktop` suffix,
 * keyed on its last dot segment only when it reads as a reverse-DNS id (no
 * whitespace, at least three non-empty segments, a last segment that
 * starts with an ASCII letter), else on the whole stripped name. So
 * org.gnome.Nautilus and org.gnome.Nautilus.desktop key on Nautilus, while
 * "Thunderbird 128.3", Element.io, python3.12 and notes.txt keep their names.
 */
export function appKey(app: string): string {
  const stem = appStem(app.trim())
  const segments = stem.split(".")
  const reverseDns = !/\s/.test(stem) && segments.length >= 3 && segments.every((s) => s !== "")
  const tail = segments[segments.length - 1] ?? ""
  return reverseDns && /^[A-Za-z]/.test(tail) ? tail : stem
}

/**
 * hue.blood of: the whole id in the table (as it is, then without a
 * `.desktop` suffix), then its key, else one of HUE_STEPS steps of the
 * key's hash.
 */
export function appHue(app: string): number {
  const key = appKey(app)
  const name = app.trim()
  for (const id of [name, appStem(name), key]) {
    const lower = id.toLowerCase()
    const known = KNOWN_HUES.find(([k]) => k === lower)
    if (known) return known[1]
  }
  return (appHash(key) % HUE_STEPS) * (360 / HUE_STEPS) + HUE_OFFSET
}

export interface AppColor {
  fill: string
  ink: string
}

/**
 * An app's color and the ink on it: oklch(L, ACCENT_CHROMA, hue) with the
 * hue from the app's name. L is the nearest to 0.60 (0.30 to 0.85, in 0.01
 * steps, nearer first, the lower first on a tie) where the tile reaches
 * 3:1 on `surface` and the better of the look's foreground and the
 * surface itself reaches 4.5:1 on the tile. null for a name with nothing
 * in it. app_color.rs app_accent is the twin.
 */
export function appColor(app: string, surface: string, fg: string): AppColor | null {
  if (!app.trim()) return null
  const hue = appHue(app)
  let best: AppColor | null = null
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

/**
 * The launcher's selected-row wash (scootlaunch look.rs Look::row_wash):
 * the app's color and the edge strength out of 255, WASH_ALPHA lowered by
 * 8 until the selected-row ink reads at 4.5:1 on the washed selection fill
 * where the text begins (`textX` px into a `rowWidth` row). null when no
 * strength reads.
 */
export function rowWash(color: AppColor | null, selection: string, ink: string, rowWidth: number, textX: number): { color: string; alpha: number } | null {
  if (!color) return null
  const reach = Math.max(1, washReach(rowWidth))
  const left = Math.max(0, reach - textX)
  for (let alpha = WASH_ALPHA; alpha > 0; alpha -= 8) {
    const at = Math.floor((alpha * left) / reach)
    if (contrastRatio(ink, mix255(selection, color.fill, at)) >= 4.5) return { color: color.fill, alpha }
  }
  return null
}

/** app_color.rs hue_delta: the shortest signed angle from `from` to `to`, degrees (-180..180]. */
function hueDelta(from: number, to: number): number {
  const d = (to - from) % 360
  return d > 180 ? d - 360 : d <= -180 ? d + 360 : d
}

/** app_color.rs wrap_hue: a hue wrapped into 0..360. */
function wrapHue(h: number): number {
  const w = h % 360
  return w < 0 ? w + 360 : w
}

/**
 * The accent turned toward `hue` (OKLCH degrees) along the short arc by
 * `t`, at the accent's own lightness and chroma: the focused ring's share
 * of its app (`shape.ring-tint`). Never through gray; the gamut map lowers
 * the chroma only where the turned hue cannot hold it; a hue that is not
 * finite returns `accent`. app_color.rs
 * rotate_toward_hue is the twin (tests/fixtures/ring-tint-sweep.json pins
 * both).
 */
export function rotateTowardHue(accent: string, hue: number, t: number): string {
  if (!Number.isFinite(hue)) return accent
  const k = Number.isNaN(t) ? 0 : Math.max(0, Math.min(1, t))
  const { l, c, h } = hexToOklch(accent)
  const turned = wrapHue(h + hueDelta(h, wrapHue(hue)) * k)
  return oklchToHex({ l, c, h: turned })
}

/**
 * The color with its OKLCH chroma scaled by `k` (0 gray, 1 the color
 * itself), at its own lightness and hue: the focused ring's calmer color
 * (`shape.ring-chroma`). `k` at or above 1 (or NaN) returns `hex`
 * unchanged, below 0 is 0. app_color.rs scale_chroma is the twin
 * (tests/fixtures/ring-chroma-sweep.json pins both).
 */
export function scaleChroma(hex: string, k: number): string {
  if (!(k < 1)) return hex
  const { l, c, h } = hexToOklch(hex)
  return oklchToHex({ l, c: c * Math.max(0, k), h })
}

/**
 * The focused ring for `app` (focus_tint.rs tint_toward_app): the accent's
 * RGB turned toward the app's hue by `t`, a `#rrggbbaa` accent keeping its
 * alpha byte; the accent itself for an empty name, no tint, or a color that
 * is neither `#rrggbb` nor `#rrggbbaa` (which scoot's config never lets through).
 */
export function tintedRing(accent: string, app: string, t: number): string {
  if (!(t > 0) || !app.trim()) return accent
  const m = /^(#[0-9a-fA-F]{6})([0-9a-fA-F]{2})?$/.exec(accent)
  if (!m) return accent
  return rotateTowardHue(m[1]!, appHue(app), t) + (m[2] ?? "")
}
