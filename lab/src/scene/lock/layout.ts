// scootlock's lock screen: geometry, the field's states and strings, and the
// scrim solver. Pure, so tests pin the numbers and the native client ports
// them one to one. The spec is dev/design/scootlock.md; the UX brief behind
// it is dev/research/input-components-2026-12/ux-brief.md (directions A, B,
// C, the strings in its §4, the motion in its §5).
//
// Nothing here reads the session: the lock shows the wallpaper (pre-blurred),
// the time, the user and the field, never a window, a notification, an app
// name or a media title.

import { contrastRatio } from "../../tokens/color"

/**
 * The layouts mocked in the lab. `editorial` (the brief's direction C) is the
 * default and falls back to `hero` (direction B) on its own; `card`
 * (direction A) and `column` (the lock as one column of the strip) are kept
 * for comparison.
 */
export const LOCK_VARIANTS = ["editorial", "hero", "card", "column"] as const
export type LockVariant = (typeof LOCK_VARIANTS)[number]

/** The password field's states (the shared scootui auth field's). */
export const LOCK_STATES = ["idle", "typing", "checking", "failed", "lockout", "disabled"] as const
export type LockState = (typeof LOCK_STATES)[number]

/** Which output the mock shows: the one with the field, or any other. */
export type LockOutput = "focused" | "other"

/** Where the wallpaper's subject sits (a scene's `composition`), or unknown. */
export type Composition = "left" | "center" | "right" | null

/** Fixed sizes, logical px (the brief's §1 and §2). `compact` applies below 900 px of output height. */
export const LOCK = {
  /** The clock: `H × 0.15` on the 8 px step, held to 72..200. */
  clock: { ratio: 0.15, min: 72, max: 200, step: 8, tracking: -0.02, weightDark: 300, weightLight: 400, colonAlpha: 0.7 },
  /** The editorial kicker: the date in capitals above the clock. */
  kicker: { size: 13, line: 16, weight: 600, tracking: 0.08, alpha: 0.8 },
  /** The date under a centered clock: `clock × 0.14`, weight 500. */
  date: { ratio: 0.14, weight: 500, gap: 8 },
  avatar: { large: 64, small: 40, letter: 0.44 },
  name: { size: 20, weight: 600, gap: 12 },
  field: { width: 360, height: 48, compactWidth: 320, compactHeight: 44, dot: 8, step: 14, caret: 2, padX: 18, slot: 16, slotGap: 8 },
  /** The rest field's fill, as a fraction of its full alpha. */
  restFill: 0.4,
  /** The focus ring: width, offset outside the control, and the halo outside it. */
  ring: { width: 2, offset: 2, halo: 1, haloAlpha: 0.6, glow: 6, glowAlpha: 0.35 },
  message: { size: 14, line: 20, gap: 12 },
  /** Editorial: the text column's left edge, a share of the width (capped). */
  editorial: { x: 0.08, xMax: 240, top: 0.46, minAspect: 1.25 },
  hero: { clockTop: 0.26, userTop: 0.6 },
  card: { width: 440, pad: 32, top: 0.46, clockTop: 0.16 },
  column: { widthFraction: 1 / 3, minWidth: 440, pad: 48 },
  /** The failed shake: A · e^(−3.2 t/T) · sin(6π t/T). */
  shake: { amp: 10, ms: 360, osc: 3 },
  busy: { delayMs: 300, minMs: 400, stillMs: 10_000 },
  /** The glow behind the clock: accent at this alpha (dark, light), radius × clock width, centre down the clock. */
  glow: { alphaDark: 0.1, alphaLight: 0.06, radius: 0.9, center: 0.4 },
} as const

/** The clock's size on an output `h` logical px tall. */
export function clockPx(h: number): number {
  const c = LOCK.clock
  const raw = Math.round((h * c.ratio) / c.step) * c.step
  return Math.max(c.min, Math.min(c.max, raw))
}

/** The variant actually drawn: editorial falls back to hero on a narrow output or a centred (or unknown-centred) subject. */
export function effectiveVariant(v: LockVariant, w: number, h: number, composition: Composition): LockVariant {
  if (v !== "editorial") return v
  if (w / h < LOCK.editorial.minAspect || composition === "center") return "hero"
  return v
}

/** Which side the editorial text column takes: the third opposite the subject (unknown: left). */
export const textSide = (composition: Composition): "left" | "right" => (composition === "left" ? "right" : "left")

export interface Rect {
  x: number
  y: number
  w: number
  h: number
}
type Align = "left" | "center" | "right"
export interface TextBox {
  x: number
  y: number
  size: number
  line: number
  align: Align
}

/** Where each element sits on one output. `null`: not drawn there. */
export interface LockLayout {
  variant: LockVariant
  side: "left" | "right" | "center"
  clock: TextBox
  /** The editorial kicker (capitals, above the clock) or the date under a centred clock. */
  date: TextBox & { kicker: boolean }
  /** The glow behind the clock: centre and radius. */
  glow: { x: number; y: number; r: number }
  /** A frosted surface (card, column), or none. */
  panel: (Rect & { radius: number }) | null
  avatar: (Rect & { letter: number }) | null
  name: TextBox | null
  field: (Rect & { radius: number }) | null
  message: (Rect & { size: number; align: Align }) | null
  /** The text column's rect: where the scrim solver samples the backdrop. */
  column: Rect
}

/** The clock's ink width, estimated: tabular digits at 0.62 em and a colon at 0.32 em. */
export const clockWidth = (text: string, size: number) =>
  Math.round([...text].reduce((w, ch) => w + (ch === ":" ? 0.32 : 0.62), 0) * size)

/**
 * The layout for `variant` (already effective) on a `w` x `h` output. On an
 * `other` output only the date and clock are drawn: input goes to the output
 * under the pointer, and the field moves there.
 */
export function lockLayout(variant: LockVariant, w: number, h: number, opts: { output?: LockOutput; composition?: Composition; radius?: number; time?: string } = {}): LockLayout {
  const L = LOCK
  const focused = (opts.output ?? "focused") === "focused"
  const compact = h < 900
  const cs = clockPx(h)
  const clockLine = cs
  const fw = compact ? L.field.compactWidth : L.field.width
  const fh = compact ? L.field.compactHeight : L.field.height
  const time = opts.time ?? "14:07"
  const cw = clockWidth(time, cs)
  const dateSize = Math.round(cs * L.date.ratio)
  const dateLine = Math.round(dateSize * 1.3)
  const msg = L.message
  const glowAt = (cx: number, top: number) => ({ x: cx, y: top + Math.round(cs * L.glow.center), r: Math.round(cw * L.glow.radius) })

  if (variant === "editorial") {
    const side = textSide(opts.composition ?? null)
    const inset = Math.min(L.editorial.xMax, Math.round((w * L.editorial.x) / 8) * 8)
    const x = side === "left" ? inset : w - inset
    const align: Align = side
    const left = side === "left" ? x : x - fw
    const kTop = Math.round(h * L.editorial.top)
    const clockTop = kTop + L.kicker.line + Math.round(cs * 0.12)
    const userTop = clockTop + clockLine + Math.round(cs * 0.4)
    const av = L.avatar.small
    const fieldTop = userTop + av + 24
    const msgTop = fieldTop + fh + msg.gap
    const colW = Math.max(fw, cw)
    const column = { x: side === "left" ? x : x - colW, y: kTop, w: colW, h: msgTop + msg.line - kTop }
    return {
      variant,
      side,
      clock: { x, y: clockTop, size: cs, line: clockLine, align },
      date: { x, y: kTop, size: L.kicker.size, line: L.kicker.line, align, kicker: true },
      glow: glowAt(side === "left" ? x + Math.round(cw / 2) : x - Math.round(cw / 2), clockTop),
      panel: null,
      avatar: focused ? { x: side === "left" ? x : x - av, y: userTop, w: av, h: av, letter: Math.round(av * L.avatar.letter) } : null,
      name: focused
        ? { x: side === "left" ? x + av + L.name.gap : x - av - L.name.gap, y: userTop + Math.round((av - L.name.size * 1.2) / 2), size: L.name.size, line: Math.round(L.name.size * 1.2), align }
        : null,
      field: focused ? { x: left, y: fieldTop, w: fw, h: fh, radius: Math.floor(fh / 2) } : null,
      message: focused ? { x: left, y: msgTop, w: fw, h: msg.line, size: msg.size, align } : null,
      column,
    }
  }

  // The centred directions share one stack under the clock: avatar, name, field, message.
  const cx = Math.floor(w / 2)
  const av = compact ? 56 : L.avatar.large
  const userStack = (top: number) => {
    const nameTop = top + av + L.name.gap
    const fieldTop = nameTop + Math.round(L.name.size * 1.2) + 16
    const msgTop = fieldTop + fh + msg.gap
    return {
      avatar: { x: cx - Math.floor(av / 2), y: top, w: av, h: av, letter: Math.round(av * L.avatar.letter) },
      name: { x: cx, y: nameTop, size: L.name.size, line: Math.round(L.name.size * 1.2), align: "center" as Align },
      field: { x: cx - Math.floor(fw / 2), y: fieldTop, w: fw, h: fh, radius: Math.floor(fh / 2) },
      message: { x: cx - Math.floor(fw / 2), y: msgTop, w: fw, h: msg.line, size: msg.size, align: "center" as Align },
      bottom: msgTop + msg.line,
    }
  }
  const stackH = userStack(0).bottom
  const centred = (clockTop: number) => ({
    clock: { x: cx, y: clockTop, size: cs, line: clockLine, align: "center" as Align },
    date: { x: cx, y: clockTop + clockLine + L.date.gap, size: dateSize, line: dateLine, align: "center" as Align, kicker: false },
    glow: glowAt(cx, clockTop),
  })
  const none = { avatar: null, name: null, field: null, message: null }
  const pick = (s: ReturnType<typeof userStack>) => (focused ? { avatar: s.avatar, name: s.name, field: s.field, message: s.message } : none)
  const textCol = (top: number, bottom: number) => ({ x: cx - Math.floor(Math.max(fw, cw) / 2), y: top, w: Math.max(fw, cw), h: bottom - top })

  if (variant === "hero") {
    const clockTop = Math.round(h * L.hero.clockTop)
    const s = userStack(Math.round(h * L.hero.userTop))
    return { variant, side: "center", ...centred(clockTop), panel: null, ...pick(s), column: textCol(clockTop, focused ? s.bottom : clockTop + clockLine + L.date.gap + dateLine) }
  }
  if (variant === "card") {
    const pad = L.card.pad
    const cardW = compact ? 400 : L.card.width
    const cardTop = Math.round(h * L.card.top)
    const s = userStack(cardTop + pad)
    const clockTop = Math.round(h * L.card.clockTop)
    const panel = { x: cx - Math.floor(cardW / 2), y: cardTop, w: cardW, h: stackH + 2 * pad, radius: opts.radius ?? 16 }
    return { variant, side: "center", ...centred(clockTop), panel: focused ? panel : null, ...pick(s), column: textCol(clockTop, clockTop + clockLine + L.date.gap + dateLine) }
  }
  // column: one column of the strip, a third of the output, the layout gap
  // (12) from top and bottom, the look's radius; the clock in its top, the
  // user and field at its foot.
  const gap = 12
  const colW = Math.max(L.column.minWidth, Math.floor(w * L.column.widthFraction))
  const panel = { x: cx - Math.floor(colW / 2), y: gap, w: colW, h: h - 2 * gap, radius: opts.radius ?? 16 }
  const clockTop = Math.round(h * 0.2)
  const s = userStack(panel.y + panel.h - L.column.pad - stackH)
  return { variant, side: "center", ...centred(clockTop), panel: focused ? panel : null, ...pick(s), column: textCol(clockTop, clockTop + clockLine + L.date.gap + dateLine) }
}

// --- the field's mask -----------------------------------------------------

/** How many mask dots fit in a field `fieldW` wide with `slots` trailing slot glyphs. */
export function maskCapacity(fieldW: number, slots: number): number {
  const f = LOCK.field
  const room = fieldW - 2 * f.padX - (slots > 0 ? slots * f.slot + slots * f.slotGap : 0) - f.caret - 4
  return Math.max(0, Math.floor((room - f.dot) / f.step) + 1)
}

/** The dots drawn for `chars` typed: one per character, capped at what fits (the newest stay at the caret; the oldest scroll out). */
export const maskDots = (chars: number, capacity: number) => Math.max(0, Math.min(Math.floor(chars), capacity))

// --- strings and states (the brief's §4) ----------------------------------

/** The longest message drawn, in characters: PAM's text is untrusted and capped. */
export const MESSAGE_MAX = 120

/** A PAM or client message made safe to draw: one line, control and bidi-override characters gone, capped with an ellipsis. */
export function cleanMessage(text: string | null | undefined): string | null {
  if (!text) return null
  const one = text
    .replace(/[\u0000-\u001f\u007f-\u009f\u2028\u2029\u202a-\u202e\u2066-\u2069]+/g, " ")
    .replace(/\s+/g, " ")
    .trim()
  if (!one) return null
  const chars = [...one]
  return chars.length > MESSAGE_MAX ? chars.slice(0, MESSAGE_MAX - 1).join("") + "\u2026" : one
}

export const STRINGS = {
  placeholder: "Password",
  rest: "Type your password to unlock",
  caps: "Caps Lock is on",
  busy: "Unlocking\u2026",
  still: "Still checking\u2026",
  failed: "That password didn't work. Try again.",
} as const

/** "Too many attempts. Try again in \u2026" for a lockout scoot formats itself. */
export function lockoutText(seconds: number): string {
  const s = Math.max(1, Math.ceil(seconds))
  if (s < 60) return `Too many attempts. Try again in ${s} ${s === 1 ? "second" : "seconds"}.`
  const m = Math.ceil(s / 60)
  return `Too many attempts. Try again in ${m} ${m === 1 ? "minute" : "minutes"}.`
}

export interface LockStatus {
  /** The message row under the field, or null (the row stays reserved). */
  line: { text: string; weight: 400 | 500 } | null
  placeholder: string
  /** The field's look: rest (40 % fill, no ring), active (full fill, ring). */
  fill: "rest" | "full"
  /** The ring: accent while active, dim while checking, urgent after a failure, none at rest or disabled. */
  ring: "accent" | "dim" | "urgent" | "none"
  /** A caret after the last dot (solid, never blinking). */
  caret: boolean
  /** The trailing slot, in order: the layout chip, ⇪, "!", the spinner. */
  slot: { layout: string | null; caps: boolean; alert: boolean; spinner: "none" | "spin" | "still" }
}

export interface LockInput {
  state: LockState
  chars: number
  message?: string | null
  caps: boolean
  /** The active layout's short name, or null when the keymap has one layout. */
  layout: string | null
  lockoutSeconds: number
  /** How long the current check has run (checking only). */
  checkingMs?: number
}

/**
 * What the field and message row show in each state. The row's priority:
 * the state's own text (failed, lockout, disabled, checking past 300 ms),
 * then caps lock, then the rest hint on an empty idle field.
 */
export function lockStatus(i: LockInput): LockStatus {
  const msg = cleanMessage(i.message)
  const capsLine = i.caps ? { text: STRINGS.caps, weight: 500 as const } : null
  const layout = i.layout ? i.layout.toUpperCase() : null
  const slot = { layout, caps: i.caps, alert: false, spinner: "none" as "none" | "spin" | "still" }
  switch (i.state) {
    case "idle":
      return { line: capsLine ?? { text: msg ?? STRINGS.rest, weight: 400 }, placeholder: STRINGS.placeholder, fill: "rest", ring: "none", caret: true, slot }
    case "typing":
      return { line: capsLine ?? (msg ? { text: msg, weight: 400 } : null), placeholder: STRINGS.placeholder, fill: "full", ring: "accent", caret: true, slot }
    case "checking": {
      const ms = i.checkingMs ?? LOCK.busy.delayMs
      const shown = ms >= LOCK.busy.delayMs
      const still = ms >= LOCK.busy.stillMs
      return {
        line: shown ? { text: still ? STRINGS.still : STRINGS.busy, weight: 400 } : capsLine,
        placeholder: STRINGS.placeholder,
        fill: "full",
        ring: "dim",
        caret: false,
        slot: { ...slot, caps: false, spinner: !shown ? "none" : still ? "still" : "spin" },
      }
    }
    case "failed":
      return { line: { text: msg ?? STRINGS.failed, weight: 500 }, placeholder: STRINGS.placeholder, fill: "full", ring: "urgent", caret: true, slot: { ...slot, alert: true } }
    case "lockout":
      return { line: { text: msg ?? lockoutText(i.lockoutSeconds), weight: 500 }, placeholder: STRINGS.placeholder, fill: "rest", ring: "none", caret: false, slot: { ...slot, caps: false } }
    case "disabled":
      return { line: msg ? { text: msg, weight: 400 } : null, placeholder: STRINGS.placeholder, fill: "rest", ring: "none", caret: false, slot: { ...slot, caps: false } }
  }
}

/** The dots a state shows: typing and checking keep them; a failure zeroes the buffer; the rest are empty. */
export function shownChars(state: LockState, chars: number): number {
  return state === "typing" || state === "checking" ? Math.max(0, Math.floor(chars)) : 0
}

/** The shake's offset at `t` ms (0 at both ends; peaks ≈ 10, −7, 4.5, \u2026). */
export function shakeAt(t: number): number {
  const { amp, ms, osc } = LOCK.shake
  if (t <= 0 || t >= ms) return 0
  const u = t / ms
  return amp * Math.exp(-3.2 * u) * Math.sin(2 * Math.PI * osc * u)
}

// --- the scrim --------------------------------------------------------------

/** The scrim's alpha pair (text side, subject side) per direction and polarity, before the solver raises it. */
export function scrimPair(variant: LockVariant, light: boolean): [number, number] {
  switch (variant) {
    case "editorial":
      return light ? [0.3, 0.1] : [0.55, 0.25]
    case "hero":
      return light ? [0.3, 0.3] : [0.55, 0.55]
    case "card":
      return light ? [0.2, 0.2] : [0.45, 0.45]
    case "column":
      return light ? [0.12, 0.12] : [0.3, 0.3]
  }
}

/** `fill` at alpha `a` over [r, g, b] (scootui's blend: rounded, per channel). */
export function overRgb(fill: [number, number, number], a: number, under: [number, number, number]): [number, number, number] {
  const k = Math.round(a * 255)
  return [0, 1, 2].map((i) => Math.floor((fill[i]! * k + under[i]! * (255 - k) + 127) / 255)) as [number, number, number]
}

export const hexRgb = (hex: string): [number, number, number] => {
  const n = parseInt(hex.slice(1), 16)
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255]
}
const rgbHex = (c: [number, number, number]) => "#" + c.map((v) => v.toString(16).padStart(2, "0")).join("")

/**
 * The scrim solver (the brief's §1.1): start at `base` and raise the alpha
 * in 0.05 steps until `ink` reaches `ratio` over every sample of the text
 * column (the blurred picture's pixels there, as [r, g, b]), capped at 0.8.
 * No samples (no picture): `base` unchanged.
 */
export function solveScrim(base: number, scrim: string, ink: string, samples: [number, number, number][], ratio = 4.5, cap = 0.8): number {
  const fill = hexRgb(scrim)
  let a = base
  const ok = (alpha: number) => samples.every((s) => contrastRatio(ink, rgbHex(overRgb(fill, alpha, s))) >= ratio)
  while (a < cap - 1e-9 && !ok(a)) a = Math.min(cap, Math.round((a + 0.05) * 100) / 100)
  return a
}

/** The worst ratio `ink` reaches over `samples` under the scrim at `alpha` (Infinity with no samples). */
export function worstRatio(scrim: string, alpha: number, ink: string, samples: [number, number, number][]): number {
  const fill = hexRgb(scrim)
  return samples.reduce((w, s) => Math.min(w, contrastRatio(ink, rgbHex(overRgb(fill, alpha, s)))), Infinity)
}

/** The scrim's horizontal profile for the editorial direction: the text side's alpha until 38 % across, easing to the subject side's by 72 %. */
export function scrimStops(side: "left" | "right" | "center", text: number, subject: number): { at: number; a: number }[] {
  if (side === "center" || text === subject) return [{ at: 0, a: text }, { at: 1, a: text }]
  const stops = [
    { at: 0, a: text },
    { at: 0.38, a: text },
    { at: 0.55, a: text + (subject - text) * 0.6 },
    { at: 0.72, a: subject },
    { at: 1, a: subject },
  ]
  return side === "left" ? stops : stops.map((s) => ({ at: 1 - s.at, a: s.a })).reverse()
}

/** The initial on the avatar disc: the display name's first letter, upper-cased; "?" for none. */
export function initialOf(name: string): string {
  const first = [...name.trim()][0]
  return first ? first.toLocaleUpperCase() : "?"
}

/** The big clock's text: the bar's time with any am/pm suffix dropped (the date carries the day). */
export function clockText(time: string): string {
  return time.replace(/\s*[ap]\.?\s?m\.?$/i, "").trim()
}
