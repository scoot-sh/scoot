// What every auth kit component draws with, from the look: the palette
// roles, the field's and the controls' fills over the backdrop, the focus
// ring (a box-shadow stack), the contact shadow, the motion curves, and the
// three access settings (reduced motion, high contrast, text scale).
// Provided once by the showcase (or a screen composing the kit) and read by
// every component, so a lock or greeter scene sets them in one place.

import { computed, inject, onBeforeUnmount, provide, ref, type ComputedRef, type InjectionKey, type Ref } from "vue"
import { state } from "../../state"
import { contrastRatio, mix, rgba } from "../../tokens/color"
import { FROSTED, CONTROL_RADIUS } from "../../tokens/surface"
import { LADDER } from "../../tokens/notify"
import { FIELD_LIFT, REDUCED_MS, RING, RING_WIDTH_HIGH_CONTRAST } from "../../tokens/auth"
import { cssEasing } from "../motion"
import { useTheme } from "../theme"
import { weakest } from "../lock/layout"

type Rgb = [number, number, number]

export interface AuthAccess {
  /** Reduced motion from the access settings (the page's media query and the lab switch are added on top). */
  reducedMotion?: boolean
  highContrast?: boolean
  /** 1.0 to 2.0. */
  textScale?: number
}

export interface AuthTheme {
  dark: boolean
  bg: string
  fg: string
  /** `dim`, or `foreground` under high contrast. */
  dim: string
  accent: string
  accentFg: string
  urgent: string
  surface: string
  /** The text-scale factor and a rounding scaler for px sizes. */
  k: number
  px: (n: number) => number
  reduced: boolean
  hc: boolean
  /** The field's fill at full alpha and at rest, as CSS colors over the backdrop. */
  fieldFill: string
  fieldRest: string
  /** The field's fill as an opaque color (for the ring's gap and contrast checks), and its alpha full and at rest. */
  fieldSolid: string
  fieldAlpha: number
  fieldRestAlpha: number
  /** A control's fill alpha over the backdrop. */
  controlAlpha: number
  /** A control's (icon button, quiet button, chip) fill over the backdrop, and its state fills. */
  controlFill: string
  controlSolid: string
  controlHover: string
  controlPressed: string
  /** The controls had to be more solid than usual over this wallpaper: one that is off keeps its fill, and only its sign is pale. */
  controlFirm: boolean
  /** The alpha of a list that opens over the backdrop. */
  popupAlpha: number
  /** What stands behind a refused power action's line, or null where the line reads without. */
  refusedFill: string | null
  /** fg at the ladder's selected step over surface (a chosen row, the current session). */
  selected: string
  hairline: string
  /** The 1 px lit top edge as an inset shadow, or null (light looks, high contrast). */
  highlight: string | null
  /** The contact shadow under a filled control. */
  contact: string
  /** The danger button's text: the first of background and foreground that reads 4.5:1 on `urgent`. */
  urgentInk: string
  /** The look's curve (spring with its bounce, or ease-out) and plain ease-out, as CSS easings. */
  ease: string
  easeOut: string
  /** A duration under the access settings: `ms`, or REDUCED_MS when motion is reduced. */
  ms: (ms: number) => number
  /**
   * The focus ring as box-shadow layers outside a control: the control's
   * own fill in the 2 px gap, the ring, the `background` halo and, with
   * `glow`, the bloom (the password field only). `on: false` keeps the
   * same layers, transparent, so a transition fades the ring in and out.
   */
  ring: (tone: string, gap: string, glow?: boolean, on?: boolean) => string[]
  /** The font stack of the big clock. */
  display: string
}

const KEY: InjectionKey<ComputedRef<AuthTheme>> = Symbol("auth-theme")

/** The page's prefers-reduced-motion, live. */
function usePrefersReduced(): Ref<boolean> {
  const on = ref(false)
  if (typeof window === "undefined" || !window.matchMedia) return on
  const mq = window.matchMedia("(prefers-reduced-motion: reduce)")
  on.value = mq.matches
  const change = (e: MediaQueryListEvent) => (on.value = e.matches)
  mq.addEventListener?.("change", change)
  onBeforeUnmount(() => mq.removeEventListener?.("change", change))
  return on
}

/** The controls' fills: `surface` at `alpha` over the backdrop, and its states. */
const controls = (surface: string, fg: string, alpha: number) => ({
  controlAlpha: alpha,
  controlFill: rgba(surface, alpha),
  controlSolid: surface,
  controlHover: rgba(mix(surface, fg, LADDER.hover), alpha),
  controlPressed: rgba(mix(surface, fg, LADDER.pressed), alpha),
  selected: mix(surface, fg, LADDER.selected),
})

/**
 * The auth theme for what stands in the corner, over `under` (the refused
 * line over `line`): controls as solid as their words need, in the look's
 * `background` where its `surface` is not enough at any strength, and the
 * refused line's own plate (scootgreet's Paint.settle and show_corner).
 */
export function provideAuthGround(under: () => Rgb[], line: () => Rgb[]): ComputedRef<AuthTheme> {
  const base = useAuthTheme()
  const theme = computed<AuthTheme>(() => {
    const A = base.value
    const on = (paper: string) => contrastRatio(A.fg, paper)
    const surface = on(A.surface) < 4.5 && on(A.bg) > on(A.surface) ? A.bg : A.surface
    const alpha = weakest(A.fg, surface, under(), A.controlAlpha)
    const behind = weakest(A.fg, A.bg, line(), 0)
    return {
      ...A,
      surface,
      ...controls(surface, A.fg, alpha),
      controlFirm: alpha > A.controlAlpha + 1e-9,
      popupAlpha: weakest(A.fg, surface, under(), A.popupAlpha),
      refusedFill: behind > 0 ? rgba(A.bg, behind) : null,
    }
  })
  provide(KEY, theme)
  return theme
}

/** Build the auth theme from the desktop's look and `access`, and provide it to the kit below. */
export function provideAuthTheme(access: () => AuthAccess): ComputedRef<AuthTheme> {
  const t = useTheme()
  const prefers = usePrefersReduced()
  const theme = computed<AuthTheme>(() => {
    const r = t.value.r
    const p = r.palette
    const a = access()
    const dark = r.polarity !== "light"
    const k = Math.min(2, Math.max(1, a.textScale ?? 1))
    const hc = !!a.highContrast
    const reduced = !!a.reducedMotion || state.reducedMotion || prefers.value
    const tint = FROSTED.tint / 255
    const fieldSolid = mix(p.surface, p.foreground, FIELD_LIFT)
    const hairAlpha = hc ? 0.3 : LADDER.hairline / 255
    const ring = (tone: string, gap: string, glow = false, on = true) => {
      const w = hc ? RING_WIDTH_HIGH_CONTRAST : RING.width
      const o = RING.offset
      const c = (color: string) => (on ? color : "transparent")
      const layers = [`0 0 0 ${o}px ${c(gap)}`, `0 0 0 ${o + w}px ${c(tone)}`, `0 0 0 ${o + w + RING.halo}px ${c(rgba(p.background, RING.haloAlpha / 255))}`]
      if (glow && !hc) layers.push(`0 0 ${RING.glow * 2}px ${o + w}px ${c(rgba(tone, RING.glowAlpha / 255))}`)
      return layers
    }
    const inks = [p.background, p.foreground]
    const urgentInk = inks.find((c) => contrastRatio(c, p.urgent) >= 4.5) ?? (contrastRatio("#ffffff", p.urgent) >= contrastRatio("#000000", p.urgent) ? "#ffffff" : "#000000")
    const motion = r.effects.motion
    return {
      dark,
      bg: p.background,
      fg: p.foreground,
      dim: hc ? p.foreground : p.dim,
      accent: p.accent,
      accentFg: p["accent-fg"],
      urgent: p.urgent,
      surface: p.surface,
      k,
      px: (n: number) => Math.round(n * k),
      reduced,
      hc,
      fieldFill: rgba(fieldSolid, hc ? 0.94 : tint),
      fieldRest: rgba(fieldSolid, hc ? 0.94 : tint * 0.4),
      fieldSolid,
      fieldAlpha: hc ? 0.94 : tint,
      fieldRestAlpha: hc ? 0.94 : tint * 0.4,
      ...controls(p.surface, p.foreground, hc ? 0.94 : tint),
      controlFirm: false,
      popupAlpha: hc ? 0.98 : 0.94,
      refusedFill: null,
      hairline: rgba(p.foreground, hairAlpha),
      highlight: dark && !hc ? `inset 0 1px 0 0 ${rgba("#ffffff", LADDER.highlight / 255)}` : null,
      contact: dark ? `0 2px 8px ${rgba("#000000", 0.25)}` : `0 2px 8px ${rgba(p.foreground, 0.08)}`,
      urgentInk,
      ease: motion === "spring" ? cssEasing("spring", r.effects.bounce) : cssEasing("ease-out"),
      easeOut: cssEasing("ease-out"),
      ms: (ms: number) => (reduced ? Math.min(ms, REDUCED_MS) : ms),
      ring,
      display: `"Inter Variable", "Inter", var(--font-ui)`,
    }
  })
  provide(KEY, theme)
  return theme
}

const FULL_INK: InjectionKey<ComputedRef<boolean>> = Symbol("auth-full-ink")
const HINT_INK: InjectionKey<ComputedRef<boolean>> = Symbol("auth-hint-ink")

/** Tell the components below whether the colon and the hint can be paler over this backdrop (./backdrop.ts ScrimAlphas `full` and `hint`). */
export function provideFullInk(full: ComputedRef<boolean>, hint: ComputedRef<boolean>) {
  provide(FULL_INK, full)
  provide(HINT_INK, hint)
}

/** Whether the colon draws in full `foreground`. */
export const useFullInk = () => inject(FULL_INK, null)
/** Whether a hint does. */
export const useHintInk = () => inject(HINT_INK, null)

export function useAuthTheme(): ComputedRef<AuthTheme> {
  const a = inject(KEY)
  if (!a) throw new Error("useAuthTheme outside provideAuthTheme")
  return a
}

/** A control's radius: CONTROL_RADIUS, scaled. */
export const controlRadius = (a: AuthTheme) => a.px(CONTROL_RADIUS)
