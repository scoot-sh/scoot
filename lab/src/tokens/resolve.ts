// Resolution: `extends`, derived palette roles, font sizes, and the per-app
// values each scoot program ends up drawing with. Mirrors
// crates/scoot-look/src/resolved.rs (defaults) and render.rs (fragments):
// app defaults < look fragment < `apps.<app>` < the user's own config file.

import { gradientStops } from "./color"
import type { DesktopConfig } from "./desktop"
import { PALETTE_ROLES, type Fill, type Look, type Motion, type PaletteRole, type Shadow, type WallpaperMode } from "./schema"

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
    sizePt: number
    popupPt: number
    appPt: number
    terminalPt: number
    /** scootbar font-size px from `size`. */
    px: number
    popupPx: number
    appPx: number
    terminalPx: number
  }
  opacity: { bar: number; popups: number; terminal: number }
  radius: number
  ringWidth: number
  ringInactiveWidth: number
  effects: {
    shadow: Shadow
    fill: Fill
    motion: Motion
    motionMs: number | null
    bounce: number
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

/**
 * Resolve `extends` against a catalog (depth ≤ 8): the child's set leaves
 * win, table by table, as resolved.rs merges them.
 */
export function resolveExtends(look: Look, catalog: (name: string) => Look | undefined, depth = 0): Look {
  if (!look.extends) return look
  if (depth >= 8) throw new Error(`extends chain deeper than 8 at ${look.name}`)
  const base = catalog(look.extends)
  if (!base) throw new Error(`${look.name} extends unknown look ${look.extends}`)
  const parent = resolveExtends(base, catalog, depth + 1)
  const merged: Look = JSON.parse(JSON.stringify(parent)) as Look
  const child = JSON.parse(JSON.stringify(look)) as Look
  for (const [k, v] of Object.entries(child) as [keyof Look, unknown][]) {
    if (v === undefined) continue
    if (v && typeof v === "object" && !Array.isArray(v) && merged[k] && typeof merged[k] === "object" && !Array.isArray(merged[k])) {
      ;(merged as unknown as Record<string, unknown>)[k] = deepMerge(merged[k] as object, v as object)
    } else {
      ;(merged as unknown as Record<string, unknown>)[k] = v
    }
  }
  delete merged.extends
  return merged
}

function deepMerge(a: object, b: object): object {
  const out: Record<string, unknown> = { ...(a as Record<string, unknown>) }
  for (const [k, v] of Object.entries(b)) {
    const cur = out[k]
    out[k] =
      v && typeof v === "object" && !Array.isArray(v) && cur && typeof cur === "object" && !Array.isArray(cur)
        ? deepMerge(cur, v)
        : v
  }
  return out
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
      sizePt: size,
      popupPt: popup,
      appPt: app,
      terminalPt: term,
      px: ptToPx(size),
      popupPx: ptToPx(popup),
      appPx: ptToPx(app),
      terminalPx: ptToPx(term),
    },
    opacity: {
      bar: look.opacity.bar ?? 1,
      popups: look.opacity.popups ?? 1,
      terminal: look.opacity.terminal ?? 1,
    },
    radius: look.shape.radius ?? 0,
    ringWidth: ring,
    ringInactiveWidth: look.shape["ring-inactive-width"] ?? ring,
    effects: {
      shadow: look.effects.shadow ?? "none",
      fill: look.effects.fill ?? "solid",
      motion: look.effects.motion ?? "none",
      motionMs: look.effects["motion-duration-ms"] ?? null,
      bounce: look.effects["motion-bounce"] ?? 1,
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

const app = (look: Look, name: string) => look.apps[name] ?? {}
const num = (v: unknown, d: number) => (typeof v === "number" ? v : d)
const str = <T extends string>(v: unknown, d: T): T => (typeof v === "string" ? (v as T) : d)
const bool = (v: unknown, d: boolean) => (typeof v === "boolean" ? v : d)

/** What the compositor draws (render_scoot + apps.scoot). */
export interface CompositorLook {
  ringWidth: number
  ringInactiveWidth: number
  activeColor: string
  inactiveColor: string
  background: string
  cornerRadius: number
  cursorSize: number
  cursorColor: string
}

export function compositorLook(look: Look, r: ResolvedLook): CompositorLook {
  const a = app(look, "scoot")
  return {
    ringWidth: num(a["appearance.focus_ring_width"], r.ringWidth),
    ringInactiveWidth: num(a["appearance.focus_ring_inactive_width"], r.ringInactiveWidth),
    activeColor: str(a["appearance.focus_ring_active_color"], r.palette.focus),
    inactiveColor: str(a["appearance.focus_ring_inactive_color"], r.palette.border),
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
  font: string
  padding: number
  spacing: number
  separator: number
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
    pillShape: "square" | "rect" | "pill" | "circle"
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
    opacity: u.opacity ?? num(a["bar.opacity"], r.opacity.bar),
    fontSize: u.fontSize ?? num(a["bar.font-size"], r.fonts.px),
    font: r.fonts.ui,
    padding: u.padding ?? num(a["bar.padding"], 8),
    spacing: u.spacing ?? num(a["bar.spacing"], 0),
    separator: u.separator ?? num(a["bar.separator"], 0),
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
      pillShape: u.ws.pillShape ?? str(a["workspaces.pill-shape"], "square"),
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

export const launchLook = (look: Look, r: ResolvedLook) => shellLook(look, r, "scootlaunch", 160)

export interface NotifyLook extends ShellLook {
  enter: "slide" | "fade" | "scale" | "drop"
  exit: "slide" | "fade" | "scale" | "drop"
  mark: "none" | "stripe" | "dot" | "badge"
  shape: "rounded" | "pill"
  appAccent: boolean
  titleWeight: number
  titleSpacing: number
}

export function notifyLook(look: Look, r: ResolvedLook): NotifyLook {
  const base = shellLook(look, r, "scootnotify", 250)
  const a = app(look, "scootnotify")
  // scootnotify falls back to radius 8 when the look leaves shape.radius unset.
  const radius = typeof a.radius === "number" ? a.radius : look.shape.radius ?? 8
  return {
    ...base,
    radius,
    enter: str(a["card.enter"], "slide"),
    exit: str(a["card.exit"], "fade"),
    mark: str(a["card.mark"], "none"),
    shape: str(a["card.shape"], "rounded"),
    appAccent: bool(a["card.app-accent"], false),
    titleWeight: num(a["title.weight"], 700),
    titleSpacing: num(a["title.spacing"], 0),
  }
}
