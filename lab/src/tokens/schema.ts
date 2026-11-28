// The look.toml schema, mirroring crates/scoot-look/src/schema.rs (schema 1):
// the same leaf names, types and ranges. A `Look` is the parsed file, keyed
// exactly as TOML spells it ("popup-size", "ring-width"), so import and
// export are a plain walk. `lab` is the design lab's own block of proposed
// tokens (gap effects); it is never written as a TOML table, because scoot
// denies unknown fields: export keeps it in trailing comments.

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
export const WALLPAPER_MODES = ["fill", "fit", "stretch", "center", "tile"] as const
export const WALLPAPER_TRANSITIONS = ["none", "fade", "wipe", "grow"] as const
export const MOTION_DURATION_MAX_MS = 1000

export type Shadow = (typeof SHADOW_STYLES)[number]
export type Fill = (typeof FILL_STYLES)[number]
export type Motion = (typeof MOTION_CURVES)[number]
export type WallpaperMode = (typeof WALLPAPER_MODES)[number]
export type WallpaperTransition = (typeof WALLPAPER_TRANSITIONS)[number]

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
  palette: Partial<Record<PaletteRole, string>>
  terminal?: { colors: string[] }
  fonts: {
    ui?: string
    sans?: string
    mono?: string
    size?: number
    "popup-size"?: number
    "app-size"?: number
    "terminal-size"?: number
    files?: Record<string, string>
    nix?: Record<string, string>
  }
  opacity: { bar?: number; popups?: number; terminal?: number }
  shape: { radius?: number; "ring-width"?: number; "ring-inactive-width"?: number }
  effects: {
    shadow?: Shadow
    fill?: Fill
    motion?: Motion
    "motion-duration-ms"?: number
    "motion-bounce"?: number
  }
  cursor: { theme?: string; size?: number; accent?: string; body?: string }
  wallpaper?: {
    image?: string
    color?: string
    mode?: WallpaperMode
    fill?: string
    sha256?: string
    transition?: WallpaperTransition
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
  | { type: "colors16" }
  | { type: "int"; min: number; max: number }
  | { type: "float"; min: number; max: number; step?: number }
  | { type: "enum"; options: readonly string[] }
  | { type: "text"; max: number }
  | { type: "name" }
  | { type: "ident" }
  | { type: "cursor-accent" }
  | { type: "path" }
  | { type: "bool" }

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
// (site/src/content/docs/reference/look-format.md, schema.rs:75-325).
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

  { path: "terminal.colors", group: "terminal", kind: { type: "colors16" }, help: "exactly 16; none = no foot fragment" },

  { path: "fonts.ui", group: "fonts", kind: { type: "ident" }, required: true },
  { path: "fonts.sans", group: "fonts", kind: { type: "ident" }, required: true },
  { path: "fonts.mono", group: "fonts", kind: { type: "ident" }, required: true },
  { path: "fonts.size", group: "fonts", kind: { type: "float", min: 4, max: 192, step: 0.5 }, required: true, help: "pt; bar px = floor((pt·4+1)/3)" },
  { path: "fonts.popup-size", group: "fonts", kind: { type: "float", min: 4, max: 192, step: 0.5 }, fallback: "size" },
  { path: "fonts.app-size", group: "fonts", kind: { type: "float", min: 4, max: 192, step: 0.5 }, fallback: "12" },
  { path: "fonts.terminal-size", group: "fonts", kind: { type: "float", min: 4, max: 192, step: 0.5 }, fallback: "size" },

  { path: "opacity.bar", group: "opacity", kind: { type: "float", min: 0, max: 1, step: 0.01 }, fallback: "1.0" },
  { path: "opacity.popups", group: "opacity", kind: { type: "float", min: 0, max: 1, step: 0.01 }, fallback: "1.0" },
  { path: "opacity.terminal", group: "opacity", kind: { type: "float", min: 0, max: 1, step: 0.01 }, fallback: "1.0" },

  { path: "shape.radius", group: "shape", kind: { type: "int", min: 0, max: 64 }, fallback: "0" },
  { path: "shape.ring-width", group: "shape", kind: { type: "int", min: 0, max: 64 }, required: true },
  { path: "shape.ring-inactive-width", group: "shape", kind: { type: "int", min: 0, max: 64 }, fallback: "ring-width" },

  { path: "effects.shadow", group: "effects", kind: { type: "enum", options: SHADOW_STYLES }, fallback: "none" },
  { path: "effects.fill", group: "effects", kind: { type: "enum", options: FILL_STYLES }, fallback: "solid" },
  { path: "effects.motion", group: "effects", kind: { type: "enum", options: MOTION_CURVES }, fallback: "none" },
  { path: "effects.motion-duration-ms", group: "effects", kind: { type: "int", min: 0, max: MOTION_DURATION_MAX_MS }, fallback: "app default (bar/notify 250, launch 160)" },
  { path: "effects.motion-bounce", group: "effects", kind: { type: "float", min: 0, max: 1, step: 0.05 }, fallback: "1.0" },

  { path: "cursor.theme", group: "cursor", kind: { type: "ident" }, required: true },
  { path: "cursor.size", group: "cursor", kind: { type: "int", min: 4, max: 256 }, fallback: "24" },
  { path: "cursor.accent", group: "cursor", kind: { type: "cursor-accent" }, fallback: "focus" },
  { path: "cursor.body", group: "cursor", kind: { type: "color" } },

  { path: "wallpaper.image", group: "wallpaper", kind: { type: "path" }, help: "relative .png/.jpg/.webp/.gif, or https:// + sha256" },
  { path: "wallpaper.color", group: "wallpaper", kind: { type: "color" }, help: "mutually exclusive with image" },
  { path: "wallpaper.mode", group: "wallpaper", kind: { type: "enum", options: WALLPAPER_MODES }, fallback: "fill" },
  { path: "wallpaper.fill", group: "wallpaper", kind: { type: "color" }, fallback: "background" },
  { path: "wallpaper.transition", group: "wallpaper", kind: { type: "enum", options: WALLPAPER_TRANSITIONS }, fallback: "none" },

  { path: "icons.theme", group: "icons", kind: { type: "ident" }, fallback: "Adwaita" },
  { path: "night.temperature", group: "night", kind: { type: "int", min: 1000, max: 10000 } },
]

export const LEAF_BY_PATH: ReadonlyMap<string, Leaf> = new Map(LEAVES.map((l) => [l.path, l]))

/** Value kinds for `apps.<app>.<key>` (crates/scoot-look/src/allowlist.rs). */
const COLOR = { type: "color" } as const
const glyph = { type: "text", max: 16 } as const
const SHELL_COLORS = Object.fromEntries(PALETTE_ROLES.map((r) => [`colors.${r}`, COLOR]))
const DEPTH = {
  shadow: { type: "enum", options: SHADOW_STYLES },
  fill: { type: "enum", options: FILL_STYLES },
  motion: { type: "enum", options: MOTION_CURVES },
  "motion-duration-ms": { type: "int", min: 0, max: MOTION_DURATION_MAX_MS },
  "motion-bounce": { type: "float", min: 0, max: 1 },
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
    "appearance.focus_ring_active_color": COLOR,
    "appearance.focus_ring_inactive_color": COLOR,
    "appearance.background_color": COLOR,
    "appearance.corner_radius": { type: "int", min: 0, max: 64 },
    "appearance.cursor_size": { type: "int", min: 4, max: 256 },
    "appearance.cursor_color": COLOR,
    "appearance.cursor_theme": { type: "ident" },
    "wallpaper.image": { type: "path" },
    "wallpaper.color": COLOR,
    "wallpaper.mode": { type: "enum", options: WALLPAPER_MODES },
    "wallpaper.fill": COLOR,
    "wallpaper.transition": { type: "enum", options: WALLPAPER_TRANSITIONS },
  },
  scootbar: {
    "colors.background": COLOR,
    "colors.foreground": COLOR,
    "colors.accent": COLOR,
    "colors.hover": COLOR,
    "colors.dim": COLOR,
    "colors.urgent": COLOR,
    "bar.radius": { type: "int", min: 0, max: 1024 },
    "bar.popup-radius": { type: "int", min: 0, max: 512 },
    "bar.opacity": { type: "float", min: 0, max: 1 },
    "bar.font-size": { type: "int", min: 1, max: 256 },
    "bar.padding": { type: "int", min: 0, max: 1024 },
    "bar.spacing": { type: "int", min: 0, max: 1024 },
    "bar.separator": { type: "int", min: 0, max: 1024 },
    "bar.shadow": DEPTH.shadow,
    "bar.fill": DEPTH.fill,
    "bar.motion": DEPTH.motion,
    "bar.motion-duration-ms": DEPTH["motion-duration-ms"],
    "bar.motion-bounce": DEPTH["motion-bounce"],
    "workspaces.active-color": COLOR,
    "workspaces.inactive-color": COLOR,
    "workspaces.item-gap": { type: "int", min: 1, max: 8 },
    "workspaces.display": { type: "enum", options: ["numbers", "dots"] },
    "workspaces.pill-shape": { type: "enum", options: ["square", "rect", "pill", "circle"] },
    "workspaces.pill-radius": { type: "int", min: 0, max: 64 },
    "workspaces.pill-inset": { type: "int", min: 0, max: 64 },
    "workspaces.disc": { type: "bool" },
    "window-title.icon": glyph,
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
    "card.enter": { type: "enum", options: ["slide", "fade", "scale", "drop"] },
    "card.exit": { type: "enum", options: ["slide", "fade", "scale", "drop"] },
    "card.mark": { type: "enum", options: ["none", "stripe", "dot", "badge"] },
    "card.shape": { type: "enum", options: ["rounded", "pill"] },
    "card.app-accent": { type: "bool" },
    "title.weight": { type: "int", min: 100, max: 900 },
    "title.spacing": { type: "int", min: -2, max: 8 },
  },
  scootlaunch: { ...SHELL, ...DEPTH },
  scootgreet: { ...SHELL },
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

/** Read a dotted leaf path out of a look. */
export function getLeaf(look: Look, path: string): unknown {
  let node: unknown = look
  for (const part of path.split(".")) {
    if (node === null || typeof node !== "object") return undefined
    node = (node as Record<string, unknown>)[part]
  }
  return node
}

/**
 * Write a dotted leaf path; `undefined` deletes it. Creates parent tables
 * (`wallpaper`, `icons`, `night`, `terminal`) as needed.
 */
export function setLeaf(look: Look, path: string, value: unknown): void {
  const parts = path.split(".")
  let node = look as unknown as Record<string, unknown>
  for (const part of parts.slice(0, -1)) {
    if (node[part] === undefined || node[part] === null || typeof node[part] !== "object") node[part] = {}
    node = node[part] as Record<string, unknown>
  }
  const last = parts[parts.length - 1]!
  if (value === undefined) delete node[last]
  else node[last] = value
}
