// The look.toml schema, mirroring src/scoot-look/tokens.blood (schema 1):
// the same leaf names, types and ranges. A `Look` is the parsed file, keyed
// exactly as TOML spells it ("popup-size", "ring-width"), so import and
// export are a plain walk. `lab` is the design lab's own block of proposed
// tokens (gap effects); it is never written as a TOML table, because scoot
// denies unknown fields: export keeps it in trailing comments.

import { hasOwn, isWallpaperOverrideKey, UNSAFE_SEGMENTS } from "./grammar"
import type { LabExt } from "./lab-ext"

export const SCHEMA_VERSION = 1

export const PALETTE_REQUIRED = ["background", "foreground", "dim", "accent", "urgent"] as const
export const PALETTE_DERIVED = [
  "surface",
  "hover",
  "focus",
  "border",
  "accent-fg",
  "selection",
  "selection-text",
  "match",
] as const
export const PALETTE_ROLES = [...PALETTE_REQUIRED, ...PALETTE_DERIVED] as const
export type PaletteRole = (typeof PALETTE_ROLES)[number]

export const SHADOW_STYLES = ["none", "soft", "deep", "glow"] as const
export const FILL_STYLES = ["solid", "gradient"] as const
export const MOTION_CURVES = ["none", "ease-out", "spring"] as const
/** `[effects] backdrop` (allowlist.rs BACKDROP_STYLES): frosted = scootbg's blurred wallpaper under the fill. */
export const BACKDROP_STYLES = ["none", "frosted"] as const
export type Backdrop = (typeof BACKDROP_STYLES)[number]
/** The largest `backdrop-blur`, logical px (allowlist.rs BACKDROP_BLUR_MAX). */
export const BACKDROP_BLUR_MAX = 64
export const WALLPAPER_MODES = ["fill", "fit", "stretch", "center", "tile"] as const
export const WALLPAPER_TRANSITIONS = ["none", "fade", "wipe", "grow", "bloom", "curtain", "dawn", "dusk"] as const
/** scootbg's caps on a transition's duration and a wipe's or grow's feather. */
export const TRANSITION_MAX_MS = 60_000
export const FEATHER_MAX_PX = 8192
export const MOTION_DURATION_MAX_MS = 1000

export type Shadow = (typeof SHADOW_STYLES)[number]
export type Fill = (typeof FILL_STYLES)[number]
export type Motion = (typeof MOTION_CURVES)[number]
export type WallpaperMode = (typeof WALLPAPER_MODES)[number]
export type WallpaperTransition = (typeof WALLPAPER_TRANSITIONS)[number]

/** One `[wallpaper.variant.<name>]` (schema.rs WallpaperVariant). */
export interface WallpaperVariant {
  /** A bare file name beside the base image (wallpaper.<name>.webp). */
  image: string
  time?: "dawn" | "day" | "dusk" | "night"
  scheme?: "dark" | "light"
}

export interface Look {
  schema: number
  name: string
  title?: string
  description?: string
  polarity?: "dark" | "light"
  extends?: string
  license?: string
  credits?: string[]
  preview?: string
  /** The roles, and `agent`: the color an agent at work is marked in, which is no role of a program's own. */
  palette: Partial<Record<PaletteRole, string>> & { agent?: string }
  terminal?: { colors: string[] }
  fonts: {
    ui?: string
    sans?: string
    mono?: string
    /** The lock screen's clock family (scoot-look `fonts.display`); unset, the UI face at its display optical size. */
    display?: string
    size?: number
    "popup-size"?: number
    "app-size"?: number
    "terminal-size"?: number
    /** The bar's and launcher's text weight, 100..900 (scoot-look `fonts.ui-weight`). */
    "ui-weight"?: number
    files?: Record<string, string>
    nix?: Record<string, string>
  }
  opacity: { bar?: number; popups?: number; terminal?: number }
  shape: { radius?: number; "ring-width"?: number; "ring-inactive-width"?: number; "ring-tint"?: number; "ring-glow"?: number; "ring-chroma"?: number; "ring-edge"?: number }
  effects: {
    shadow?: Shadow
    fill?: Fill
    motion?: Motion
    "motion-duration-ms"?: number
    "motion-bounce"?: number
    backdrop?: Backdrop
    "backdrop-tint"?: number
    "backdrop-blur"?: number
  }
  cursor: { theme?: string; size?: number; accent?: string; body?: string }
  wallpaper?: {
    image?: string
    color?: string
    mode?: WallpaperMode
    fill?: string
    sha256?: string
    transition?: WallpaperTransition
    /** Milliseconds, 0 to TRANSITION_MAX_MS. */
    "duration-ms"?: number
    /** Where a bloom or grow opens, "X,Y" fractions: the scene's subject for a look's own wallpaper. */
    position?: string
    /** A wipe's or grow's soft edge in px. */
    feather?: number
    /** The color glowing in the soft front: the look's accent, by convention. */
    glow?: string
    /**
     * `[wallpaper.variant.<name>]`: the scene's variants as files beside the
     * base image, each shown when its conditions hold (wallpaper/variants.ts;
     * scootbg selects natively). Only beside a file image.
     */
    variant?: Record<string, WallpaperVariant>
    /**
     * The aspects the scene was baked at, the image's own first
     * ("16:9,16:10,21:9,9:16"): each other is a file beside the image and
     * each variant's (wallpaper.21x9.webp), and scootbg shows each output the
     * nearest (wallpaper/aspects.ts). Only beside a file image.
     */
    aspects?: string
  }
  icons?: { theme: string }
  night?: { temperature: number }
  apps: Record<string, Record<string, unknown>>
  targets: Record<string, Record<string, unknown>>
  /** Design-lab proposals (gap effects). Not part of scoot's schema. */
  lab?: LabExt
}

export type LeafKind =
  | { type: "color" }
  /** `#rrggbb` or `#rrggbbaa` (allowlist.rs ValueKind::ColorAlpha): the ring colors. */
  | { type: "color-alpha" }
  | { type: "colors16" }
  | { type: "int"; min: number; max: number }
  | { type: "float"; min: number; max: number; step?: number }
  | { type: "enum"; options: readonly string[] }
  | { type: "text"; max: number }
  | { type: "name" }
  | { type: "ident" }
  | { type: "cursor-accent" }
  | { type: "path" }
  /** An `[apps.scoot]` wallpaper file: a relative image path, never a URL. */
  | { type: "image-path" }
  /** A module glyph (grammar.rs check_glyph). */
  | { type: "glyph" }
  | { type: "bool" }
  /** Two fractions as an "X,Y" string (grammar.rs is_fraction_pair). */
  | { type: "fraction-pair" }
  /** Decimal digits as a string, 0 to max (allowlist.rs ValueKind::Digits). */
  | { type: "digits"; max: number }

export interface Leaf {
  /** Dotted TOML path, e.g. `palette.accent-fg`. */
  path: string
  group: string
  kind: LeafKind
  /** Required after `extends` resolves (resolved.rs). */
  required?: boolean
  /** What an unset leaf resolves to, as scoot-look documents it. */
  fallback?: string
  help?: string
}

// Every themable leaf, in the order the reference page lists them
// (site/content/docs/reference/look-format.md, schema.rs:75-325).
export const LEAVES: Leaf[] = [
  { path: "name", group: "meta", kind: { type: "name" }, required: true, help: "[a-z0-9-]{1,32}, equals the look's directory" },
  { path: "title", group: "meta", kind: { type: "text", max: 64 }, required: true },
  { path: "description", group: "meta", kind: { type: "text", max: 200 }, required: true },
  { path: "polarity", group: "meta", kind: { type: "enum", options: ["dark", "light"] }, required: true },
  { path: "license", group: "meta", kind: { type: "text", max: 200 }, help: "required to ship or install" },

  { path: "palette.background", group: "palette", kind: { type: "color" }, required: true },
  { path: "palette.foreground", group: "palette", kind: { type: "color" }, required: true },
  { path: "palette.dim", group: "palette", kind: { type: "color" }, required: true },
  { path: "palette.accent", group: "palette", kind: { type: "color" }, required: true },
  { path: "palette.urgent", group: "palette", kind: { type: "color" }, required: true },
  { path: "palette.surface", group: "palette", kind: { type: "color" }, fallback: "background" },
  { path: "palette.hover", group: "palette", kind: { type: "color" }, fallback: "accent" },
  { path: "palette.focus", group: "palette", kind: { type: "color" }, fallback: "accent", help: "active focus ring, launcher border, notification border" },
  { path: "palette.border", group: "palette", kind: { type: "color" }, fallback: "dim", help: "inactive focus ring" },
  { path: "palette.accent-fg", group: "palette", kind: { type: "color" }, fallback: "background" },
  { path: "palette.selection", group: "palette", kind: { type: "color" }, fallback: "accent" },
  { path: "palette.selection-text", group: "palette", kind: { type: "color" }, fallback: "accent-fg" },
  { path: "palette.match", group: "palette", kind: { type: "color" }, fallback: "hover" },
  { path: "palette.agent", group: "palette", kind: { type: "color" }, fallback: "#a99bff", help: "an agent's ring, pointer and bar chip while it works" },

  { path: "terminal.colors", group: "terminal", kind: { type: "colors16" }, help: "exactly 16; none = no foot fragment" },

  { path: "fonts.ui", group: "fonts", kind: { type: "ident" }, required: true },
  { path: "fonts.sans", group: "fonts", kind: { type: "ident" }, required: true },
  { path: "fonts.mono", group: "fonts", kind: { type: "ident" }, required: true },
  { path: "fonts.display", group: "fonts", kind: { type: "ident" }, fallback: "fonts.ui", help: "the lock screen's clock family; unset, the UI face at its display size" },
  { path: "fonts.size", group: "fonts", kind: { type: "float", min: 4, max: 192, step: 0.5 }, required: true, help: "pt; bar px = floor((pt·4+1)/3)" },
  { path: "fonts.popup-size", group: "fonts", kind: { type: "float", min: 4, max: 192, step: 0.5 }, fallback: "size" },
  { path: "fonts.app-size", group: "fonts", kind: { type: "float", min: 4, max: 192, step: 0.5 }, fallback: "12" },
  { path: "fonts.terminal-size", group: "fonts", kind: { type: "float", min: 4, max: 192, step: 0.5 }, fallback: "size" },
  { path: "fonts.ui-weight", group: "fonts", kind: { type: "int", min: 100, max: 900 }, fallback: "400", help: "bar and launcher text weight; the family's nearest face (CSS's rule)" },

  { path: "opacity.bar", group: "opacity", kind: { type: "float", min: 0, max: 1, step: 0.01 }, fallback: "1.0" },
  { path: "opacity.popups", group: "opacity", kind: { type: "float", min: 0, max: 1, step: 0.01 }, fallback: "1.0" },
  { path: "opacity.terminal", group: "opacity", kind: { type: "float", min: 0, max: 1, step: 0.01 }, fallback: "1.0" },

  { path: "shape.radius", group: "shape", kind: { type: "int", min: 0, max: 64 }, fallback: "0" },
  { path: "shape.ring-width", group: "shape", kind: { type: "int", min: 0, max: 64 }, required: true },
  { path: "shape.ring-inactive-width", group: "shape", kind: { type: "int", min: 0, max: 64 }, fallback: "ring-width" },
  { path: "shape.ring-tint", group: "shape", kind: { type: "float", min: 0, max: 1, step: 0.05 }, fallback: "0.0", help: "how far the focused ring's hue turns toward its window's app hue (OKLCH, lightness and chroma kept)" },
  { path: "shape.ring-glow", group: "shape", kind: { type: "float", min: 0, max: 1, step: 0.05 }, fallback: "0.0", help: "a soft bloom of the focused ring's color around its window, in the gaps (0: none)" },
  { path: "shape.ring-chroma", group: "shape", kind: { type: "float", min: 0, max: 1, step: 0.05 }, fallback: "1.0", help: "the share of focus's OKLCH chroma the focused ring keeps, at focus's lightness and hue (below 1: a calmer ring)" },
  { path: "shape.ring-edge", group: "shape", kind: { type: "float", min: 0, max: 1, step: 0.01 }, fallback: "border", help: "the inactive ring as a faint edge: foreground at this alpha instead of the opaque border color (unset: border)" },

  { path: "effects.shadow", group: "effects", kind: { type: "enum", options: SHADOW_STYLES }, fallback: "none" },
  { path: "effects.fill", group: "effects", kind: { type: "enum", options: FILL_STYLES }, fallback: "solid" },
  { path: "effects.motion", group: "effects", kind: { type: "enum", options: MOTION_CURVES }, fallback: "none" },
  { path: "effects.motion-duration-ms", group: "effects", kind: { type: "int", min: 0, max: MOTION_DURATION_MAX_MS }, fallback: "app default (bar/notify 250, launch 160)" },
  { path: "effects.motion-bounce", group: "effects", kind: { type: "float", min: 0, max: 1, step: 0.05 }, fallback: "1.0" },
  { path: "effects.backdrop", group: "effects", kind: { type: "enum", options: BACKDROP_STYLES }, fallback: "none", help: "frosted: floating surfaces (notification cards and center) show scootbg's blurred wallpaper under their fill" },
  { path: "effects.backdrop-tint", group: "effects", kind: { type: "float", min: 0, max: 1, step: 0.01 }, fallback: "0.8", help: "the fill's alpha over the frosted backdrop" },
  { path: "effects.backdrop-blur", group: "effects", kind: { type: "int", min: 0, max: BACKDROP_BLUR_MAX }, fallback: "30", help: "the backdrop's blur, logical px" },

  { path: "cursor.theme", group: "cursor", kind: { type: "ident" }, required: true },
  { path: "cursor.size", group: "cursor", kind: { type: "int", min: 4, max: 256 }, fallback: "24" },
  { path: "cursor.accent", group: "cursor", kind: { type: "cursor-accent" }, fallback: "focus" },
  { path: "cursor.body", group: "cursor", kind: { type: "color" } },

  { path: "wallpaper.image", group: "wallpaper", kind: { type: "path" }, help: "relative .png/.jpg/.webp/.gif, or https:// + sha256" },
  { path: "wallpaper.color", group: "wallpaper", kind: { type: "color" }, help: "mutually exclusive with image" },
  { path: "wallpaper.mode", group: "wallpaper", kind: { type: "enum", options: WALLPAPER_MODES }, fallback: "fill" },
  { path: "wallpaper.fill", group: "wallpaper", kind: { type: "color" }, fallback: "background" },
  { path: "wallpaper.transition", group: "wallpaper", kind: { type: "enum", options: WALLPAPER_TRANSITIONS }, fallback: "none" },
  { path: "wallpaper.duration-ms", group: "wallpaper", kind: { type: "int", min: 0, max: TRANSITION_MAX_MS }, fallback: "500", help: "needs a transition that animates" },
  { path: "wallpaper.position", group: "wallpaper", kind: { type: "fraction-pair" }, help: "X,Y fractions where a bloom or grow opens: the scene's subject" },
  { path: "wallpaper.feather", group: "wallpaper", kind: { type: "int", min: 0, max: FEATHER_MAX_PX }, help: "a wipe's or grow's soft edge in px; 0 is hard" },
  { path: "wallpaper.glow", group: "wallpaper", kind: { type: "color" }, help: "glows in the soft front: the accent" },
  { path: "wallpaper.aspects", group: "wallpaper", kind: { type: "text", max: 64 }, help: "the shapes the scene was baked at, its own first (16:9,16:10,21:9,9:16): each output shows the nearest file" },

  { path: "icons.theme", group: "icons", kind: { type: "ident" }, fallback: "Adwaita" },
  { path: "night.temperature", group: "night", kind: { type: "int", min: 1000, max: 10000 } },
]

export const LEAF_BY_PATH: ReadonlyMap<string, Leaf> = new Map(LEAVES.map((l) => [l.path, l]))

/** Value kinds for `apps.<app>.<key>` (src/scoot-look/apps.blood). */
const COLOR = { type: "color" } as const
const COLOR_ALPHA = { type: "color-alpha" } as const
const glyph = { type: "glyph" } as const
const SHELL_COLORS = Object.fromEntries(PALETTE_ROLES.map((r) => [`colors.${r}`, COLOR]))
const DEPTH = {
  shadow: { type: "enum", options: SHADOW_STYLES },
  fill: { type: "enum", options: FILL_STYLES },
  motion: { type: "enum", options: MOTION_CURVES },
  "motion-duration-ms": { type: "int", min: 0, max: MOTION_DURATION_MAX_MS },
  "motion-bounce": { type: "float", min: 0, max: 1 },
} as const satisfies Record<string, LeafKind>
/** The frosted backdrop's keys: scootnotify's alone (allowlist.rs reads_backdrop). */
const BACKDROP = {
  backdrop: { type: "enum", options: BACKDROP_STYLES },
  "backdrop-tint": { type: "float", min: 0, max: 1 },
  "backdrop-blur": { type: "int", min: 0, max: BACKDROP_BLUR_MAX },
} as const satisfies Record<string, LeafKind>
const SHELL = {
  ...SHELL_COLORS,
  font: { type: "ident" },
  "font-size": { type: "int", min: 1, max: 256 },
  opacity: { type: "float", min: 0, max: 1 },
  radius: { type: "int", min: 0, max: 64 },
  "icons.theme": { type: "ident" },
} as const satisfies Record<string, LeafKind>

export const APP_ALLOWLIST: Record<string, Record<string, LeafKind>> = {
  scoot: {
    "appearance.focus_ring_width": { type: "int", min: 0, max: 64 },
    "appearance.focus_ring_inactive_width": { type: "int", min: 0, max: 64 },
    "appearance.focus_ring_app_tint": { type: "float", min: 0, max: 1 },
    "appearance.focus_ring_glow": { type: "float", min: 0, max: 1 },
    "appearance.focus_ring_active_color": COLOR_ALPHA,
    "appearance.focus_ring_inactive_color": COLOR_ALPHA,
    "appearance.agent_color": COLOR_ALPHA,
    "appearance.background_color": COLOR,
    "appearance.corner_radius": { type: "int", min: 0, max: 64 },
    "appearance.cursor_size": { type: "int", min: 4, max: 256 },
    "appearance.cursor_color": COLOR,
    "appearance.cursor_theme": { type: "ident" },
    "wallpaper.image": { type: "image-path" },
    "wallpaper.color": COLOR,
    "wallpaper.mode": { type: "enum", options: WALLPAPER_MODES },
    "wallpaper.fill": COLOR,
    "wallpaper.transition": { type: "enum", options: WALLPAPER_TRANSITIONS },
    "wallpaper.duration-ms": { type: "digits", max: TRANSITION_MAX_MS },
    "wallpaper.position": { type: "fraction-pair" },
    "wallpaper.feather": { type: "digits", max: FEATHER_MAX_PX },
    "wallpaper.glow": COLOR,
  },
  scootbar: {
    "colors.background": COLOR,
    "colors.foreground": COLOR,
    "colors.accent": COLOR,
    "colors.hover": COLOR,
    "colors.dim": COLOR,
    "colors.urgent": COLOR,
    "bar.radius": { type: "int", min: 0, max: 512 },
    "bar.popup-radius": { type: "int", min: 0, max: 512 },
    "bar.opacity": { type: "float", min: 0, max: 1 },
    "bar.font-size": { type: "int", min: 1, max: 256 },
    "bar.font-weight": { type: "int", min: 100, max: 900 },
    "bar.padding": { type: "int", min: 0, max: 1024 },
    "bar.spacing": { type: "int", min: 0, max: 1024 },
    "bar.separator": { type: "int", min: 0, max: 1024 },
    "bar.shape": { type: "enum", options: ["span", "islands", "island"] },
    "bar.chrome": { type: "enum", options: ["none", "chips", "separators"] },
    "bar.shadow": DEPTH.shadow,
    "bar.fill": DEPTH.fill,
    "bar.motion": DEPTH.motion,
    "bar.motion-duration-ms": DEPTH["motion-duration-ms"],
    "bar.motion-bounce": DEPTH["motion-bounce"],
    "workspaces.active-color": COLOR,
    "workspaces.inactive-color": COLOR,
    "workspaces.item-gap": { type: "int", min: 0, max: 1024 },
    "workspaces.display": { type: "enum", options: ["numbers", "dots"] },
    "workspaces.pill-shape": { type: "enum", options: ["square", "rect", "pill", "circle", "underline"] },
    "workspaces.pill-radius": { type: "int", min: 0, max: 1024 },
    "workspaces.pill-inset": { type: "int", min: 0, max: 1024 },
    "workspaces.disc": { type: "bool" },
    "window-title.icon": glyph,
    "window-title.app-dot": { type: "bool" },
    "minimap.app-colors": { type: "bool" },
    "clock.icon": glyph,
    "volume.icon": glyph,
    "microphone.icon": glyph,
    "network.icon": glyph,
    "network.icon-ethernet": glyph,
    "network.icon-vpn": glyph,
    "network.icon-offline": glyph,
    "media.icon": glyph,
    "media.icon-playing": glyph,
    "media.icon-paused": glyph,
    "bluetooth.icon": glyph,
    "bluetooth.icon-off": glyph,
    "bluetooth.icon-on": glyph,
    "bluetooth.icon-connected": glyph,
    "power.icon": glyph,
    "power.icon-lock": glyph,
    "power.icon-logout": glyph,
    "power.icon-suspend": glyph,
    "power.icon-reboot": glyph,
    "power.icon-poweroff": glyph,
    "battery.icon-charging": glyph,
    "battery.icon-full": glyph,
  },
  scootnotify: {
    ...SHELL,
    ...DEPTH,
    ...BACKDROP,
    "card.enter": { type: "enum", options: ["slide", "fade", "scale", "drop"] },
    "card.exit": { type: "enum", options: ["slide", "fade", "scale", "drop"] },
    "card.mark": { type: "enum", options: ["none", "stripe", "dot", "badge"] },
    "card.shape": { type: "enum", options: ["rounded", "pill"] },
    "card.app-accent": { type: "bool" },
    "title.weight": { type: "int", min: 100, max: 900 },
    "title.spacing": { type: "int", min: -2, max: 8 },
  },
  scootlaunch: { ...SHELL, ...DEPTH, "app-accent": { type: "bool" }, "font-weight": { type: "int", min: 100, max: 900 } },
  scootgreet: { ...SHELL },
  // allowlist.rs SCOOTLOCK_ALLOWLIST: the lock screen's own keys (its colors and font are the greeter's).
  scootlock: { "text-side": { type: "enum", options: ["left", "right", "center"] } },
}

const WALLPAPER_OVERRIDE_KIND: Record<string, LeafKind> = {
  color: COLOR,
  fill: COLOR,
  mode: { type: "enum", options: WALLPAPER_MODES },
  transition: { type: "enum", options: WALLPAPER_TRANSITIONS },
}

/**
 * The value kind of one `[apps.<app>]` key, or `null` when the app's look
 * allowlist does not hold it (allowlist.rs value_kind). Adds the
 * per-output and per-workspace wallpaper override keys `[apps.scoot]`
 * takes, which no fixed list can enumerate.
 */
export function appValueKind(app: string, key: string): LeafKind | null {
  const allow = hasOwn(APP_ALLOWLIST, app) ? APP_ALLOWLIST[app]! : null
  if (!allow) return null
  if (hasOwn(allow, key)) return allow[key]!
  if (app === "scoot" && isWallpaperOverrideKey(key)) {
    const leaf = key.slice(key.lastIndexOf(".") + 1)
    return hasOwn(WALLPAPER_OVERRIDE_KIND, leaf) ? WALLPAPER_OVERRIDE_KIND[leaf]! : null
  }
  return null
}

/** An empty look skeleton (the required tables present, nothing set). */
export function emptyLook(name = "untitled"): Look {
  return {
    schema: SCHEMA_VERSION,
    name,
    palette: {},
    fonts: {},
    opacity: {},
    shape: {},
    effects: {},
    cursor: {},
    apps: {},
    targets: {},
  }
}

/** Whether a dotted path names only own properties (no `__proto__`, `constructor`, `prototype`). */
export function isSafePath(path: string): boolean {
  return path.split(".").every((part) => part !== "" && !UNSAFE_SEGMENTS.has(part))
}

/** Read a dotted leaf path out of a look; own properties only. */
export function getLeaf(look: Look, path: string): unknown {
  if (!isSafePath(path)) return undefined
  let node: unknown = look
  for (const part of path.split(".")) {
    if (node === null || typeof node !== "object" || !hasOwn(node, part)) return undefined
    node = (node as Record<string, unknown>)[part]
  }
  return node
}

/**
 * Write a dotted leaf path; `undefined` deletes it. Creates parent tables
 * (`wallpaper`, `icons`, `night`, `terminal`) as needed. Throws on a path
 * with a `__proto__`, `constructor` or `prototype` segment.
 */
export function setLeaf(look: Look, path: string, value: unknown): void {
  if (!isSafePath(path)) throw new Error(`${path}: not a token path`)
  const parts = path.split(".")
  let node = look as unknown as Record<string, unknown>
  for (const part of parts.slice(0, -1)) {
    if (!hasOwn(node, part) || node[part] === null || typeof node[part] !== "object") node[part] = {}
    node = node[part] as Record<string, unknown>
  }
  const last = parts[parts.length - 1]!
  if (value === undefined) delete node[last]
  else node[last] = value
}
