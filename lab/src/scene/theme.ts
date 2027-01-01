// Everything one desktop draws with, derived once per look: the resolved
// look, each program's effective values, the CSS custom properties and the
// fidelity predicate `fx(id)`. Provided to the scene's components so A and B
// in compare mode each render from their own look.

import { computed, inject, provide, type ComputedRef, type InjectionKey } from "vue"
import type { GapId } from "../fidelity"
import { state, drawnGaps, assetUrl, OUTPUTS, type FidelityMode } from "../state"
import { aspectFile, nearestAspect, parseAspects } from "../wallpaper/aspects"
import { rgba } from "../tokens/color"
import { followGap, type DesktopConfig } from "../tokens/desktop"
import { builtInBar } from "../tokens/default-bar"
import type { LabExt } from "../tokens/lab-ext"
import {
  barLook,
  compositorLook,
  launchLook,
  notifyLook,
  resolveLook,
  type BarLook,
  type CompositorLook,
  type NotifyLook,
  type ResolvedLook,
  type LaunchLook,
} from "../tokens/resolve"
import type { Look, Shadow } from "../tokens/schema"

export interface Theme {
  look: Look
  r: ResolvedLook
  comp: CompositorLook
  bar: BarLook
  launch: LaunchLook
  notify: NotifyLook
  desktop: DesktopConfig
  /** Lab tokens in effect (empty in native-only mode). */
  lab: LabExt
  gaps: GapId[]
  fx: (id: GapId) => boolean
  wallpaperUrl: string | null
  terminalAlpha: number
  vars: Record<string, string>
}

const KEY: InjectionKey<ComputedRef<Theme>> = Symbol("theme")

/**
 * CSS shadow for a scootui preset (scoot-look shadow.rs); glow takes a tint,
 * at `strength` of its alpha (a translucent tint's own alpha).
 */
export function shadowCss(shadow: Shadow, tint = "#000000", strength = 1): string {
  switch (shadow) {
    case "soft":
      return `0 4px 12px ${rgba("#000000", 92 / 255)}`
    case "deep":
      return `0 10px 28px ${rgba("#000000", 140 / 255)}`
    case "glow":
      return `0 0 16px ${rgba(tint, (130 / 255) * strength)}`
    default:
      return "none"
  }
}

/** A font-family stack: the look's family, then what renders it here. */
export function fontStack(family: string, kind: "ui" | "mono" | "sans"): string {
  const q = (f: string) => `"${f.replace(/"/g, "")}"`
  // "DroidSansM Nerd Font Propo" is Droid Sans Mono with Nerd glyphs;
  // Noto Sans Mono (bundled) is its metric-compatible successor.
  const fallback =
    kind === "sans"
      ? `"DejaVu Sans", "Noto Sans", system-ui, sans-serif`
      : kind === "mono"
        ? `"Fira Code", "DejaVu Sans Mono", "Noto Sans Mono", monospace`
        : `"Droid Sans Mono", "Noto Sans Mono", "DejaVu Sans Mono", monospace`
  const alias = family.replace(/ Nerd Font( Mono| Propo)?$/, "").replace(/^DroidSansM$/, "Droid Sans Mono")
  return [q(family), alias !== family ? q(alias) : null, fallback].filter(Boolean).join(", ")
}

/** Whether nothing may move: scoot's `[accessibility] reduce-motion`, or the lab's switch. */
export function isStill(desktop: DesktopConfig): boolean {
  return desktop.accessibility.reduceMotion || state.reducedMotion
}

/** Everything a desktop draws with, in the current fidelity mode (or `mode`). */
export function buildTheme(look: Look, given: DesktopConfig, basePreset: string, mode: FidelityMode = state.fidelity): Theme {
  // The one gap: margins set to follow it resolve from layout.gap here, as
  // scootbar and scootnotify resolve them from scoot's answer.
  const desktop = followGap(given)
  const r = resolveLook(look)
  const comp = compositorLook(look, r)
  // "default": the bar with no bar.toml (scootbar's built-in default), the
  // look over it; else the preset's own bar.toml.
  const bar = barLook(look, r, state.barLayout === "default" ? followGap({ ...desktop, bar: builtInBar() }) : desktop)
  const launch = launchLook(look, r)
  const notify = notifyLook(look, r)
  // scoot's reduce-motion (or the lab's switch) wins over the look: each app
  // reads its curve as "none". The look's own tokens (`r`) stay what they are.
  if (isStill(desktop)) {
    for (const app of [bar, launch, notify]) app.motion = "none"
  }
  const gaps = drawnGaps(look, mode)
  const native = mode === "native"
  const lab: LabExt = native ? {} : (look.lab ?? {})
  const fx = (id: GapId) => gaps.includes(id)
  const terminalAlpha = desktop.terminalAlpha ?? r.opacity.terminal
  const p = r.palette
  const vars: Record<string, string> = {
    "--bg": p.background,
    "--fg": p.foreground,
    "--dim": p.dim,
    "--accent": p.accent,
    "--urgent": p.urgent,
    "--surface": p.surface,
    "--hover": p.hover,
    "--focus": p.focus,
    "--border": p.border,
    "--accent-fg": p["accent-fg"],
    "--selection": p.selection,
    "--selection-text": p["selection-text"],
    "--match": p.match,
    "--font-ui": fontStack(r.fonts.ui, "ui"),
    "--font-sans": fontStack(r.fonts.sans, "sans"),
    "--font-mono": fontStack(r.fonts.mono, "mono"),
    "--font-size": `${r.fonts.px}px`,
    "--popup-size": `${r.fonts.popupPx}px`,
    "--app-size": `${r.fonts.appPx}px`,
    "--terminal-size": `${r.fonts.terminalPx}px`,
    "--radius": `${r.radius}px`,
    "--term-bg": rgba(p.background, terminalAlpha),
    "--tracking": fx("letter-spacing") ? `${lab.tracking ?? 0}em` : "0em",
    "--numeric": fx("tabular-nums") && lab["tabular-nums"] ? "tabular-nums" : "normal",
    "--transition": fx("hover-transition") ? "140ms" : "0ms",
  }
  ;(r.terminal ?? []).forEach((c, i) => (vars[`--c${i}`] = c))
  if (!r.terminal) for (let i = 0; i < 16; i++) vars[`--c${i}`] = i === 0 || i === 8 ? p.dim : p.foreground
  return {
    look,
    r,
    comp,
    bar,
    launch,
    notify,
    desktop,
    lab,
    gaps,
    fx,
    wallpaperUrl: wallpaperFor(look, r.wallpaper.image, basePreset),
    terminalAlpha,
    vars,
  }
}

export function provideTheme(theme: ComputedRef<Theme>) {
  provide(KEY, theme)
}

export function useTheme(): ComputedRef<Theme> {
  const t = inject(KEY)
  if (!t) throw new Error("useTheme outside a Desktop")
  return t
}

/** Theme for slot A or B as a computed. */
export function themeFor(slot: "a" | "b"): ComputedRef<Theme | null> {
  return computed(() => {
    if (slot === "a") return buildTheme(state.look, state.desktop, state.basePreset)
    const c = state.compare
    return c ? buildTheme(c.look, c.desktop, c.basePreset) : null
  })
}

/**
 * Background, border and effects for a floating shell surface (bar,
 * popup, launcher, card) at `opacity`, with the lab's gap effects layered
 * on when they are drawn.
 */
export function surfaceStyle(
  t: Theme,
  opts: {
    fill: string
    stops: [string, string]
    opacity: number
    shadow: Shadow
    glowTint: string
    /** `keep`: a state color (urgent) the hairline must not wash out. */
    border?: { width: number; color: string; keep?: boolean }
    surface: "bar" | "popups" | "launcher" | "notifications"
    /** A capsule (radius = height/2) keeps true semicircle ends under continuous corners, as Apple's capsules do. */
    capsule?: boolean
  },
): Record<string, string> {
  const [top, bottom] = opts.stops
  const s: Record<string, string> = {
    background:
      top === bottom ? rgba(opts.fill, opts.opacity) : `linear-gradient(${rgba(top, opts.opacity)}, ${rgba(bottom, opts.opacity)})`,
  }
  const shadows: string[] = []
  const sh = shadowCss(opts.shadow, opts.glowTint)
  if (sh !== "none") shadows.push(sh)
  if (opts.border) s.border = `${opts.border.width}px solid ${opts.border.color}`
  if (t.fx("hairline") && t.lab.hairline) {
    // A hairline is 1 px whatever the native border width was.
    const hl = rgba(t.r.palette.foreground, t.lab.hairline)
    if (opts.border && opts.border.width > 0) s.border = `1px solid ${opts.border.keep ? opts.border.color : hl}`
    else shadows.push(`inset 0 0 0 1px ${hl}`)
  }
  if (t.fx("top-highlight") && t.lab.highlight) shadows.push(`inset 0 1px 0 0 ${rgba("#ffffff", t.lab.highlight)}`)
  if (shadows.length) s.boxShadow = shadows.join(", ")
  const live = t.fx("backdrop-blur") && t.lab.glass === "live"
  // Baked glass: the bar only ever covers wallpaper, so blurring what is
  // behind it here is exactly the pre-blurred wallpaper scootbg would bake.
  const baked = opts.surface === "bar" && t.fx("wallpaper-preblur") && t.lab.glass === "baked"
  if (live || baked) {
    const b = `blur(${t.lab["glass-blur"] ?? 18}px) saturate(${baked ? 1.15 : 1.4})`
    s.backdropFilter = b
    s.webkitBackdropFilter = b
  }
  Object.assign(s, cornerShape(t, opts.capsule))
  return s
}

/** `corner-shape` for gap:continuous-corners (capsules keep round ends). */
export function cornerShape(t: Theme, capsule = false): Record<string, string> {
  return t.fx("continuous-corners") && t.lab.corners === "continuous" && !capsule ? { cornerShape: "squircle" } : {}
}

/**
 * The look's wallpaper file for the lab's output, as scootbg picks it
 * (wallpaper/aspects.ts, the rule shared with src/scootbg/hours.blood):
 * with `[wallpaper] aspects`, the file nearest the output's shape beside the
 * image; the image itself for its own shape, or when that file is missing
 * (shown with the look's fill mode, cover by default, as natively).
 */
export function wallpaperFor(look: Look, image: string | null, basePreset: string): string | null {
  const url = assetUrl(image, basePreset)
  const aspects = look.wallpaper?.aspects
  if (!url || !image || !aspects || look.wallpaper?.color !== undefined) return url
  const parsed = parseAspects(aspects)
  if ("error" in parsed) return url
  const out = OUTPUTS[state.output]
  const i = nearestAspect(parsed.aspects, out.w, out.h)
  return i === 0 ? url : (assetUrl(aspectFile(image, parsed.aspects[i]!), basePreset) ?? url)
}

