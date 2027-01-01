// The bar and window chrome cross-fading with the wallpaper: two looks'
// colors interpolated in OKLab over the transition's eased progress, each
// surface on its own lead window. Pure (no DOM).
//
// A naive OKLab mix fails between looks of opposite polarity: paper and ink
// pass through the same mid-grey together and text vanishes mid-way (afterglow
// to linen at k = 0.5 is about 1:1). So a color that moves against the
// background (an ink: its OKLab L flips by more than INK_FLIP the other way)
// is not mixed: each frame it is whichever of its two values reads better on
// the background mixed so far. Inks flip when the paper is near mid-grey,
// where either one still holds about 3.5-4.6:1, never less.
//
// Only colors, the [opacity] numbers and the focused ring's glow strength
// (shape.ring-glow, absent is 0: scoot fades focus_ring_glow with the ring
// colors) move. Everything else (fonts, radii, widths, the wallpaper itself)
// is the incoming look's from the first frame, as a `look apply` reload sets
// it at once natively.

import { contrastRatio, hexToOklab, isHex, mixOklab, splitAlpha } from "../tokens/color"
import { resolveLook } from "../tokens/resolve"
import { PALETTE_ROLES, type Look } from "../tokens/schema"
import { windowed, type Kind } from "./field"

/** Subtrees taken whole from the incoming look, never mixed. */
const WHOLE = new Set(["wallpaper-scene"])

/** Whether the number at `path` fades (lerps) rather than taking the incoming look's at once. */
function lerped(path: string[]): boolean {
  return path[0] === "opacity" || (path[0] === "shape" && path[1] === "ring-glow")
}

/** How far (in OKLab L) a color must move against the background to count as an ink. */
export const INK_FLIP = 0.3

interface Paper {
  /** The background mixed so far. */
  now: string
  /** OKLab L change of the background, from to to. */
  dL: number
}

/** Whether a color moving from `a` to `b` is an ink against a background moving by `paper.dL`. */
export function isInk(a: string, b: string, paper: Paper): boolean {
  const dL = hexToOklab(b).L - hexToOklab(a).L
  return Math.abs(dL) > INK_FLIP && Math.abs(paper.dL) > INK_FLIP && Math.sign(dL) !== Math.sign(paper.dL)
}

function mixColor(a: string, b: string, k: number, paper: Paper): string {
  if (k <= 0) return a
  if (k >= 1) return b
  if (isInk(a, b, paper)) return contrastRatio(b, paper.now) >= contrastRatio(a, paper.now) ? b : a
  return mixOklab(a, b, k)
}

function mixValue(from: unknown, to: unknown, k: number, path: string[], paper: Paper): unknown {
  if (isHex(to)) return isHex(from) ? mixColor(from, to, k, paper) : to
  if (typeof to === "number") {
    return lerped(path) && typeof from === "number" ? from + (to - from) * k : to
  }
  if (Array.isArray(to)) return to.map((v, i) => mixValue(Array.isArray(from) ? from[i] : undefined, v, k, [...path, String(i)], paper))
  if (to && typeof to === "object") {
    const out: Record<string, unknown> = {}
    const f = from && typeof from === "object" && !Array.isArray(from) ? (from as Record<string, unknown>) : {}
    for (const [key, v] of Object.entries(to)) out[key] = WHOLE.has(key) ? v : mixValue(Object.prototype.hasOwnProperty.call(f, key) ? f[key] : undefined, v, k, [...path, key], paper)
    return out
  }
  return to
}

/**
 * `to` with every color OKLab-mixed `k` of the way from `from`'s color at
 * the same path (a color `from` lacks is `to`'s at once; an ink is
 * whichever of its two values reads better on the mixed background), and the
 * opacities lerped. k = 0 gives `from`'s colors, k = 1 is `to` exactly.
 */
export function mixLook(from: Look, to: Look, k: number): Look {
  if (k >= 1) return to
  const a = withFullPalette(from)
  const b = withFullPalette(to)
  const bgA = a.palette.background!
  const bgB = b.palette.background!
  const kk = Math.max(0, k)
  const paper = { now: kk <= 0 ? bgA : mixOklab(bgA, bgB, kk), dL: hexToOklab(bgB).L - hexToOklab(bgA).L }
  return mixValue(a, b, kk, [], paper) as Look
}

/**
 * The look with every palette role spelled out as it resolves, so a role one
 * look derives and the other names mixes between the two colors actually
 * shown, never jumping at either end; likewise the ring glow (absent is 0),
 * so a look without one fades it in or out rather than cutting it.
 */
function withFullPalette(look: Look): Look {
  const p = resolveLook(look).palette
  const palette: Look["palette"] = {}
  for (const role of PALETTE_ROLES) palette[role] = p[role]
  if (look.palette.agent !== undefined) palette.agent = look.palette.agent
  return { ...look, palette, shape: { ...look.shape, "ring-glow": look.shape["ring-glow"] ?? 0 } }
}

/** The ring fields the strip draws while a transition runs: the two ring
 * colors, the app tint and the glow, each mixed from the outgoing look's
 * at the ring's own progress, as scoot fades focus_ring_* and
 * focus_ring_glow (chrome_fade.rs). */
export interface RingMix {
  activeColor: string
  inactiveColor: string
  ringTint: number
  ringGlow: number
}

/** A look's ring and the background it sits over (appearance.background_color, the paper scoot's ink rule measures against). */
export interface RingFade extends RingMix {
  background: string
}

/**
 * A ring color mixed in OKLab with its alpha lerped, as scoot-look's mix
 * does: an edge (`shape.ring-edge`, `#rrggbbaa`) fades in or out of an
 * opaque ring rather than jumping. Both ends exact.
 */
export function mixRingColor(a: string, b: string, t: number): string {
  if (t <= 0) return a
  if (t >= 1) return b
  const x = splitAlpha(a)
  const y = splitAlpha(b)
  const hex = mixOklab(x.hex, y.hex, t)
  const alpha = Math.round(x.alpha + (y.alpha - x.alpha) * t)
  return alpha >= 255 ? hex : hex + alpha.toString(16).padStart(2, "0")
}

/**
 * A ring color on a background that fades too, as scoot-look's mix_on:
 * an ink (judged on the RGB, the alpha set aside) is whichever whole end,
 * alpha included, reads better on the background mixed so far (a tie goes
 * to `b`); anything else is [mixRingColor]. Both ends exact.
 */
function mixRingOn(a: string, b: string, t: number, paper: Paper): string {
  if (t <= 0) return a
  if (t >= 1) return b
  const x = splitAlpha(a).hex
  const y = splitAlpha(b).hex
  if (isInk(x, y, paper)) return contrastRatio(y, paper.now) >= contrastRatio(x, paper.now) ? b : a
  return mixRingColor(a, b, t)
}

/**
 * The ring at progress k from `from` to `to`: its colors mixed over the
 * two looks' background mixed to the same progress, with scoot's ink rule
 * (chrome_fade.rs), the tint and glow lerped. The background itself is not
 * faded or returned: scoot lands background_color at once.
 */
export function mixRing(from: RingFade, to: RingFade, k: number): RingMix {
  const t = Math.min(1, Math.max(0, k))
  const paper = {
    now: t <= 0 ? from.background : t >= 1 ? to.background : mixOklab(from.background, to.background, t),
    dL: hexToOklab(to.background).L - hexToOklab(from.background).L,
  }
  return {
    activeColor: mixRingOn(from.activeColor, to.activeColor, t, paper),
    inactiveColor: mixRingOn(from.inactiveColor, to.inactiveColor, t, paper),
    ringTint: from.ringTint + (to.ringTint - from.ringTint) * t,
    ringGlow: from.ringGlow + (to.ringGlow - from.ringGlow) * t,
  }
}

export interface ChromeProgress {
  bar: number
  /** Window chrome and everything not named here (notifications, launcher). */
  rest: number
  /** The focus ring (active and inactive). */
  ring: number
  /**
   * Whether the clients (window content) show the incoming look yet. They
   * restyle on their own when `look apply` signals them; the proposal is to
   * send those signals at the transition's midpoint, so they flip once,
   * where the wallpaper is half turned.
   */
  clients: boolean
}

/**
 * Lead windows per kind: the bar leads a curtain (it fades first, then the
 * wallpaper drops from under it); everything else follows t.
 */
export function chromeProgress(kind: Kind, t: number): ChromeProgress {
  switch (kind) {
    case "curtain":
      return { bar: windowed(t, 0, 0.35), rest: t, ring: t, clients: t >= 0.5 }
    default:
      return { bar: t, rest: t, ring: t, clients: t >= 0.5 }
  }
}
