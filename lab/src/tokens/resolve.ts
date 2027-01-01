// Resolution: `extends`, derived palette roles, font sizes, and the per-app
// values each scoot program ends up drawing with. Mirrors
// src/scoot-look/look.blood (defaults) and render.blood (fragments):
// app defaults < look fragment < `apps.<app>` < the user's own config file.

import { contrastRatio, gradientStops, luminance, mix, withAlpha } from "./color"
import { scaleChroma } from "./app-color"
import { hasOwn } from "./grammar"
import type { BarChrome, BarShape, DesktopConfig, PillShape } from "./desktop"
import { PALETTE_ROLES, type Backdrop, type Fill, type Look, type Motion, type PaletteRole, type Shadow, type WallpaperMode } from "./schema"
import { FROSTED } from "./surface"

export type Palette = Record<PaletteRole, string>

export interface ResolvedLook {
  name: string
  title: string
  description: string
  polarity: "dark" | "light"
  palette: Palette
  terminal: string[] | null
  fonts: {
    ui: string
    sans: string
    mono: string
    /** `fonts.display`: the lock screen's clock family, null unset (the UI face at its display size). */
    display: string | null
    sizePt: number
    popupPt: number
    appPt: number
    terminalPt: number
    /** scootbar font-size px from `size`. */
    px: number
    popupPx: number
    appPx: number
    terminalPx: number
    /** `fonts.ui-weight`, 400 unset: the bar's and launcher's text weight. */
    uiWeight: number
  }
  /** palette.agent: what an agent at work is marked in. */
  agent: string
  opacity: { bar: number; popups: number; terminal: number }
  radius: number
  ringWidth: number
  ringInactiveWidth: number
  /** shape.ring-tint: the focused ring's share of its app color (0: none). */
  ringTint: number
  /** shape.ring-glow: the focused ring's glow strength (0: none). */
  ringGlow: number
  /** shape.ring-chroma: the share of focus's chroma the focused ring keeps (null: all of it). */
  ringChroma: number | null
  /** shape.ring-edge: the inactive ring is foreground at this alpha (null: border). */
  ringEdge: number | null
  effects: {
    shadow: Shadow
    fill: Fill
    motion: Motion
    motionMs: number | null
    bounce: number
    backdrop: Backdrop
    /** The fill's alpha over the frosted backdrop, 0..1. */
    backdropTint: number
    /** The backdrop's blur, logical px. */
    backdropBlur: number
  }
  cursor: { theme: string; size: number; accent: string | null; body: string | null }
  wallpaper: {
    image: string | null
    color: string | null
    mode: WallpaperMode
    fill: string
    transition: string
  }
  iconsTheme: string
  night: number | null
}

/** resolved.rs:98-100: `px = clamp(1, 256, floor((pt·4 + 1)/3))`. */
export function ptToPx(pt: number): number {
  return Math.max(1, Math.min(256, Math.floor((pt * 4 + 1) / 3)))
}

/** Derive the 13 palette roles (resolved.rs:320-430). */
export function derivePalette(p: Look["palette"]): Palette {
  const background = p.background ?? "#000000"
  const foreground = p.foreground ?? "#ffffff"
  const dim = p.dim ?? foreground
  const accent = p.accent ?? foreground
  const urgent = p.urgent ?? accent
  const hover = p.hover ?? accent
  const accentFg = p["accent-fg"] ?? background
  const out: Palette = {
    background,
    foreground,
    dim,
    accent,
    urgent,
    surface: p.surface ?? background,
    hover,
    focus: p.focus ?? accent,
    border: p.border ?? dim,
    "accent-fg": accentFg,
    selection: p.selection ?? accent,
    "selection-text": p["selection-text"] ?? accentFg,
    match: p.match ?? hover,
  }
  for (const role of PALETTE_ROLES) if (!out[role]) out[role] = background
  return out
}

/** Tables a child overrides key by key (resolved.rs Partial::apply). */
const PER_KEY = ["palette", "opacity", "shape", "effects", "cursor"] as const
/** Tables a child replaces whole: `[wallpaper]` is one unit, so image and color never mix across the chain. */
const WHOLE = ["terminal", "wallpaper", "icons", "night"] as const
const META = ["title", "description", "polarity", "license", "preview"] as const

/** The locker's app table and the key that names its text column's side (resolved.rs LOCK_APP, LOCK_TEXT_SIDE). */
export const LOCK_APP = "scootlock"
export const LOCK_TEXT_SIDE = "text-side"

const copy = <T>(v: T): T => JSON.parse(JSON.stringify(v)) as T

/**
 * Resolve `extends` against a catalog the way resolved.rs layers a chain
 * (depth at most 8, cycles refused): set leaves of the child win per key in
 * the leaf tables, `fonts.files`/`fonts.nix`, `apps.<app>` and
 * `targets.<name>` merge per key, `[terminal]`, `[wallpaper]`, `[icons]`
 * and `[night]` are replaced whole, and an empty `credits` keeps the base's.
 * A child that sets `[wallpaper]` drops the base's `credits`, `license` and
 * `[apps.scootlock] text-side` unless it states its own: they described the
 * base's picture.
 */
export function resolveExtends(look: Look, catalog: (name: string) => Look | undefined, chain: string[] = []): Look {
  if (!look.extends) return look
  if (chain.length >= 8) throw new Error(`extends chain deeper than 8: ${[...chain, look.name].join(" -> ")}`)
  if (chain.includes(look.extends) || look.extends === look.name)
    throw new Error(`extends cycle: ${[...chain, look.name, look.extends].join(" -> ")}`)
  const base = catalog(look.extends)
  if (!base) throw new Error(`${look.name} extends unknown look ${look.extends}`)
  const merged = copy(resolveExtends(base, catalog, [...chain, look.name]))
  const child = copy(look)
  merged.name = child.name
  merged.schema = child.schema
  for (const k of META) if (child[k] !== undefined) (merged as unknown as Record<string, unknown>)[k] = child[k]
  if (child.credits?.length) merged.credits = child.credits
  for (const t of PER_KEY) Object.assign(merged[t], child[t])
  const { files, nix, ...fonts } = child.fonts
  Object.assign(merged.fonts, fonts)
  if (files) merged.fonts.files = { ...merged.fonts.files, ...files }
  if (nix) merged.fonts.nix = { ...merged.fonts.nix, ...nix }
  for (const t of WHOLE) if (child[t] !== undefined) (merged as unknown as Record<string, unknown>)[t] = child[t]
  for (const [app, table] of Object.entries(child.apps)) merged.apps[app] = { ...(hasOwn(merged.apps, app) ? merged.apps[app] : {}), ...table }
  for (const [name, table] of Object.entries(child.targets)) merged.targets[name] = { ...(hasOwn(merged.targets, name) ? merged.targets[name] : {}), ...table }
  if (child.lab) merged.lab = { ...merged.lab, ...child.lab }
  if (child.wallpaper !== undefined) {
    if (!child.credits?.length) delete merged.credits
    if (child.license === undefined) delete merged.license
    const lock = hasOwn(merged.apps, LOCK_APP) ? merged.apps[LOCK_APP] : undefined
    const ownSide = hasOwn(child.apps, LOCK_APP) && hasOwn(child.apps[LOCK_APP]!, LOCK_TEXT_SIDE)
    if (lock && !ownSide) delete lock[LOCK_TEXT_SIDE]
  }
  delete merged.extends
  return merged
}

export function resolveLook(look: Look): ResolvedLook {
  const palette = derivePalette(look.palette)
  const size = look.fonts.size ?? 10
  const popup = look.fonts["popup-size"] ?? size
  const app = look.fonts["app-size"] ?? 12
  const term = look.fonts["terminal-size"] ?? size
  const ring = look.shape["ring-width"] ?? 2
  const accent = look.cursor.accent
  return {
    name: look.name,
    title: look.title ?? look.name,
    description: look.description ?? "",
    polarity: look.polarity ?? "dark",
    palette,
    terminal: look.terminal?.colors?.length === 16 ? [...look.terminal.colors] : null,
    fonts: {
      ui: look.fonts.ui ?? "DejaVu Sans",
      sans: look.fonts.sans ?? "DejaVu Sans",
      mono: look.fonts.mono ?? "DejaVu Sans Mono",
      display: look.fonts.display ?? null,
      sizePt: size,
      popupPt: popup,
      appPt: app,
      terminalPt: term,
      px: ptToPx(size),
      popupPx: ptToPx(popup),
      appPx: ptToPx(app),
      terminalPx: ptToPx(term),
      uiWeight: look.fonts["ui-weight"] ?? 400,
    },
    agent: look.palette.agent ?? AGENT_COLOR,
    opacity: {
      bar: look.opacity.bar ?? 1,
      popups: look.opacity.popups ?? 1,
      terminal: look.opacity.terminal ?? 1,
    },
    radius: look.shape.radius ?? 0,
    ringWidth: ring,
    ringInactiveWidth: look.shape["ring-inactive-width"] ?? ring,
    ringTint: look.shape["ring-tint"] ?? 0,
    ringGlow: look.shape["ring-glow"] ?? 0,
    ringChroma: look.shape["ring-chroma"] ?? null,
    ringEdge: look.shape["ring-edge"] ?? null,
    effects: {
      shadow: look.effects.shadow ?? "none",
      fill: look.effects.fill ?? "solid",
      motion: look.effects.motion ?? "none",
      motionMs: look.effects["motion-duration-ms"] ?? null,
      bounce: look.effects["motion-bounce"] ?? 1,
      backdrop: look.effects.backdrop ?? "none",
      // scootui::surface::FROSTED: 204/255 and 30 px when the look sets none.
      backdropTint: look.effects["backdrop-tint"] ?? FROSTED.tint / 255,
      backdropBlur: look.effects["backdrop-blur"] ?? FROSTED.blur,
    },
    cursor: {
      theme: look.cursor.theme ?? "default",
      size: look.cursor.size ?? 24,
      accent: accent === "none" ? null : (accent ?? palette.focus),
      body: look.cursor.body ?? null,
    },
    wallpaper: {
      image: look.wallpaper?.image ?? null,
      color: look.wallpaper?.color ?? null,
      mode: look.wallpaper?.mode ?? "fill",
      fill: look.wallpaper?.fill ?? palette.background,
      transition: look.wallpaper?.transition ?? "none",
    },
    iconsTheme: look.icons?.theme ?? "Adwaita",
    night: look.night?.temperature ?? null,
  }
}

// --- per-app effective values ----------------------------------------------

const app = (look: Look, name: string) => (hasOwn(look.apps, name) ? look.apps[name]! : {})
const num = (v: unknown, d: number) => (typeof v === "number" ? v : d)
const str = <T extends string>(v: unknown, d: T): T => (typeof v === "string" ? (v as T) : d)
const bool = (v: unknown, d: boolean) => (typeof v === "boolean" ? v : d)

/**
 * The bar's opacity from the look alone (from_image.rs
 * `effective_bar_opacity`): apps.scootbar's `bar.opacity`, else
 * `[opacity] bar`. The user's bar.toml can still override it (`barLook`).
 */
export function lookBarOpacity(look: Look, r: ResolvedLook): number {
  return num(app(look, "scootbar")["bar.opacity"], r.opacity.bar)
}

/** scoot's own `appearance.agent_color`, for a look that names none. */
export const AGENT_COLOR = "#a99bff"

/** What the compositor draws (render_scoot + apps.scoot). */
export interface CompositorLook {
  ringWidth: number
  ringInactiveWidth: number
  /** appearance.focus_ring_app_tint (render_scoot emits it only when set). */
  ringTint: number
  /** appearance.focus_ring_glow (render_scoot emits it only when set). */
  ringGlow: number
  activeColor: string
  inactiveColor: string
  /** appearance.agent_color. */
  agentColor: string
  background: string
  cornerRadius: number
  cursorSize: number
  cursorColor: string
}

/** The focused ring's color as render_scoot writes it: focus, its chroma scaled by shape.ring-chroma when set. */
export function ringActiveColor(r: ResolvedLook): string {
  if (r.ringChroma === null) return r.palette.focus
  const calm = scaleChroma(r.palette.focus, r.ringChroma)
  // Unchanged bytes keep the look's own spelling, as render.rs does.
  return calm.toLowerCase() === r.palette.focus.toLowerCase() ? r.palette.focus : calm
}

/** The inactive ring's color as render_scoot writes it: foreground at shape.ring-edge's alpha (`#rrggbbaa`) when set, else border. */
export function ringInactiveColor(r: ResolvedLook): string {
  return r.ringEdge === null ? r.palette.border : withAlpha(r.palette.foreground, r.ringEdge)
}

export function compositorLook(look: Look, r: ResolvedLook): CompositorLook {
  const a = app(look, "scoot")
  return {
    ringWidth: num(a["appearance.focus_ring_width"], r.ringWidth),
    ringInactiveWidth: num(a["appearance.focus_ring_inactive_width"], r.ringInactiveWidth),
    ringTint: num(a["appearance.focus_ring_app_tint"], r.ringTint),
    ringGlow: num(a["appearance.focus_ring_glow"], r.ringGlow),
    activeColor: str(a["appearance.focus_ring_active_color"], ringActiveColor(r)),
    inactiveColor: str(a["appearance.focus_ring_inactive_color"], ringInactiveColor(r)),
    agentColor: str(a["appearance.agent_color"], r.agent),
    background: str(a["appearance.background_color"], r.palette.background),
    cornerRadius: num(a["appearance.corner_radius"], r.radius),
    cursorSize: num(a["appearance.cursor_size"], r.cursor.size),
    cursorColor: str(a["appearance.cursor_color"], "#fcfcfc"),
  }
}

export interface BarLook {
  colors: { background: string; foreground: string; accent: string; hover: string; dim: string; urgent: string }
  height: number
  margin: [number, number, number, number]
  edge: "top" | "bottom"
  radius: number
  popupRadius: number
  opacity: number
  fontSize: number
  /** `bar.font-weight`: the user's, else apps.scootbar, else `fonts.ui-weight`. */
  fontWeight: number
  font: string
  padding: number
  spacing: number
  separator: number
  /** `bar.shape`: one fill, a capsule per section, or one centered capsule. */
  shape: BarShape
  /** `bar.chrome`: nothing, a chip under each module, or hairline separators. */
  chrome: BarChrome
  shadow: Shadow
  fill: Fill
  fillStops: [string, string]
  motion: Motion
  motionMs: number
  bounce: number
  ws: {
    activeColor: string
    inactiveColor: string
    itemGap: number
    display: "numbers" | "dots"
    pillShape: PillShape
    pillRadius: number
    pillInset: number
    disc: boolean
    margin: number
  }
  icons: Record<string, string>
  left: string[]
  center: string[]
  right: string[]
  titleMaxWidth: number
  bluetoothConnectedOnly: boolean
  /** window-title `app-dot`: the user's bar.toml over the look's `window-title.app-dot`. */
  titleDot: boolean
  /** minimap `app-colors`: the user's bar.toml over the look's `minimap.app-colors` (scootbar's default, on). */
  minimapAppColors: boolean
}

/**
 * scootbar's effective config: scootui defaults, then the look fragment
 * (render_bar: colors, radius clamped to 14, popup-radius, opacity,
 * effects, font-size from fonts.size), then apps.scootbar, then the user's
 * bar.toml (`desktop.bar`), which always wins.
 */
export function barLook(look: Look, r: ResolvedLook, desktop: DesktopConfig): BarLook {
  const a = app(look, "scootbar")
  const u = desktop.bar
  const p = r.palette
  const colors = {
    background: str(u.colors?.background, str(a["colors.background"], p.background)),
    foreground: str(u.colors?.foreground, str(a["colors.foreground"], p.foreground)),
    accent: str(u.colors?.accent, str(a["colors.accent"], p.accent)),
    hover: str(u.colors?.hover, str(a["colors.hover"], p.hover)),
    dim: str(u.colors?.dim, str(a["colors.dim"], p.dim)),
    urgent: str(u.colors?.urgent, str(a["colors.urgent"], p.urgent)),
  }
  const lookRadius = Math.min(14, r.radius)
  const radius = u.radius ?? num(a["bar.radius"], lookRadius)
  const height = u.height
  const fill = str<Fill>(a["bar.fill"], r.effects.fill)
  const icons: Record<string, string> = { ...desktop.bar.icons }
  for (const [k, v] of Object.entries(a)) if (k.endsWith(".icon") || k.includes(".icon-")) icons[k] = String(v)
  return {
    colors,
    height,
    margin: u.margin,
    edge: u.edge,
    radius: Math.min(radius, Math.floor(height / 2)),
    popupRadius: u.popupRadius ?? num(a["bar.popup-radius"], u.radius ?? r.radius),
    opacity: u.opacity ?? lookBarOpacity(look, r),
    fontSize: u.fontSize ?? num(a["bar.font-size"], r.fonts.px),
    fontWeight: u.fontWeight ?? num(a["bar.font-weight"], r.fonts.uiWeight),
    font: r.fonts.ui,
    padding: u.padding ?? num(a["bar.padding"], 8),
    spacing: u.spacing ?? num(a["bar.spacing"], 0),
    separator: u.separator ?? num(a["bar.separator"], 0),
    // The built-in default sits under the look (a look's key wins); a
    // user's bar.toml sits over it.
    shape: u.builtIn ? str<BarShape>(a["bar.shape"], u.shape ?? "span") : (u.shape ?? str<BarShape>(a["bar.shape"], "span")),
    chrome: u.builtIn ? str<BarChrome>(a["bar.chrome"], u.chrome ?? "none") : (u.chrome ?? str<BarChrome>(a["bar.chrome"], "none")),
    shadow: str<Shadow>(a["bar.shadow"], r.effects.shadow),
    fill,
    fillStops: fill === "gradient" ? gradientStops(colors.background) : [colors.background, colors.background],
    motion: str<Motion>(a["bar.motion"], r.effects.motion),
    motionMs: num(a["bar.motion-duration-ms"], r.effects.motionMs ?? 250),
    bounce: num(a["bar.motion-bounce"], r.effects.bounce),
    ws: {
      activeColor: str(a["workspaces.active-color"], colors.accent),
      inactiveColor: str(u.ws.inactiveColor, str(a["workspaces.inactive-color"], colors.foreground)),
      itemGap: u.ws.itemGap ?? num(a["workspaces.item-gap"], 3),
      display: u.ws.display ?? str(a["workspaces.display"], "numbers"),
      // The built-in default sits under the look (a look's key wins);
      // a user's bar.toml sits over it.
      pillShape: u.builtIn
        ? str(a["workspaces.pill-shape"], u.ws.pillShape ?? "square")
        : (u.ws.pillShape ?? str(a["workspaces.pill-shape"], "square")),
      pillRadius: num(a["workspaces.pill-radius"], 3),
      pillInset: u.ws.pillInset ?? num(a["workspaces.pill-inset"], 6),
      disc: u.ws.disc ?? bool(a["workspaces.disc"], true),
      margin: u.ws.margin ?? 0,
    },
    icons,
    left: u.left,
    center: u.center,
    right: u.right,
    titleMaxWidth: u.titleMaxWidth,
    bluetoothConnectedOnly: u.bluetoothConnectedOnly,
    titleDot: u.titleDot ?? bool(a["window-title.app-dot"], true),
    minimapAppColors: u.minimapAppColors ?? bool(a["minimap.app-colors"], true),
  }
}

/** The 13 roles plus depth for scootlaunch/scootnotify (render_shell_fragment). */
export interface ShellLook {
  colors: Palette
  font: string
  fontSize: number
  opacity: number
  radius: number
  shadow: Shadow
  fill: Fill
  fillStops: [string, string]
  motion: Motion
  motionMs: number
  bounce: number
}

function shellLook(look: Look, r: ResolvedLook, name: string, defaultMs: number): ShellLook {
  const a = app(look, name)
  const colors = { ...r.palette }
  for (const role of PALETTE_ROLES) {
    const v = a[`colors.${role}`]
    if (typeof v === "string") colors[role] = v
  }
  const fill = str<Fill>(a.fill, r.effects.fill)
  return {
    colors,
    font: str(a.font, r.fonts.ui),
    fontSize: num(a["font-size"], r.fonts.popupPx),
    opacity: num(a.opacity, r.opacity.popups),
    radius: num(a.radius, r.radius),
    shadow: str<Shadow>(a.shadow, r.effects.shadow),
    fill,
    fillStops: fill === "gradient" ? gradientStops(colors.surface) : [colors.surface, colors.surface],
    motion: str<Motion>(a.motion, r.effects.motion),
    motionMs: num(a["motion-duration-ms"], r.effects.motionMs ?? defaultMs),
    bounce: num(a["motion-bounce"], r.effects.bounce),
  }
}

export interface LaunchLook extends ShellLook {
  /** Rows carry their app's color (`app-accent`, scootlaunch look.rs): the tile, and the selected row's wash. */
  appAccent: boolean
  /** The text weight (`font-weight`, from `fonts.ui-weight`; scootlaunch look.rs). */
  fontWeight: number
}

export const launchLook = (look: Look, r: ResolvedLook): LaunchLook => ({
  ...shellLook(look, r, "scootlaunch", 160),
  appAccent: bool(app(look, "scootlaunch")["app-accent"], true),
  fontWeight: num(app(look, "scootlaunch")["font-weight"], r.fonts.uiWeight),
})

export interface NotifyLook extends ShellLook {
  enter: "slide" | "fade" | "scale" | "drop"
  exit: "slide" | "fade" | "scale" | "drop"
  mark: "none" | "stripe" | "dot" | "badge"
  shape: "rounded" | "pill"
  appAccent: boolean
  titleWeight: number
  titleSpacing: number
  /** The frosted backdrop (`backdrop = "frosted"`): the fill's alpha over scootbg's blurred wallpaper, and the blur in logical px. `null`: the flat fill at `opacity`. */
  frost: { tint: number; blur: number } | null
}

/**
 * The fill a frosted surface shows over the wallpaper that reads worst under
 * the look's text: the surface at `tint` over white on a dark look, over
 * black on a light one (scootnotify look.rs Look::frost_worst_fill).
 */
export function frostWorstFill(surface: string, foreground: string, tint255: number): string {
  const extreme = luminance(surface) < luminance(foreground) ? "#ffffff" : "#000000"
  return mix(extreme, surface, tint255)
}

/**
 * The quiet ink of a frosted surface (scootnotify look.rs
 * Look::settle_frost): `dim`, or `dim` moved toward the foreground by the
 * least that reads 4.5:1 on the worst frosted fill.
 */
export function frostDim(colors: { dim: string; foreground: string; surface: string }, tint255: number): string {
  // The surface and the ladder's hover step over it (LADDER.hover, 20/255
  // of the foreground), each frosted over the worst wallpaper.
  const worst = [colors.surface, mix(colors.surface, colors.foreground, 20)].map((f) => frostWorstFill(f, colors.foreground, tint255))
  const reads = (ink: string) => worst.every((w) => contrastRatio(ink, w) >= 4.5)
  if (reads(colors.dim)) return colors.dim
  for (let k = 1; k <= 255; k++) {
    const ink = mix(colors.dim, colors.foreground, k)
    if (reads(ink)) return ink
  }
  return colors.foreground
}

export function notifyLook(look: Look, r: ResolvedLook): NotifyLook {
  const base = shellLook(look, r, "scootnotify", 250)
  const a = app(look, "scootnotify")
  const frosted = str<Backdrop>(a.backdrop, r.effects.backdrop) === "frosted"
  const frost = frosted ? { tint: num(a["backdrop-tint"], r.effects.backdropTint), blur: num(a["backdrop-blur"], r.effects.backdropBlur) } : null
  // Frosted, the quiet ink is settled for the worst fill, as natively.
  if (frost) base.colors = { ...base.colors, dim: frostDim(base.colors, Math.round(frost.tint * 255)) }
  // scootnotify falls back to radius 8 when the look leaves shape.radius unset.
  const radius = typeof a.radius === "number" ? a.radius : look.shape.radius ?? 8
  return {
    ...base,
    radius,
    enter: str(a["card.enter"], "slide"),
    exit: str(a["card.exit"], "fade"),
    mark: str(a["card.mark"], "none"),
    shape: str(a["card.shape"], "rounded"),
    appAccent: bool(a["card.app-accent"], true),
    titleWeight: num(a["title.weight"], 600),
    titleSpacing: num(a["title.spacing"], 0),
    frost,
  }
}
