// The lock screen's and greeter's tokens (the auth kit, src/scene/auth/):
// the twin of blood/scootui/draw/shape.blood and its neighbors. tests/auth.test.ts reads
// its files to keep the numbers equal. Sizes in logical px, alphas out
// of 255, durations in ms. Source:
// https://linear.app/yackey-labs/document/lock-screen-and-greeter-ux-brief-for-the-scootui-input-components-d8bf3b337bdf.

import { STEP } from "./surface"

export const FIELD_WIDTH = 360
export const FIELD_HEIGHT = 48
export const FIELD_WIDTH_COMPACT = 320
export const FIELD_HEIGHT_COMPACT = 44
/** Outputs shorter than this are compact (800 is, 1080 is not). */
export const COMPACT_BELOW = 900
/** The field's fill: foreground over surface, out of 255 (6 %). */
export const FIELD_LIFT = 15
/** The field at rest shows its fill at this percentage of its full alpha. */
export const REST_FILL_PCT = 40
export const DOT = 8
export const DOT_STEP = 14
export const DOT_FADE = 24
export const CARET = 2
export const SLOT_GLYPH = 16
export const LAYOUT_CHIP = 22
export const REVEAL_LIFT = 4
/** The layout chip's label weight. */
export const CHIP_WEIGHT = 600
/** An echoed (visible) prompt's text size, and on a compact output. */
export const ECHO_SIZE = 16
export const ECHO_SIZE_COMPACT = 15
/** The prompt label above the field: size, line height, weight, and the space under it. */
export const LABEL_SIZE = 13
export const LABEL_LINE = 16
export const LABEL_WEIGHT = 500
export const LABEL_GAP = 8
/** The message row under the field: the space above it, a line's size and height. */
export const MESSAGE_GAP = 12
export const MESSAGE_SIZE = 14
export const MESSAGE_LINE = 20
/** A warning's or an error's weight in the row, and an information line's or a hint's. */
export const MESSAGE_WEIGHT = 500
export const INFO_WEIGHT = 450
/** A hint's strength, where it still reads 4.5:1 over the wallpaper. */
export const HINT = { alpha: 219 / 255 } as const

export const ICON_BUTTON = 40
export const ICON_GLYPH = 20
export const BUTTON_HEIGHT = 40
export const CHIP_HEIGHT = 28
/** A text button's pad either side of its label (the surface's PAD plus 2). */
export const BUTTON_PAD = 18
export const BUTTON_TEXT = 14
/** The weight of a button's label and an icon button's label capsule. */
export const CONTROL_WEIGHT = 500
/** The spinner in a busy button. */
export const BUTTON_SPINNER = 16
/** A disabled control draws at this percentage of its opacity. */
export const DISABLED_PCT = 45
/** A pressed icon button's glyph, in percent of its size. */
export const PRESSED_GLYPH_PCT = 96
/** The icon glyphs' line, in px at ICON_GLYPH. */
export const ICON_STROKE = 1.75
/** The label capsule under a keyboard-focused icon button: height, gap below the button, pad, text size. */
export const ICON_LABEL = 24
export const ICON_LABEL_GAP = 10
export const ICON_LABEL_PAD = 10
export const ICON_LABEL_TEXT = 12

export const AVATAR = 64
export const AVATAR_SMALL = 40
export const INITIALS_PCT = 40
export const USER_ROW = 56
export const USER_ROWS_SHOWN = 5
/** The widest the user picker's row name draws before it ends in "…": the field less the avatar, the chevron, three 12 px gaps and the row's 4 px pads (USER_NAME_MAX in blood/scootui/draw/shape.blood). */
export const USER_NAME_MAX = FIELD_WIDTH - (AVATAR_SMALL + 16 + 3 * 12 + 2 * 4 + 4)
export const LIST_FADE = 24
export const POWER_INSET = 24
/** The widest the power row's refusal line runs before it wraps, right-aligned under the row: room for the longest of the screen's own refusals on one line (the login screen's blood/scoot-greet/corner.blood draws it). */
export const POWER_REFUSED_WIDTH = 400
/** The plate behind that line where the wallpaper hides it: how far it goes past the words, and its corners. */
export const REFUSED_PLATE = { x: 8, y: 4, radius: 12 } as const

/** The focus ring: width and offset, the background halo, the field's bloom. */
export const RING = { width: 2, offset: 2, halo: 1, haloAlpha: 153, glow: 6, glowAlpha: 89 } as const
export const RING_WIDTH_HIGH_CONTRAST = 3

/** The failure shake: amplitude px, duration, whole oscillations. */
export const SHAKE = { amplitude: 10, ms: 360, oscillations: 3 } as const
export const SHAKE_DECAY = 3.2

/** The field's x offset `elapsedMs` into a shake (auth.rs shake_offset). */
export function shakeOffset(elapsedMs: number): number {
  if (!(elapsedMs > 0) || elapsedMs >= SHAKE.ms) return 0
  const p = elapsedMs / SHAKE.ms
  return SHAKE.amplitude * Math.exp(-SHAKE_DECAY * p) * Math.sin(2 * Math.PI * SHAKE.oscillations * p)
}

export const REVEAL_MS = 200
export const REST_MS = 150
export const DOT_MS = 90
export const REDUCED_MS = 120
export const MESSAGE_IN_MS = 150
export const MESSAGE_OUT_MS = 120
export const POPUP_MS = 160
export const POPUP_RISE = 4
export const CONFIRM_FADE_MS = 150

export const BUSY_DELAY_MS = 300
export const BUSY_MIN_MS = 400
export const BUSY_STOP_MS = 10_000
export const SPINNER_FPS = 30
export const SPINNER_REV_MS = 900
export const SPINNER_STROKE = 3
export const SPINNER_ARC_DEG = 270

export const REST_AFTER_MS = 30_000
export const CONFIRM_REVERT_MS = 10_000
export const CONFIRM_GUARD_MS = 400
export const LAYOUT_HINT_MS = 4_000

export const CLOCK_SCALE_PERMILLE = 150
export const CLOCK_SCALE_SMALL_PERMILLE = 120
export const CLOCK_SMALL_BELOW = 720
export const CLOCK_MIN = 72
export const CLOCK_MAX = 200
export const DATE_PCT = 14
export const KICKER = 13
/** The colon's dots across, thousandths of the clock's size: light and regular clocks; the gap between them. */
export const COLON_DOT_LIGHT_PERMILLE = 80
export const COLON_DOT_REGULAR_PERMILLE = 96
export const COLON_GAP_PERMILLE = 250

const onStep = (raw: number) => Math.floor((raw + STEP / 2) / STEP) * STEP

/** The clock's px for an output `h` tall: 15 % (12 % under 720) on the step, 72..200 (auth.rs clock_px). */
export function clockPx(h: number): number {
  const permille = h < CLOCK_SMALL_BELOW ? CLOCK_SCALE_SMALL_PERMILLE : CLOCK_SCALE_PERMILLE
  const raw = Math.floor((Math.max(0, h) * permille) / 1000)
  return Math.min(CLOCK_MAX, Math.max(CLOCK_MIN, onStep(raw)))
}

/** The date's px under a clock `clock` px tall (auth.rs date_px). */
export const datePx = (clock: number) => Math.floor((clock * DATE_PCT + 50) / 100)

/** Whether an output `h` tall takes the compact field. */
export const compact = (h: number) => h < COMPACT_BELOW

/** The scrim's alpha behind the text column and over the subject, out of 255. */
export const SCRIM_DARK = { text: 140, subject: 64 } as const
export const SCRIM_LIGHT = { text: 77, subject: 26 } as const
export const SCRIM_STEP = 13
export const SCRIM_CAP = 204
export const SCRIM_HIGH_CONTRAST = 217
/** The editorial gradient holds the text alpha to this far across (thousandths from the text edge), then falls linearly to the subject alpha at the reach. */
export const SCRIM_HOLD_PERMILLE = 360
export const SCRIM_REACH_PERMILLE = 720

export const GLOW_DARK = 51
export const GLOW_LIGHT = 28
/** The least and the most that the glow's dither adds to a channel. It repeats every fourth pixel, so a sample stands for those around it only at both ends. */
export const GLOW_DITHER = { least: -0.5, most: 0.4375 } as const
export const GLOW_RADIUS_PCT = 130
/** The glow's center, in percent of the clock's height down from its top. */
export const GLOW_CENTER_PCT = 40
/** The glow's falloff: (distance, share of its alpha) in thousandths of the radius and the alpha, linear between. */
export const GLOW_STOPS: readonly (readonly [number, number])[] = [
  [0, 1000],
  [350, 700],
  [700, 220],
  [1000, 0],
]

export const COLUMN_X_PCT = 8
export const COLUMN_X_MAX = 240
export const EDITORIAL_MIN_ASPECT_PERMILLE = 1250

/** The editorial column's inset for an output `w` wide (auth.rs column_x). */
export function columnX(w: number): number {
  return Math.min(COLUMN_X_MAX, onStep(Math.floor((Math.max(0, w) * COLUMN_X_PCT) / 100)))
}

/** scoot's own lockout line for `seconds` left: minutes while a minute or more is left (brief §4). */
export function lockoutText(seconds: number): string {
  const s = Number.isFinite(seconds) ? Math.max(0, Math.floor(seconds)) : 0
  if (s === 0) return "You can try again now."
  if (s >= 60) {
    const m = Math.ceil(s / 60)
    return `Too many attempts. Try again in ${m} minute${m === 1 ? "" : "s"}.`
  }
  return `Too many attempts. Try again in ${s} second${s === 1 ? "" : "s"}.`
}
