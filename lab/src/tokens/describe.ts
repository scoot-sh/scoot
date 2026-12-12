// Every settable token path as data, for agents: `lab.describeTokens()`.
// Built from the same tables the setters check against (schema.ts LEAVES and
// APP_ALLOWLIST, lab-ext.ts LAB_LEAVES, desktop.ts DESKTOP_LEAVES), so it
// cannot drift from what `lab.setToken` accepts.

import { DESKTOP_LEAVES } from "./desktop"
import { LAB_LEAVES } from "./lab-ext"
import { APP_ALLOWLIST, LEAVES, PALETTE_REQUIRED, PALETTE_ROLES, type LeafKind } from "./schema"
import { clip } from "../clip"

/**
 * Font families the lab bundles and draws as themselves. Any other family
 * is valid for scoot (fontconfig finds it), but the lab can only draw it
 * with a fallback, so a screenshot will not show it.
 */
export const BUNDLED_FONTS = ["Inter", "JetBrains Mono", "IBM Plex Sans", "IBM Plex Mono", "Fira Code", "Noto Sans Mono", "Fraunces"] as const

/** A family's bundled face, after the aliases the lab's font stacks apply (Nerd Font variants, DroidSansM). */
export function bundledFace(family: string): string | null {
  const alias = family.replace(/ Nerd Font( Mono| Propo)?$/, "").replace(/^DroidSansM$/, "Droid Sans Mono")
  // Noto Sans Mono is Droid Sans Mono's metric-compatible successor.
  const face = alias === "Droid Sans Mono" ? "Noto Sans Mono" : alias
  return (BUNDLED_FONTS as readonly string[]).find((f) => f.toLowerCase() === face.toLowerCase()) ?? null
}

/** Whether a token path names a font family. */
export function isFontPath(path: string): boolean {
  return /^fonts\.(ui|sans|mono)$/.test(path) || path === "lab.display-font" || (path.startsWith("apps.") && /(^|\.)font$/.test(path))
}

/** A warning for a font family the lab does not bundle, or null. */
export function fontWarning(path: string, value: unknown): string | null {
  if (!isFontPath(path) || typeof value !== "string" || bundledFace(value)) return null
  return `${path}: "${clip(value)}" is not bundled in the lab, so it draws with a fallback face (scoot itself uses it if fontconfig finds it). Bundled: ${BUNDLED_FONTS.join(", ")}`
}

function kindOf(k: LeafKind): Record<string, unknown> {
  switch (k.type) {
    case "color":
      return { type: "color", format: "#rrggbb" }
    case "color-alpha":
      return { type: "color", format: "#rrggbb or #rrggbbaa" }
    case "colors16":
      return { type: "colors", count: 16, format: "#rrggbb" }
    case "int":
    case "float":
      return { type: k.type, min: k.min, max: k.max }
    case "enum":
      return { type: "enum", options: [...k.options] }
    case "text":
      return { type: "text", maxLength: k.max }
    case "name":
      return { type: "name", pattern: "^[a-z0-9-]{1,32}$" }
    case "ident":
      return { type: "ident", note: "a family or theme name" }
    case "cursor-accent":
      return { type: "cursor-accent", note: "#rrggbb, or a palette role name" }
    case "path":
      return { type: "path", note: "relative .png/.jpg/.webp/.gif, or https:// with a sha256" }
    case "image-path":
      return { type: "image-path", note: "relative image path" }
    case "glyph":
      return { type: "glyph", note: "one Nerd Font glyph or short text" }
    case "bool":
      return { type: "bool" }
    case "fraction-pair":
      return { type: "fraction-pair", note: "\"X,Y\": two fractions of the width and height, 0 to 1" }
    case "digits":
      return { type: "digits", max: k.max, note: "a whole number as a string" }
  }
}

const FONT_ENUM = { suggested: [...BUNDLED_FONTS], note: "any family is valid; these are the ones the lab draws as themselves" }

/** Palette roles: required, or what each falls back to when unset (resolved.rs). */
export function paletteRoles() {
  return PALETTE_ROLES.map((role) => {
    const leaf = LEAVES.find((l) => l.path === `palette.${role}`)
    return { role, required: (PALETTE_REQUIRED as readonly string[]).includes(role), fallback: leaf?.fallback ?? null, help: leaf?.help ?? null }
  })
}

/** Every settable path, its type, range or options, fallback and help. */
export function describeTokens() {
  const look = LEAVES.map((l) => ({
    path: l.path,
    group: l.group,
    ...kindOf(l.kind),
    ...(isFontPath(l.path) ? { fonts: FONT_ENUM } : {}),
    required: !!l.required,
    fallback: l.fallback ?? null,
    help: l.help ?? null,
  }))
  const ansi = Array.from({ length: 16 }, (_, i) => ({ path: `terminal.colors.${i}`, group: "terminal", type: "color", format: "#rrggbb", help: "one ANSI color (sets the other 15 to foreground if the look has none)" }))
  const apps = Object.entries(APP_ALLOWLIST).flatMap(([app, keys]) =>
    Object.entries(keys).map(([key, kind]) => ({ path: `apps.${app}.${key}`, app, ...kindOf(kind), ...(isFontPath(`apps.${app}.${key}`) ? { fonts: FONT_ENUM } : {}) })),
  )
  const lab = LAB_LEAVES.map((l) => ({
    path: `lab.${l.key}`,
    gap: l.gap,
    type: l.kind,
    ...(l.min !== undefined ? { min: l.min, max: l.max } : {}),
    ...(l.options ? { options: [...l.options] } : {}),
    ...(l.key === "display-font" ? { fonts: FONT_ENUM } : {}),
    help: l.help,
  }))
  const desktop = Object.entries(DESKTOP_LEAVES).map(([k, d]) => ({ path: `desktop.${k}`, ...kindOf(d.kind), optional: !!d.optional }))
  return {
    note: "Set with lab.setToken(path, value) or lab.setTokens({ path: value }); null unsets an optional path. look paths export to look.toml, apps.* to its [apps.<app>] tables, lab.* are lab tokens (a gap effect, drawn only in aspirational mode, or a native presentation switch, exported as comments), desktop.* is user config exported only in look.nix.",
    palette: paletteRoles(),
    fonts: { bundled: [...BUNDLED_FONTS], note: FONT_ENUM.note },
    look: [...look, ...ansi],
    apps,
    lab,
    desktop,
  }
}
