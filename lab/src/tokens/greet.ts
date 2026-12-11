// The greeter's tokens: geometry, colors and the baked backdrop scootgreet
// would draw with, from a look's palette, the shared surface language
// (./surface.ts, twin of scootui surface.rs) and the UX brief
// (https://linear.app/yackey-labs/document/lock-screen-and-greeter-ux-brief-for-the-scootui-input-components-d8bf3b337bdf). Lab-only until
// crates/scootgreet grows its UI; then its layout constants become the twin,
// as NATIVE_CENTER is scootnotify's. The components' own sizes (the field,
// buttons, avatars, the glow) are the auth kit's (./auth.ts, the twin of
// scootui's surface/auth.rs); where a number here is one of them, it reads
// the kit's. Pure, so tests pin the numbers.

import { contrastRatio, mix } from "./color"
import { appColor, type AppColor } from "./app-color"
import { LADDER } from "./notify"
import { BUTTON_HEIGHT, GLOW_DARK, GLOW_LIGHT, GLOW_RADIUS_PCT } from "./auth"
import { CONTROL_RADIUS, FROSTED, GAP, ROW_INSET, ROW_RADIUS, STEP } from "./surface"
import type { Palette } from "./resolve"
import type { SceneComposition } from "../wallpaper/spec"

/** Greeter geometry, logical px. Sizes in pairs are 1080-class and 800-class outputs (brief §1). */
export const GREET = {
  /** The clock: output height × scale, rounded to the step, clamped (brief §1.2). */
  clock: { scale: 0.15, smallScale: 0.12, min: 72, max: 200, colonAlpha: 0.7, tracking: -0.02 },
  /** The editorial kicker (the date in caps above the clock), in full `foreground` as the kit's clock draws it. */
  kicker: { size: 13, weight: 600, tracking: 0.08 },
  /** The date under a centered clock: clock × 0.14. */
  dateScale: 0.14,
  /** The secret field: a capsule (brief §1.3). Rest fill at 40 % of full. */
  field: { height: [48, 44], width: [360, 320], dot: 8, dotStep: 14, restAlpha: 0.4, lift: 4 },
  /** The avatar: a circle, chosen and in a list (brief §1.9). */
  avatar: { chosen: 64, list: 40, initialsScale: 0.4 },
  /** User rows: 56 px, the surface row radius and inset. */
  row: { height: 56, radius: ROW_RADIUS, inset: ROW_INSET, visible: 5 },
  /** The session chip: a quiet capsule under the field, its popup in the bar-popup language. */
  chip: { height: 28, alpha: 0.6 },
  /** Icon buttons (power): 40 px circles, 24 px from the output's edges, 12 apart (brief §1.8, §1.11). */
  power: { size: 40, edge: 24, gap: GAP, glyph: 20 },
  /** Text buttons (the confirm row): the auth kit's Button, BUTTON_HEIGHT tall, in the field's height family. */
  button: { height: BUTTON_HEIGHT, padX: 2 * STEP, radius: CONTROL_RADIUS },
  /** The focus ring: 2 px accent, offset 2 px, with a 1 px background halo at 60 % (brief §1.7). */
  ring: { width: 2, offset: 2, halo: 0.6 },
  /** The failure shake: amplitude px, duration ms, oscillations (brief §1.5). */
  shake: { amp: 10, ms: 360, osc: 3 },
  /** Busy: the spinner shows after 300 ms, stays at least 400 ms, stops at 10 s (brief §1.6). */
  busy: { delayMs: 300, minMs: 400, stopMs: 10_000, spinner: 16 },
  /** The editorial column: x at 8 % of the width on the step, capped (brief §2 C). */
  editorial: { x: 0.08, maxX: 240 },
  /** The alternates. */
  card: { width: 440, pad: 32 },
  column: { proportion: 1 / 3, pad: 40 },
  gap: GAP,
} as const

/** The clock's size for an output `height` px tall (brief §1.2). */
export function clockPx(height: number): number {
  const scale = height < 720 ? GREET.clock.smallScale : GREET.clock.scale
  const raw = Math.round((height * scale) / STEP) * STEP
  return Math.max(GREET.clock.min, Math.min(GREET.clock.max, raw))
}

/** The editorial column's left edge for an output `width` px wide: 8 % on the step, at most 240. */
export function editorialX(width: number): number {
  return Math.min(GREET.editorial.maxX, Math.round((width * GREET.editorial.x) / STEP) * STEP)
}

/** Which size class an output is: the field and paddings shrink on 800-class outputs. */
export const sizeClass = (height: number): 0 | 1 => (height < 900 ? 1 : 0)

/**
 * Where the editorial text column goes: opposite the wallpaper's subject.
 * A scene composed right (afterglow, linen, hearth, nocturne), or one that states no
 * composition (graphite: the spec's default is right), puts the text left;
 * left (frostline, sumi) puts it right; centered (no shipped look) falls back to the
 * hero direction (brief §2 C). Portrait or narrow outputs (aspect under
 * 1.25) fall back too. The same rule as the lock screen's (scene/lock/layout.ts
 * textSide and effectiveVariant), so both screens put the text on one side.
 */
export function editorialSide(composition: SceneComposition | undefined, width: number, height: number): "left" | "right" | "center" {
  if (!(height > 0) || !(width / height >= 1.25)) return "center"
  if (composition === "left") return "right"
  if (composition === "center") return "center"
  return "left"
}

/**
 * The scrim baked over the blurred wallpaper: `background` at these alphas,
 * strongest behind the text and lightest over the subject (brief §1.1).
 * Dark looks 0.55 → 0.25, light looks 0.30 → 0.10. The hero direction uses
 * `flat` across the output; the panel alternates use `panel`, since their
 * panel carries the text.
 */
export const SCRIM = {
  dark: { text: 0.55, subject: 0.25, flat: 0.4, panel: 0.2 },
  light: { text: 0.3, subject: 0.1, flat: 0.22, panel: 0.08 },
} as const

/**
 * The accent's glow behind a clock `clockWidth` px wide: the auth kit's
 * bloom, as on the lock screen. `alpha` out of 255 (GLOW_DARK on dark looks,
 * GLOW_LIGHT on light ones) and `radius` GLOW_RADIUS_PCT of the clock's
 * width, in px.
 */
export function greetGlow(dark: boolean, clockWidth: number): { alpha: number; radius: number } {
  const w = Number.isFinite(clockWidth) ? Math.max(0, clockWidth) : 0
  return { alpha: dark ? GLOW_DARK : GLOW_LIGHT, radius: Math.round((w * GLOW_RADIUS_PCT) / 100) }
}

export interface GreetColors {
  /** A panel, chip or icon button: the surface at FROSTED's tint over the backdrop. */
  panel: string
  panelAlpha: number
  fg: string
  /** Secondary text: dim where it reads at 4.5:1 on the field's fill, else fg. */
  body: string
  /** Placeholders and hints: dim. */
  faint: string
  /** The field's fill: the surface lifted half a hover step (scootui surface.rs lift). */
  field: string
  /** A selected row or the chosen session: the ladder's selected step. */
  selected: string
  /** fg at the ladder's hairline step: rings, dividers. */
  hairline: string
  accent: string
  accentFg: string
  urgent: string
  /** Text on an urgent fill: the better of fg and the surface. */
  urgentFg: string
  /** The scrim's color. */
  scrim: string
}

export function greetColors(p: Palette): GreetColors {
  const s = p.surface
  const field = mix(s, p.foreground, LADDER.hover / 2)
  return {
    panel: s,
    panelAlpha: FROSTED.tint / 255,
    fg: p.foreground,
    body: contrastRatio(p.dim, field) >= 4.5 ? p.dim : p.foreground,
    faint: p.dim,
    field,
    selected: mix(s, p.foreground, LADDER.selected),
    hairline: mix(s, p.foreground, LADDER.hairline),
    accent: p.accent,
    accentFg: p["accent-fg"],
    urgent: p.urgent,
    urgentFg: contrastRatio(p.foreground, p.urgent) >= contrastRatio(s, p.urgent) ? p.foreground : s,
    scrim: p.background,
  }
}

/**
 * The user's own color: "one app, one color" becomes "one user, one color"
 * (app-color.ts, twin of scoot-look app_color.rs) on the login name, so a
 * user's initials tile is the same on every greeter and lock screen. Falls
 * back to the accent for an empty name.
 */
export function userColor(name: string, p: Palette): AppColor {
  return appColor(name, p.surface, p.foreground) ?? { fill: p.accent, ink: p["accent-fg"] }
}
