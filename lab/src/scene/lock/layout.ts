// scootlock's lock screen: geometry, the field's states and strings, text
// fitting and the scrim solver. Pure, so tests pin the numbers and the
// native client ports them one to one. The spec is https://linear.app/yackey-labs/document/scootlock-visual-spec-558ee2f78234;
// the UX brief behind it is https://linear.app/yackey-labs/document/lock-screen-and-greeter-ux-brief-for-the-scootui-input-components-d8bf3b337bdf
// (directions A, B, C in its §2, the strings in its §4, the motion in §5).
//
// Nothing here reads the session: the lock shows the wallpaper (pre-blurred),
// the time, the user and the field, never a window, a notification, an app
// name or a media title.

import { contrastRatio } from "../../tokens/color"
import { glowFalloff, litEnds, stronger, type ScrimAlphas } from "../auth/backdrop"
import {
  GLOW_CENTER_PCT,
  GLOW_DARK,
  GLOW_LIGHT,
  GLOW_RADIUS_PCT,
  SCRIM_DARK,
  SCRIM_HOLD_PERMILLE,
  SCRIM_LIGHT,
  SCRIM_REACH_PERMILLE,
  SCRIM_STEP,
} from "../../tokens/auth"

/**
 * The layouts mocked in the lab. `editorial` (the brief's direction C) is the
 * default and falls back to `hero` (direction B) on its own; `card`
 * (direction A) and `column` (the lock as one column of the strip) are kept
 * for comparison.
 */
export const LOCK_VARIANTS = ["editorial", "hero", "card", "column"] as const
export type LockVariant = (typeof LOCK_VARIANTS)[number]

/** The password field's states (the input-components session's names). */
export const LOCK_STATES = ["idle", "typing", "checking", "failed", "lockout", "disabled"] as const
export type LockState = (typeof LOCK_STATES)[number]

/** Which output the mock shows: the one with the field, or any other. */
export type LockOutput = "focused" | "other"

/** Where the wallpaper's subject sits (a scene's `composition`), or unknown. */
export type Composition = "left" | "center" | "right" | null

/** Fixed sizes, logical px (the brief's §1 and §2). `compact` applies below 900 px of output height, `small` below 720. */
export const LOCK = {
  /** The clock: `H × 0.15` on the 8 px step, held to 72..200; below 720 px of height `H × 0.12`, at least 48. */
  clock: { ratio: 0.15, min: 72, max: 200, step: 8, smallRatio: 0.12, smallMin: 48, tracking: -0.02, weightDark: 300, weightLight: 400, colonAlpha: 0.7 },
  /** Below this output height the date joins the clock's line ("14:07 · Tue, Dec 1"). */
  smallBelow: 720,
  /** The editorial kicker: the date in capitals above the clock, in full foreground (the auth kit's Clock). */
  kicker: { size: 13, line: 16, weight: 600, tracking: 0.08, alpha: 1 },
  /** The date under a centered clock: `clock × 0.14`, weight 500; merged onto the clock's line on small outputs at `merged` px. */
  date: { ratio: 0.14, weight: 500, gap: 8, merged: 16, mergedGap: 16 },
  /** Avatar diameters; the initials at 0.40 of the diameter (the brief's §1.9). */
  avatar: { large: 64, compact: 56, small: 40, letter: 0.4 },
  name: { size: 20, line: 24, weight: 500, gap: 12, toField: 16 },
  field: { width: 360, height: 48, compactWidth: 320, compactHeight: 44, dot: 8, step: 14, caret: 2, padX: 18, slot: 16, slotGap: 8, fade: 24 },
  /** The rest field's fill, as a fraction of its full alpha. */
  restFill: 0.4,
  /** The focus ring: width, offset outside the control, and the halo outside it. */
  ring: { width: 2, offset: 2, halo: 1, haloAlpha: 0.6, glow: 6, glowAlpha: 0.35 },
  /** The message row: two lines reserved, so the field never moves and a PAM sentence fits. */
  message: { size: 14, line: 20, lines: 2, gap: 12 },
  /** Editorial: the text column's left edge, a share of the width (capped), and its width past the field. */
  editorial: { x: 0.08, xMax: 240, top: 0.46, minAspect: 1.25, extra: 80 },
  /** How far the avatar and the name rise for a label above the field (the login screen's; layout.rs LABEL_RISE). */
  labelRise: 8,
  /** Nothing comes nearer the output's bottom (or top) edge than this. */
  margin: 24,
  hero: { clockTop: 0.26, userTop: 0.6 },
  card: { width: 440, compactWidth: 400, pad: 32, top: 0.46, clockTop: 0.16 },
  column: { widthFraction: 1 / 3, minWidth: 440, pad: 48 },
  /** The failed shake: A · e^(−3.2 t/T) · sin(6π t/T). */
  shake: { amp: 10, ms: 360, osc: 3 },
  busy: { delayMs: 300, minMs: 400, stillMs: 10_000 },
  /** The glow behind the clock (the auth kit's tokens): accent at this alpha (dark, light), radius × clock width, centre down the clock. */
  glow: { alphaDark: GLOW_DARK / 255, alphaLight: GLOW_LIGHT / 255, radius: GLOW_RADIUS_PCT / 100, center: GLOW_CENTER_PCT / 100 },
} as const

/** Is an output `h` logical px tall small (the date joins the clock's line)? */
export const isSmall = (h: number) => h < LOCK.smallBelow

/** The clock's size on an output `h` logical px tall. */
export function clockPx(h: number): number {
  const c = LOCK.clock
  if (isSmall(h)) return Math.max(c.smallMin, Math.round((h * c.smallRatio) / c.step) * c.step)
  const raw = Math.round((h * c.ratio) / c.step) * c.step
  return Math.max(c.min, Math.min(c.max, raw))
}

/** The variant actually drawn: editorial falls back to hero on a narrow output or a centred subject. */
export function effectiveVariant(v: LockVariant, w: number, h: number, composition: Composition): LockVariant {
  if (v !== "editorial") return v
  if (w / h < LOCK.editorial.minAspect || composition === "center") return "hero"
  return v
}

/** `[apps.scootlock] text-side`: the look's own choice of the lock's text side (`center`: hero). */
export const TEXT_SIDES = ["left", "right", "center"] as const
export type TextSideKey = (typeof TEXT_SIDES)[number]

/**
 * Where the lock takes the wallpaper's subject to be, in scootlock's order
 * (the spec's "Where the subject is"): the look's own `[apps.scootlock]
 * text-side` (read as the subject the text sits opposite), else the worn
 * scene's composition (absent: right), else unknown (the text takes the
 * left). Natively `scoot look apply` resolves this into greet.toml's
 * `text-side` (scoot_look::scene::text_side). A photo over the look has no
 * known subject only with `photoAware`, the lab-only half of the
 * `lock-subject-side` gap: scootlock cannot tell a `scootbg set` photo from
 * the look's own picture, so natively it keeps the look's side.
 */
export function lockSubject(
  key: unknown,
  scene: { composition?: "left" | "center" | "right" } | null,
  photo: boolean,
  photoAware: boolean,
): Composition {
  if (key === "left") return "right"
  if (key === "right") return "left"
  if (key === "center") return "center"
  if (photo && photoAware) return null
  return scene ? (scene.composition ?? "right") : null
}

/**
 * What the lock draws once the fidelity gate has had its say. scootlock
 * draws editorial with its text opposite the subject ({@link lockSubject}),
 * hero for a centred subject or on an output narrower than 1.25:1
 * (layout.rs `editorial`), and neither `card` nor `column`: those are the
 * `lock-directions` gap.
 */
export function lockChoice(
  v: LockVariant,
  w: number,
  h: number,
  composition: Composition,
  fx: { directions: boolean },
): { variant: LockVariant; composition: Composition } {
  const asked = fx.directions || v === "hero" ? v : "editorial"
  return { variant: effectiveVariant(asked, w, h, composition), composition }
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
  /**
   * The date: the editorial kicker (capitals, above the clock), the line
   * under a centred clock, or `merged` onto the clock's own line on a small
   * output (drawn after the time, on its baseline).
   */
  date: TextBox & { kind: "kicker" | "below" | "merged" }
  /** The glow behind the clock: centre and radius. */
  glow: { x: number; y: number; r: number }
  /** A frosted surface (card, column), or none. */
  panel: (Rect & { radius: number }) | null
  avatar: (Rect & { letter: number }) | null
  /** The name, and the width it is ellipsized to. */
  name: (TextBox & { w: number }) | null
  field: (Rect & { radius: number }) | null
  /** The message row: `lines` lines of `line` px, wrapped to `w`. */
  message: (Rect & { size: number; line: number; lines: number; align: Align }) | null
  /** The text column's rect: where the scrim solver samples the backdrop. */
  column: Rect
}

/** The clock's ink width, estimated: tabular digits at 0.62 em and a colon at 0.32 em (natively measured from the face). */
export const clockWidth = (text: string, size: number) =>
  Math.round([...text].reduce((w, ch) => w + (ch === ":" ? 0.32 : 0.62), 0) * size)

/** The merged date's width, estimated at 0.55 em a character (natively measured). */
export const mergedDateWidth = (date: string) => Math.round([...date].length * LOCK.date.merged * 0.55)

/**
 * The layout for `variant` (already effective) on a `w` x `h` output. On an
 * `other` output only the date and clock are drawn: the field is on the
 * output with input, and moves to whichever output the pointer enters.
 */
export function lockLayout(
  variant: LockVariant,
  w: number,
  h: number,
  opts: { output?: LockOutput; composition?: Composition; radius?: number; time?: string; shortDate?: string } = {},
): LockLayout {
  const L = LOCK
  const focused = (opts.output ?? "focused") === "focused"
  const compact = h < 900
  const small = isSmall(h)
  const cs = clockPx(h)
  const clockLine = cs
  const fw = compact ? L.field.compactWidth : L.field.width
  const fh = compact ? L.field.compactHeight : L.field.height
  const time = opts.time ?? "14:07"
  const timeW = clockWidth(time, cs)
  // On a small output the date rides on the clock's line, so the line is that much wider.
  const cw = small ? timeW + L.date.mergedGap + mergedDateWidth(opts.shortDate ?? "· Tue, Dec 1") : timeW
  const dateSize = small ? L.date.merged : Math.round(cs * L.date.ratio)
  const dateLine = Math.round(dateSize * 1.3)
  const msg = L.message
  const msgH = msg.line * msg.lines
  const m = L.margin
  const glowAt = (cx: number, top: number) => ({ x: cx, y: top + Math.round(cs * L.glow.center), r: Math.round(timeW * L.glow.radius) })
  // The merged date sits on the clock's baseline: about 0.86 of the clock's line box down, less the date's ascent.
  const mergedY = (clockTop: number) => clockTop + Math.round(cs * 0.86) - Math.round(dateLine * 0.8)

  if (variant === "editorial") {
    const side = textSide(opts.composition ?? null)
    const inset = Math.min(L.editorial.xMax, Math.round((w * L.editorial.x) / 8) * 8)
    const x = side === "left" ? inset : w - inset
    const align: Align = side
    const colW = Math.max(fw, Math.min(Math.max(fw + L.editorial.extra, cw), Math.floor(w / 2) - inset))
    const left = side === "left" ? x : x - fw
    const colLeft = side === "left" ? x : x - colW
    const av = L.avatar.small
    // The column top to bottom, from its top.
    const kickerH = small ? 0 : L.kicker.line + Math.round(cs * 0.12)
    const userDy = kickerH + clockLine + Math.round(cs * 0.4)
    const fieldDy = userDy + av + 24
    const msgDy = fieldDy + fh + msg.gap
    const height = focused ? msgDy + msgH : kickerH + clockLine
    // At 46 % of the height, raised as far as the column needs to keep the margin.
    const top = Math.max(m, Math.min(Math.round(h * L.editorial.top), h - m - height))
    const clockTop = top + kickerH
    const nameX = side === "left" ? x + av + L.name.gap : x - av - L.name.gap
    return {
      variant,
      side,
      // A right-side merged line ends with the date: the time moves left by the date's width.
      clock: { x: small && side === "right" ? x - (cw - timeW) : x, y: clockTop, size: cs, line: clockLine, align },
      date: small
        ? { x: side === "left" ? x + timeW + L.date.mergedGap : x, y: mergedY(clockTop), size: dateSize, line: dateLine, align, kind: "merged" }
        : { x, y: top, size: L.kicker.size, line: L.kicker.line, align, kind: "kicker" },
      glow: glowAt(side === "left" ? x + Math.round(timeW / 2) : x - (small ? cw - timeW : 0) - Math.round(timeW / 2), clockTop),
      panel: null,
      avatar: focused ? { x: side === "left" ? x : x - av, y: top + userDy, w: av, h: av, letter: Math.round(av * L.avatar.letter) } : null,
      name: focused ? { x: nameX, y: top + userDy + Math.round((av - L.name.line) / 2), size: L.name.size, line: L.name.line, align, w: colW - av - L.name.gap } : null,
      field: focused ? { x: left, y: top + fieldDy, w: fw, h: fh, radius: Math.floor(fh / 2) } : null,
      message: focused ? { x: colLeft, y: top + msgDy, w: colW, h: msgH, size: msg.size, line: msg.line, lines: msg.lines, align } : null,
      column: { x: colLeft, y: top, w: colW, h: height },
    }
  }

  // The centred directions share one stack under the clock: avatar, name, field, message.
  const cx = Math.floor(w / 2)
  const av = compact ? L.avatar.compact : L.avatar.large
  const msgW = Math.min(fw + L.editorial.extra, w - 2 * m)
  const userStack = (top: number) => {
    const nameTop = top + av + L.name.gap
    const fieldTop = nameTop + L.name.line + L.name.toField
    const msgTop = fieldTop + fh + msg.gap
    return {
      avatar: { x: cx - Math.floor(av / 2), y: top, w: av, h: av, letter: Math.round(av * L.avatar.letter) },
      name: { x: cx, y: nameTop, size: L.name.size, line: L.name.line, align: "center" as Align, w: msgW },
      field: { x: cx - Math.floor(fw / 2), y: fieldTop, w: fw, h: fh, radius: Math.floor(fh / 2) },
      message: { x: cx - Math.floor(msgW / 2), y: msgTop, w: msgW, h: msgH, size: msg.size, line: msg.line, lines: msg.lines, align: "center" as Align },
      bottom: msgTop + msgH,
    }
  }
  const stackH = userStack(0).bottom
  const clockBlock = clockLine + (small ? 0 : L.date.gap + dateLine)
  const centred = (clockTop: number) => ({
    clock: { x: cx, y: clockTop, size: cs, line: clockLine, align: "center" as Align },
    date: small
      ? { x: cx + Math.round(timeW / 2) + L.date.mergedGap, y: mergedY(clockTop), size: dateSize, line: dateLine, align: "left" as Align, kind: "merged" as const }
      : { x: cx, y: clockTop + clockLine + L.date.gap, size: dateSize, line: dateLine, align: "center" as Align, kind: "below" as const },
    glow: glowAt(cx, clockTop),
  })
  // On a small output the merged line is centred as a whole: the time shifts left by half the date's width.
  const shiftForMerged = <T extends ReturnType<typeof centred>>(c: T): T => {
    if (!small) return c
    const d = Math.round((cw - timeW) / 2)
    return { ...c, clock: { ...c.clock, x: c.clock.x - d }, date: { ...c.date, x: c.date.x - d }, glow: { ...c.glow, x: c.glow.x - d } }
  }
  const none = { avatar: null, name: null, field: null, message: null }
  const pick = (s: ReturnType<typeof userStack>) => (focused ? { avatar: s.avatar, name: s.name, field: s.field, message: s.message } : none)
  const textCol = (top: number, bottom: number) => {
    const wd = Math.max(msgW, cw)
    return { x: cx - Math.floor(wd / 2), y: top, w: wd, h: bottom - top }
  }

  if (variant === "hero") {
    const userTop = Math.max(m, Math.min(Math.round(h * L.hero.userTop), h - m - stackH))
    const clockTop = Math.max(m, Math.min(Math.round(h * L.hero.clockTop), userTop - 32 - clockBlock))
    const s = userStack(userTop)
    return { variant, side: "center", ...shiftForMerged(centred(clockTop)), panel: null, ...pick(s), column: textCol(clockTop, focused ? s.bottom : clockTop + clockBlock) }
  }
  if (variant === "card") {
    const pad = L.card.pad
    const cardW = compact ? L.card.compactWidth : L.card.width
    const cardH = stackH + 2 * pad
    const cardTop = Math.max(m, Math.min(Math.round(h * L.card.top), h - m - cardH))
    const s = userStack(cardTop + pad)
    const clockTop = Math.max(m, Math.min(Math.round(h * L.card.clockTop), cardTop - 32 - clockBlock))
    const panel = { x: cx - Math.floor(cardW / 2), y: cardTop, w: cardW, h: cardH, radius: opts.radius ?? 16 }
    return { variant, side: "center", ...shiftForMerged(centred(clockTop)), panel: focused ? panel : null, ...pick(s), column: textCol(clockTop, clockTop + clockBlock) }
  }
  // column: one column of the strip, a third of the output, the layout gap
  // (12) from top and bottom, the look's radius; the clock in its top, the
  // user and field at its foot.
  const gap = 12
  const colW = Math.max(L.column.minWidth, Math.floor(w * L.column.widthFraction))
  const panel = { x: cx - Math.floor(colW / 2), y: gap, w: colW, h: h - 2 * gap, radius: opts.radius ?? 16 }
  const userTop = panel.y + panel.h - L.column.pad - stackH
  const clockTop = Math.max(m, Math.min(Math.round(h * 0.2), userTop - 32 - clockBlock))
  const s = userStack(userTop)
  return { variant, side: "center", ...shiftForMerged(centred(clockTop)), panel: focused ? panel : null, ...pick(s), column: textCol(clockTop, clockTop + clockBlock) }
}

// --- text fitting -----------------------------------------------------------

/** The most graphemes any drawn string keeps before it is measured (a bound on work, never reached by real text). */
export const TEXT_MAX = 512

/** The grapheme clusters of `s` (user-perceived characters: a flag, an emoji with modifiers, a letter with combining marks). */
export function graphemes(s: string): string[] {
  const Seg = (Intl as unknown as { Segmenter?: new (l?: string, o?: { granularity: string }) => { segment(s: string): Iterable<{ segment: string }> } }).Segmenter
  if (Seg) return [...new Seg(undefined, { granularity: "grapheme" }).segment(s)].map((x) => x.segment)
  return [...s]
}

/** A width function: logical px of `s` in the element's face and size. */
export type Measure = (s: string) => number

/** An estimate for tests and for a page with no canvas: `em` per grapheme at `size` px. */
export const estimate = (size: number, em = 0.55): Measure => (s) => graphemes(s).length * size * em

const ELLIPSIS = "\u2026"

/** `text` on one line no wider than `width`: whole graphemes, an ellipsis when cut. */
export function fitLine(text: string, width: number, measure: Measure): string {
  if (measure(text) <= width) return text
  const g = graphemes(text).slice(0, TEXT_MAX)
  let lo = 0
  let hi = g.length
  // The longest prefix that fits with the ellipsis after it.
  while (lo < hi) {
    const mid = Math.ceil((lo + hi) / 2)
    if (measure(g.slice(0, mid).join("").trimEnd() + ELLIPSIS) <= width) lo = mid
    else hi = mid - 1
  }
  return lo > 0 ? g.slice(0, lo).join("").trimEnd() + ELLIPSIS : ""
}

// --- the scrim --------------------------------------------------------------

/** The scrim's alpha pair (text side, subject side) per direction and polarity, before the solver raises it: the auth kit's for editorial and hero. */
export function scrimPair(variant: LockVariant, light: boolean): [number, number] {
  const s = light ? SCRIM_LIGHT : SCRIM_DARK
  switch (variant) {
    case "editorial":
      return [s.text / 255, s.subject / 255]
    case "hero":
      return [s.text / 255, s.text / 255]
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
export const rgbHex = (c: [number, number, number]) => "#" + c.map((v) => v.toString(16).padStart(2, "0")).join("")

/** The scrim's horizontal profile: the text side's alpha to 36 % across, falling linearly to the subject side's at 72 % (the auth kit's SCRIM_HOLD and SCRIM_REACH), or held to `hold`. */
export function scrimStops(side: "left" | "right" | "center", text: number, subject: number, hold = SCRIM_HOLD_PERMILLE / 1000): { at: number; a: number }[] {
  if (side === "center" || text === subject) return [{ at: 0, a: text }, { at: 1, a: text }]
  const stops = [
    { at: 0, a: text },
    { at: hold, a: text },
    { at: Math.max(SCRIM_REACH_PERMILLE / 1000, hold), a: subject },
    { at: 1, a: subject },
  ]
  return side === "left" ? stops : stops.map((s) => ({ at: 1 - s.at, a: s.a })).reverse()
}

/** The scrim's alpha at `x` (0..1 across the output), linear between stops. */
export function alphaAt(stops: { at: number; a: number }[], x: number): number {
  if (x <= stops[0]!.at) return stops[0]!.a
  for (let i = 1; i < stops.length; i++) {
    const a = stops[i - 1]!
    const b = stops[i]!
    if (x <= b.at) return b.at === a.at ? b.a : a.a + ((b.a - a.a) * (x - a.at)) / (b.at - a.at)
  }
  return stops[stops.length - 1]!.a
}

/** One sample of the blurred picture under the text column: its x across the output and y down it (0..1), its color, and the glow's alpha over it. */
export interface Sample {
  x: number
  y?: number
  lit?: number
  rgb: [number, number, number]
}

/** An ink the solver holds: `foreground` at `alpha` over the scrimmed backdrop, needing `ratio`. */
export interface Ink {
  alpha: number
  ratio: number
}

/**
 * The inks the text column draws: the full foreground (the time, the
 * kicker, the date, the name, the message: 4.5:1) and the colon, large
 * text at 70 % (3:1).
 */
export function solverInks(_variant: LockVariant): Ink[] {
  return [
    { alpha: LOCK.clock.colonAlpha, ratio: 3 },
    { alpha: 1, ratio: 4.5 },
  ]
}

/** `samples` with the glow over each: `alpha` is the glow's at its centre. */
export function litBy(samples: Sample[], glow: { x: number; y: number; r: number }, alpha: number, w: number, h: number): Sample[] {
  return samples.map((s) => ({ ...s, lit: alpha * glowFalloff(Math.hypot(s.x * w - glow.x, (s.y ?? 0) * h - glow.y) / glow.r) }))
}

/** The worst ratio over `samples` for `ink` under the scrim profile `stops` and, with `accent`, the glow (Infinity with no samples). */
export function worstRatio(scrim: string, fg: string, stops: { at: number; a: number }[], ink: Ink, samples: Sample[], accent?: string): number {
  const f = hexRgb(fg)
  let worst = Infinity
  for (const under of grounds(scrim, stops, samples, accent)) {
    const inkRgb = ink.alpha >= 1 ? f : overRgb(f, ink.alpha, under)
    worst = Math.min(worst, contrastRatio(rgbHex(inkRgb), rgbHex(under)))
  }
  return worst
}

/** Where a message may stand, said or not: five rows under the field natively (two of what matters most, the Caps Lock line, two more); `rows` of them. */
export const messageRows = (lay: LockLayout, rows: number): Rect | null =>
  lay.field && lay.message ? { x: lay.field.x, y: lay.message.y, w: lay.field.w, h: rows * lay.message.line } : null

/** Whether a hint at `alpha` would not read 4.5:1 over one of `under`, with the native bake's 0.05 to spare. */
export const hintFails = (fg: string, alpha: number, under: [number, number, number][]): boolean =>
  under.some((u) => contrastRatio(rgbHex(overRgb(hexRgb(fg), alpha, u)), rgbHex(u)) < 4.55)

/** The picture's pixels as they are under words and controls: under the scrim and, with `accent`, the glow, at both ends of its dither. */
export function grounds(scrim: string, stops: { at: number; a: number }[], samples: Sample[], accent?: string): [number, number, number][] {
  const fill = hexRgb(scrim)
  const light = accent ? hexRgb(accent) : null
  return samples.flatMap((s) => {
    const scrimmed = overRgb(fill, alphaAt(stops, s.x), s.rgb)
    return light && s.lit ? litEnds(light, s.lit, scrimmed) : [scrimmed]
  })
}

/**
 * The weakest plate of `paper` (0..1), from `least` on in SCRIM_STEP steps, on
 * which `ink` reads 4.5:1 over all of `under`; 1 if none does (scootgreet's
 * `weakest`, blood/scootui/draw/control.blood).
 */
export function weakest(ink: string, paper: string, under: [number, number, number][], least: number): number {
  const fill = hexRgb(paper)
  let alpha = Math.round(least * 255)
  // Made stronger for one ground, it may be no more read on over another before it.
  for (let was = -1; alpha !== was; ) {
    was = alpha
    for (const u of under) while (alpha < 255 && contrastRatio(ink, rgbHex(overRgb(fill, alpha / 255, u))) < 4.55) alpha = Math.min(255, alpha + SCRIM_STEP)
  }
  return alpha / 255
}

/**
 * The scrim solver (scootlock's bake, blood/scootui/draw/bake.blood): raise
 * the text side's alpha from `pair`'s by the auth kit's steps
 * ({@link stronger}) until every ink reaches its ratio over every sample,
 * each at the profile's own alpha at that sample's x (an output narrower
 * than 16:9 puts the clock on the ramp). Past high contrast's alpha every
 * ink is the full foreground (`full`), the steps start again, and the alpha
 * holds to `end` if it must, where the text ends (a fraction of the width from its side). With `accent` the
 * glow lies over the samples ({@link litBy}) until `full` gives it up. The
 * subject side keeps its alpha. With no samples (no picture), `pair`.
 */
export function solveScrim(scrim: string, fg: string, side: "left" | "right" | "center", pair: [number, number], inks: Ink[], samples: Sample[], end = 0, accent?: string): ScrimAlphas {
  const start: ScrimAlphas = { text: pair[0], subject: pair[1] }
  let s = start
  for (;;) {
    const stops = scrimStops(side, s.text, Math.min(s.subject, s.text), s.hold)
    if (inks.every((ink) => worstRatio(scrim, fg, stops, s.full ? { ...ink, alpha: 1 } : ink, samples, s.full ? undefined : accent) >= ink.ratio)) return s
    const next = stronger(s, end, start)
    if (!next) return s
    s = next
  }
}

/** The big clock's text: the bar's time with any am/pm suffix dropped (the date carries the day). */
export function clockText(time: string): string {
  return time.replace(/\s*[ap]\.?\s?m\.?$/i, "").trim()
}
