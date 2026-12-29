// The lock and greeter backdrop as numbers (brief §1.1): the scrim's
// gradient across the output, the accent glow behind the clock, the
// bake-time scrim solver, and the contrast of each text against what is
// actually composited behind it. Pure (pixels in, numbers out), so the
// tests run them on synthetic pixels and the showcase on the real blurred
// wallpaper.
//
// Natively the backdrop is baked once per output into a persistent buffer
// (scootbg's blurred picture, the scrim and the glow); the solver runs
// once at that bake. Here the showcase samples the wallpaper the page drew.

import { contrastRatio, parseHex, toHex } from "../../tokens/color"
import { GLOW_DARK, GLOW_DITHER, GLOW_LIGHT, GLOW_STOPS as STOPS_PERMILLE, SCRIM_CAP, SCRIM_DARK, SCRIM_HIGH_CONTRAST, SCRIM_HOLD_PERMILLE, SCRIM_LIGHT, SCRIM_REACH_PERMILLE, SCRIM_STEP } from "../../tokens/auth"

export type Side = "left" | "right" | "center"

/** RGBA pixels, row-major (ImageData's shape, without the DOM). */
export interface Pixels {
  width: number
  height: number
  data: ArrayLike<number>
}

/** The scrim's alphas (0..1) behind the text column and over the subject. */
export interface ScrimAlphas {
  text: number
  subject: number
  /** How far from the text side the text alpha holds, a fraction of the width (absent: SCRIM_HOLD). */
  hold?: number
  /** The look has no contrast to spare over this wallpaper: no glow, and the colon and the hint in full `foreground`. */
  full?: boolean
  /** The hint in full `foreground`: at 86 % it would not read 4.5:1 here. */
  hint?: boolean
}

/** Where the gradient holds the text alpha, and where it reaches the subject's, as fractions of the width from the text side. */
export const SCRIM_HOLD = SCRIM_HOLD_PERMILLE / 1000
export const SCRIM_REACH = SCRIM_REACH_PERMILLE / 1000

/** The brief's starting scrim for a polarity (alphas 0..1). */
export function defaultScrim(dark: boolean): ScrimAlphas {
  const s = dark ? SCRIM_DARK : SCRIM_LIGHT
  return { text: s.text / 255, subject: s.subject / 255 }
}

/** The scrim's alpha at `x` (0..1 across the output) for a text column on `side`. */
export function scrimAt(x: number, side: Side, s: ScrimAlphas, highContrast = false): number {
  if (highContrast) return SCRIM_HIGH_CONTRAST / 255
  if (side === "center") return s.text
  const from = side === "left" ? x : 1 - x
  const hold = s.hold ?? SCRIM_HOLD
  if (from <= hold) return s.text
  if (from >= SCRIM_REACH) return s.subject
  const t = (from - hold) / (SCRIM_REACH - hold)
  return s.text + (s.subject - s.text) * t
}

/** The scrim as a CSS background for an output box. */
export function scrimCss(bg: string, side: Side, s: ScrimAlphas, highContrast = false): string {
  const { r, g, b } = parseHex(bg)
  const c = (alpha: number) => `rgb(${r} ${g} ${b} / ${alpha.toFixed(3)})`
  if (highContrast || side === "center") return c(scrimAt(0, side, s, highContrast))
  const dir = side === "left" ? "90deg" : "270deg"
  const hold = s.hold ?? SCRIM_HOLD
  return `linear-gradient(${dir}, ${c(s.text)} 0%, ${c(s.text)} ${hold * 100}%, ${c(s.subject)} ${Math.max(SCRIM_REACH, hold) * 100}%, ${c(s.subject)} 100%)`
}

/** The glow behind the clock: center and radius in output px. */
export interface Glow {
  x: number
  y: number
  r: number
}

/** The glow's alpha (0..1) for a polarity. */
export const glowAlpha = (dark: boolean) => (dark ? GLOW_DARK : GLOW_LIGHT) / 255

/** The glow's share of its alpha at `t` (0 center, 1 edge): a soft shoulder, then a long tail. */
export const GLOW_STOPS: [number, number][] = STOPS_PERMILLE.map(([t, k]) => [t / 1000, k / 1000])
export function glowFalloff(t: number): number {
  if (t <= 0) return 1
  if (t >= 1) return 0
  for (let i = 1; i < GLOW_STOPS.length; i++) {
    const [t1, a1] = GLOW_STOPS[i]!
    const [t0, a0] = GLOW_STOPS[i - 1]!
    if (t <= t1) return a0 + ((a1 - a0) * (t - t0)) / (t1 - t0)
  }
  return 0
}

/** The glow as a CSS background. */
export function glowCss(accent: string, glow: Glow, dark: boolean): string {
  const { r, g, b } = parseHex(accent)
  const a = glowAlpha(dark)
  const stops = GLOW_STOPS.map(([t, k]) => `rgb(${r} ${g} ${b} / ${(a * k).toFixed(3)}) ${Math.round(t * 100)}%`).join(", ")
  return `radial-gradient(circle ${Math.round(glow.r)}px at ${Math.round(glow.x)}px ${Math.round(glow.y)}px, ${stops})`
}

/** `top` at `alpha` over `under` (straight alpha, unrounded). */
function over(top: [number, number, number], alpha: number, under: [number, number, number]): [number, number, number] {
  return [top[0] * alpha + under[0] * (1 - alpha), top[1] * alpha + under[1] * (1 - alpha), top[2] * alpha + under[2] * (1 - alpha)]
}

/** `accent` at the glow's alpha `a` over `under`, at both ends of its dither (blood/scootui/draw/bake.blood's `lift`): the pixels around lie between. */
export function litEnds(accent: [number, number, number], a: number, under: [number, number, number]): [number, number, number][] {
  if (a <= 0) return [under]
  const lit = over(accent, a, under)
  return [GLOW_DITHER.least, GLOW_DITHER.most].map((dot) => lit.map((v) => Math.max(0, Math.min(255, Math.round(v + dot)))) as [number, number, number])
}

const rgb = (hex: string): [number, number, number] => {
  const p = parseHex(hex)
  return [p.r, p.g, p.b]
}
const hexOf = (c: [number, number, number]) => toHex({ r: Math.round(c[0]), g: Math.round(c[1]), b: Math.round(c[2]) })

/** A backdrop to judge texts on: {@link backdropAt} says what it shows at pixel (`px`, `py`) of `img` (scaled to an output `w` wide): the wallpaper, the scrim, and the glow at both ends of its dither. */
export interface Composite {
  img: Pixels
  /** Output size the image stands for. */
  w: number
  h: number
  bg: string
  side: Side
  scrim: ScrimAlphas
  highContrast?: boolean
  accent?: string
  glow?: Glow | null
  dark: boolean
}

export function backdropAt(c: Composite, ox: number, oy: number): [number, number, number][] {
  const { img } = c
  const ix = Math.max(0, Math.min(img.width - 1, Math.floor((ox / c.w) * img.width)))
  const iy = Math.max(0, Math.min(img.height - 1, Math.floor((oy / c.h) * img.height)))
  const i = (iy * img.width + ix) * 4
  let px: [number, number, number] = [img.data[i]!, img.data[i + 1]!, img.data[i + 2]!]
  px = over(rgb(c.bg), scrimAt(ox / c.w, c.side, c.scrim, c.highContrast), px)
  if (c.glow && c.accent && !c.highContrast) {
    const d = Math.hypot(ox - c.glow.x, oy - c.glow.y)
    return litEnds(rgb(c.accent), glowAlpha(c.dark) * glowFalloff(d / c.glow.r), px)
  }
  return [px]
}

/** A rect in output px. */
export interface Rect {
  x: number
  y: number
  w: number
  h: number
}

/**
 * The least contrast `ink` (at `inkAlpha`, over `fill` at `fillAlpha` when
 * the text sits on a surface) reaches over the backdrop inside `rect`,
 * sampled on a grid of at most `n`×`n` points; and where.
 */
export function worstIn(c: Composite, rect: Rect, ink: string, inkAlpha = 1, fill?: { color: string; alpha: number }, n = 12): { ratio: number; at: string } {
  let worst = Infinity
  let at = "#000000"
  const cols = Math.max(1, Math.min(n, Math.ceil(rect.w / 4)))
  const rows = Math.max(1, Math.min(n, Math.ceil(rect.h / 4)))
  for (let j = 0; j < rows; j++)
    for (let i = 0; i < cols; i++) {
      const ox = rect.x + ((i + 0.5) * rect.w) / cols
      const oy = rect.y + ((j + 0.5) * rect.h) / rows
      for (let under of backdropAt(c, ox, oy)) {
        if (fill) under = over(rgb(fill.color), fill.alpha, under)
        const text = inkAlpha >= 1 ? rgb(ink) : over(rgb(ink), inkAlpha, under)
        const ratio = contrastRatio(hexOf(text), hexOf(under))
        if (ratio < worst) {
          worst = ratio
          at = hexOf(under)
        }
      }
    }
  return { ratio: worst === Infinity ? 21 : worst, at }
}

/**
 * The solver's next try after `s`, for text that ends at `end` (a fraction
 * of the width from its side), or null when there is none: SCRIM_STEP more
 * up to SCRIM_CAP, then high contrast's SCRIM_HIGH_CONTRAST, then the text
 * alpha held to the text's end. A look that still does not read has no
 * contrast to spare: it gives up the glow and the paler inks (`full`) and
 * tries again from `start`, now up to 1, where the picture is hidden there. As
 * scootlock and scootgreet do (blood/scootui/draw/bake.blood).
 */
export function stronger(s: ScrimAlphas, end: number, start: ScrimAlphas): ScrimAlphas | null {
  const text = Math.round(s.text * 255)
  if (text >= 255) return null
  if (text >= SCRIM_HIGH_CONTRAST && (s.hold ?? SCRIM_HOLD) < end) return { ...s, hold: Math.min(1, end) }
  if (text >= SCRIM_HIGH_CONTRAST && !s.full) return { ...start, full: true }
  const next = text >= SCRIM_HIGH_CONTRAST ? Math.min(255, text + SCRIM_STEP) : text >= SCRIM_CAP ? SCRIM_HIGH_CONTRAST : Math.min(SCRIM_CAP, text + SCRIM_STEP)
  return { ...s, text: next / 255 }
}

/**
 * The bake-time solver: the text column's alpha, raised from the look's
 * start in SCRIM_STEP steps until `fg` reads 4.5:1 at the worst sample in
 * `column`, by the steps of {@link stronger}. `reached` false when `fg`
 * does not read on the look's own `background` either.
 */
export function solveScrim(c: Omit<Composite, "scrim">, start: ScrimAlphas, column: Rect, fg: string, need = 4.5): { scrim: ScrimAlphas; worst: number; reached: boolean } {
  const end = (c.side === "right" ? c.w - column.x : column.x + column.w) / c.w
  let scrim: ScrimAlphas = { ...start }
  for (;;) {
    const { ratio } = worstIn({ ...c, scrim, glow: scrim.full ? null : c.glow }, column, fg)
    if (ratio >= need) return { scrim, worst: ratio, reached: true }
    const next = stronger(scrim, end, start)
    if (!next) return { scrim, worst: ratio, reached: false }
    scrim = next
  }
}
