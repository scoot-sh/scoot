// Text on a translucent surface over a wallpaper the look cannot know:
// crates/scoot-look/src/contrast/wallpaper.rs, ported. A translucent bar,
// terminal or popup is measured against the worst wallpaper there is: the
// fill at its opacity over white (the lightest it can composite to) or
// black (the darkest), or, for an ink in between, the gray that brings the
// composite closest to the ink. `floors` is the least opacity each surface
// needs, which `--from-image` writes when the base's is not enough.

import { contrastRatio, gradientStops, luminance, parseHex, toHex } from "./color"
import type { Look } from "./schema"
import { resolveExtends, resolveLook, type ResolvedLook } from "./resolve"
import type { Origin } from "./validate"

/**
 * Looks by name, for a look that `extends` another. This and the
 * `resolveExtends` step below exist for parity with wallpaper.rs, which
 * reads the resolved look (a base's `"bar.opacity"` included). The lab's own
 * looks are flattened before they reach here (presets and generated looks
 * carry no `extends`), so no lab caller passes a catalog today.
 */
export type Catalog = (name: string) => Look | undefined

/** The look with its `extends` chain merged in (as resolved.rs does), when a catalog is given. */
function merged(look: Look, catalog?: Catalog): Look {
  return look.extends && catalog ? resolveExtends(look, catalog) : look
}

/** The merged look and its resolution (the given one when nothing merged). */
function resolved(look: Look, r: ResolvedLook, catalog?: Catalog): [Look, ResolvedLook] {
  const m = merged(look, catalog)
  return m === look ? [look, r] : [m, resolveLook(m)]
}

/** An opacity as the byte every scoot surface draws it at (NaN reads opaque). */
export function alphaByte(opacity: number): number {
  if (Number.isNaN(opacity)) return 255
  return Math.round(Math.max(0, Math.min(1, opacity)) * 255)
}

/** `fill` drawn at `opacity` over `under` ([r, g, b]): `(f·a + u·(255 − a) + 127) / 255`. */
export function over(fill: string, opacity: number, under: [number, number, number]): string {
  const f = parseHex(fill)
  const a = alphaByte(opacity)
  const ch = (c: number, u: number) => Math.floor((c * a + u * (255 - a) + 127) / 255)
  return toHex({ r: ch(f.r, under[0]), g: ch(f.g, under[1]), b: ch(f.b, under[2]) })
}

/** The least ratio `ink` reaches on `fill` at `opacity` over any wallpaper, and the composite. */
export function worstOverAnyWallpaper(ink: string, fill: string, opacity: number): [number, string] {
  const light = over(fill, opacity, [255, 255, 255])
  const dark = over(fill, opacity, [0, 0, 0])
  const l = luminance(ink)
  if (l >= luminance(light)) return [contrastRatio(ink, light), light]
  if (l <= luminance(dark)) return [contrastRatio(ink, dark), dark]
  let closest = dark
  for (let g = 0; g <= 255; g++) {
    const c = over(fill, opacity, [g, g, g])
    if (Math.abs(luminance(c) - l) < Math.abs(luminance(closest) - l)) closest = c
  }
  return [contrastRatio(ink, closest), closest]
}

/** The least opacity (1/255 steps) at which every [ink, bar] passes over any wallpaper; null when none does. */
export function legibleOpacity(fill: string, inks: [string, number][]): number | null {
  for (let a = 0; a <= 255; a++) {
    const o = a / 255
    if (inks.every(([ink, bar]) => worstOverAnyWallpaper(ink, fill, o)[0] >= bar)) return o
  }
  return null
}

const scootbar = (look: Look) => (Object.prototype.hasOwnProperty.call(look.apps, "scootbar") ? look.apps.scootbar! : {})
const str = (v: unknown) => (typeof v === "string" && /^#[0-9a-fA-F]{6}$/.test(v) ? v : null)

/**
 * The bar's opacity as scootbar draws it (wallpaper.rs `effective_bar_opacity`):
 * `"bar.opacity"` wins over `[opacity] bar`, both read from the resolved look,
 * so a base's own override counts for a look that extends it.
 */
export function effectiveBarOpacity(look: Look, r: ResolvedLook, catalog?: Catalog): number {
  ;[look, r] = resolved(look, r, catalog)
  const v = scootbar(look)["bar.opacity"]
  return typeof v === "number" ? v : r.opacity.bar
}

/** ladder.rs `bar_colors`: the bar's palette and fill, its overrides applied. */
function barColors(look: Look, r: ResolvedLook) {
  const s = scootbar(look)
  const fill = typeof s["bar.fill"] === "string" ? (s["bar.fill"] as string) : r.effects.fill
  return {
    background: str(s["colors.background"]) ?? r.palette.background,
    foreground: str(s["colors.foreground"]) ?? r.palette.foreground,
    dim: r.palette.dim,
    inactive: str(s["workspaces.inactive-color"]),
    fill,
  }
}

const stops = (fill: string, style: string | null | undefined): [string, string] => (style === "gradient" ? gradientStops(fill) : [fill, fill])

export interface WallpaperPair {
  name: string
  fg: string
  bg: string
  ratio: number
  threshold: number
  refuses: boolean
  /** For a pair under its bar, what to change (wallpaper.rs `fix_for`). */
  fix: string | null
}

/** wallpaper.rs `fix_for`. */
function fixFor(key: string, floor: number | null): string {
  return floor === null ? "no opacity is enough: move the text color further from the fill" : `raise ${key} to at least ${floor}`
}

/**
 * One pair per text color on each translucent surface (wallpaper.rs `pairs`):
 * `foreground` refuses a shipped look only and warns for every other origin.
 */
export function wallpaperPairs(look: Look, r: ResolvedLook, origin: Origin = "shipped", catalog?: Catalog): WallpaperPair[] {
  ;[look, r] = resolved(look, r, catalog)
  const refusing = origin === "shipped"
  let f: Floors | null = null
  const barKey = Object.prototype.hasOwnProperty.call(scootbar(look), "bar.opacity") ? '[apps.scootbar] "bar.opacity"' : "[opacity] bar"
  const out: WallpaperPair[] = []
  const push = (name: string, ink: string, fills: [string, string], opacity: number, threshold: number, refuses: boolean, surface: "bar" | "popups" | "terminal") => {
    const [ratio, bg] = fills.map((fill) => worstOverAnyWallpaper(ink, fill, opacity)).reduce((a, b) => (b[0] < a[0] ? b : a))
    let fix: string | null = null
    if (ratio < threshold) {
      f ??= floors(look, r)
      fix = fixFor(surface === "bar" ? barKey : `[opacity] ${surface}`, f[surface])
    }
    out.push({ name, fg: ink, bg, ratio, threshold, refuses: refuses && refusing, fix })
  }
  const bar = effectiveBarOpacity(look, r)
  if (alphaByte(bar) < 255) {
    const b = barColors(look, r)
    const fills = stops(b.background, b.fill)
    push("foreground/bar over any wallpaper", b.foreground, fills, bar, 4.5, true, "bar")
    push("dim/bar over any wallpaper", b.dim, fills, bar, 3.0, false, "bar")
    if (b.inactive) push("inactive workspace/bar over any wallpaper", b.inactive, fills, bar, 3.0, false, "bar")
  }
  const p = r.palette
  if (alphaByte(r.opacity.terminal) < 255) push("foreground/terminal over any wallpaper", p.foreground, [p.background, p.background], r.opacity.terminal, 4.5, true, "terminal")
  if (alphaByte(r.opacity.popups) < 255) {
    const fills = stops(p.surface, r.effects.fill)
    push("foreground/popup over any wallpaper", p.foreground, fills, r.opacity.popups, 4.5, true, "popups")
    push("dim/popup over any wallpaper", p.dim, fills, r.opacity.popups, 4.5, false, "popups")
  }
  return out
}

export interface Floors {
  bar: number | null
  popups: number | null
  terminal: number | null
}

/** wallpaper.rs `floors`: the least opacity each translucent surface needs, where the look's is less. */
export function floors(look: Look, r: ResolvedLook, catalog?: Catalog): Floors {
  ;[look, r] = resolved(look, r, catalog)
  const raise = (was: number, fills: [string, string], inks: [string, number][]): number | null => {
    if (alphaByte(was) === 255) return null
    let least = 0
    for (const f of fills) {
      const l = legibleOpacity(f, inks)
      if (l === null) return null
      least = Math.max(least, l)
    }
    if (alphaByte(was) >= alphaByte(least)) return null
    let written = Math.ceil(least * 100) / 100
    while (alphaByte(written) < alphaByte(least) && written < 1) written += 0.01
    return Math.min(100, Math.round(written * 100)) / 100
  }
  const b = barColors(look, r)
  const barInks: [string, number][] = [[b.foreground, 4.5], [b.dim, 3.0]]
  if (b.inactive) barInks.push([b.inactive, 3.0])
  const p = r.palette
  return {
    bar: raise(effectiveBarOpacity(look, r), stops(b.background, b.fill), barInks),
    popups: raise(r.opacity.popups, stops(p.surface, r.effects.fill), [[p.foreground, 4.5], [p.dim, 4.5]]),
    terminal: raise(r.opacity.terminal, [p.background, p.background], [[p.foreground, 4.5]]),
  }
}
