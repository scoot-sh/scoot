// Proposed tokens for looks scoot cannot draw yet. Each one switches on a
// gap effect (see ../fidelity.ts). They live outside scoot's schema: export
// writes them as `# lab.<key> = <value>` comments after the valid TOML, and
// import reads those comments back, so a look round-trips through the lab
// and still validates in scoot.

import type { GapId } from "../fidelity"
import { validateSpec, type SceneSpec } from "../wallpaper/spec.ts"
import { clip } from "../clip"

export interface LabExt {
  /** Extra surface steps above `palette.surface`: [surface-2, surface-3]. */
  "surface-2"?: string
  "surface-3"?: string
  /** Foreground alpha of 1 px hairline borders on floating surfaces, 0..0.4. */
  hairline?: number
  /** White alpha of the 1 px top-edge highlight, 0..0.4. */
  highlight?: number
  /** live = backdrop blur of whatever is behind; baked = pre-blurred wallpaper under the bar only. */
  glass?: "none" | "live" | "baked"
  /** Backdrop blur radius in px. */
  "glass-blur"?: number
  /** Gradient on the active ring: two hex stops and an angle. */
  "ring-gradient"?: [string, string]
  "ring-gradient-angle"?: number
  "window-shadow"?: "none" | "soft" | "deep"
  /** Selected rows as foreground at this alpha instead of the accent fill. */
  "state-alpha"?: number
  "bar-edge"?: "top" | "bottom" | "left" | "right"
  /** Film grain opacity over the wallpaper, 0..0.2. */
  grain?: number
  /** Desktop dim behind the launcher, 0..0.8. */
  scrim?: number
  /** A second family for the bar clock. */
  "display-font"?: string
  /** Letter-spacing in em, -0.05..0.1. */
  tracking?: number
  "tabular-nums"?: boolean
  "unfocused-dim"?: number
  "launcher-hints"?: boolean
  /** Multi-stop wallpaper gradient: stops and an angle. */
  "wallpaper-gradient"?: string[]
  "wallpaper-gradient-angle"?: number
  /** Tween hover colors (scootui swaps instantly). */
  transitions?: boolean
  /** Anti-aliased window corners instead of the compositor's staircase. */
  "aa-corners"?: boolean
  /** Corner profile of every rounded shape: circular arcs or continuous (squircle). */
  corners?: "circular" | "continuous"
  /** Nested radii = outer radius minus the inset. */
  concentric?: boolean
  /** Notification card: scootnotify's native card, or with the extras it does not draw yet. */
  "notify-card"?: "native" | "header"
  /** Notification stack (https://linear.app/yackey-labs/document/notifications-in-scoot-design-thesis-4743ed8309d9): the Wash list (native default), the deck (native `stack = "deck"`), or tether (a column map under each card, not native). */
  "notify-direction"?: "wash" | "deck" | "tether"
  /** Draw emoji in color in notification text. */
  "color-emoji"?: boolean
  /** Wallpaper scroll factor relative to the strip, 0..0.5. */
  parallax?: number
  /** Strip glyph in notification headers pointing at the sender's column. */
  "notify-origin"?: boolean
  /** The agent's cursor, ring and bar chip color. */
  "agent-color"?: string
  /** Launcher layout: scootlaunch's today, or Spotlight-style. */
  "launcher-style"?: "native" | "spotlight"
  /** The wallpaper as a scene spec (src/wallpaper/): rendered live, re-themed by the palette. */
  "wallpaper-scene"?: SceneSpec
  /** baked = translucent windows show the pre-blurred wallpaper. */
  "window-glass"?: "none" | "baked"
  /** Background alpha of app panels (headerbars, sidebars) under window glass, 0.3..1. */
  "window-glass-alpha"?: number
}

export type LabKey = keyof LabExt

export interface LabLeaf {
  key: LabKey
  /** The gap this token shows; `undefined` when the token picks a native presentation. */
  gap?: GapId
  kind: "color" | "alpha" | "int" | "float" | "enum" | "bool" | "text" | "colors" | "color-pair" | "scene"
  min?: number
  max?: number
  step?: number
  options?: readonly string[]
  /** Values that switch on a different gap than `gap` (glass=baked). */
  gapByValue?: Readonly<Record<string, GapId>>
  help: string
}

export const LAB_LEAVES: LabLeaf[] = [
  { key: "surface-2", gap: "surface-levels", kind: "color", help: "launcher card, input field" },
  { key: "surface-3", gap: "surface-levels", kind: "color", help: "hovered rows, popup inputs" },
  { key: "hairline", gap: "hairline", kind: "alpha", min: 0, max: 0.4, step: 0.01, help: "fg alpha of 1 px borders" },
  { key: "highlight", gap: "top-highlight", kind: "alpha", min: 0, max: 0.4, step: 0.01, help: "white alpha of the top edge" },
  { key: "glass", gap: "backdrop-blur", kind: "enum", options: ["none", "live", "baked"], gapByValue: { baked: "wallpaper-preblur" }, help: "live: blur behind every translucent surface; baked: pre-blurred wallpaper under the bar" },
  { key: "glass-blur", gap: "backdrop-blur", kind: "int", min: 0, max: 64, step: 1, help: "blur radius, px" },
  { key: "ring-gradient", gap: "gradient-ring", kind: "color-pair", help: "two stops for the active ring" },
  { key: "ring-gradient-angle", gap: "gradient-ring", kind: "int", min: 0, max: 360, step: 5, help: "degrees" },
  { key: "window-shadow", gap: "window-shadow", kind: "enum", options: ["none", "soft", "deep"], help: "shadow under windows" },
  { key: "state-alpha", gap: "alpha-states", kind: "alpha", min: 0, max: 0.4, step: 0.01, help: "selected row = fg at this alpha" },
  { key: "bar-edge", gap: "bar-vertical", kind: "enum", options: ["top", "bottom", "left", "right"], help: "left/right are not drawn yet" },
  { key: "grain", gap: "grain", kind: "alpha", min: 0, max: 0.2, step: 0.005, help: "noise over the wallpaper" },
  { key: "scrim", gap: "launcher-scrim", kind: "alpha", min: 0, max: 0.8, step: 0.05, help: "dim behind the launcher" },
  { key: "display-font", gap: "display-font", kind: "text", help: "family for the bar clock" },
  { key: "tracking", gap: "letter-spacing", kind: "float", min: -0.05, max: 0.1, step: 0.005, help: "em" },
  { key: "tabular-nums", gap: "tabular-nums", kind: "bool", help: "fixed-width digits in the bar" },
  { key: "unfocused-dim", gap: "focus-dim", kind: "alpha", min: 0, max: 0.6, step: 0.02, help: "darken unfocused windows" },
  { key: "launcher-hints", gap: "launcher-hints", kind: "bool", help: "footer with key hints" },
  { key: "wallpaper-gradient", gap: "procedural-wallpaper", kind: "colors", help: "2-4 stops, replaces the image" },
  { key: "wallpaper-gradient-angle", gap: "procedural-wallpaper", kind: "int", min: 0, max: 360, step: 5, help: "degrees" },
  { key: "transitions", gap: "hover-transition", kind: "bool", help: "tween hover colors" },
  { key: "aa-corners", gap: "aa-window-corners", kind: "bool", help: "smooth window corners" },
  { key: "corners", gap: "continuous-corners", kind: "enum", options: ["circular", "continuous"], help: "continuous = squircle on every rounded shape" },
  { key: "concentric", gap: "concentric-radii", kind: "bool", help: "nested radius = outer minus inset" },
  { key: "notify-card", gap: "notify-header-card", kind: "enum", options: ["native", "header"], help: "header = the card with its gap extras (600 title, image, lit edge)" },
  // A native presentation switch, not a gap: both the deck and the tether
  // ship (crates/scootnotify view/, YAC-524). The tether draws on the
  // hovered card.
  { key: "notify-direction", kind: "enum", options: ["wash", "deck", "tether"], help: "wash list (native), deck (native stack = \"deck\"), tether (native column map on hover)" },
  { key: "color-emoji", gap: "color-emoji", kind: "bool", help: "color emoji in notification text" },
  { key: "parallax", gap: "wallpaper-parallax", kind: "float", min: 0, max: 0.5, step: 0.01, help: "wallpaper scroll / strip scroll" },
  { key: "notify-origin", gap: "notify-origin", kind: "bool", help: "column glyph in notification headers" },
  { key: "agent-color", gap: "agent-presence", kind: "color", help: "agent cursor, ring and chip" },
  { key: "launcher-style", gap: "spotlight-launcher", kind: "enum", options: ["native", "spotlight"], help: "spotlight = upper third, large field" },
  { key: "wallpaper-scene", gap: "procedural-wallpaper", kind: "scene", help: "scene spec JSON (lab.describeCatalog())" },
  { key: "window-glass", gap: "window-glass", kind: "enum", options: ["none", "baked"], help: "baked: translucent windows over the pre-blurred wallpaper" },
  { key: "window-glass-alpha", gap: "window-glass", kind: "alpha", min: 0.3, max: 1, step: 0.02, help: "app panel alpha under glass" },
]

export const LAB_LEAF_BY_KEY: ReadonlyMap<string, LabLeaf> = new Map(LAB_LEAVES.map((l) => [l.key, l]))

/**
 * Lab tokens whose effect scoot now draws natively, so a look no longer
 * needs them: read quietly and dropped. `minimap` is scootbar's `minimap`
 * module, placed in the look's bar.toml; `app-accents` is the shared app
 * color (scoot-look app_color.rs), on by default in the launcher
 * (`app-accent`) and the notifier (`card.app-accent`); `ui-weight` is the
 * look's `fonts.ui-weight` (import moves an old value there, toml.ts);
 * `ring-glow` is `shape.ring-glow`, scoot's `focus_ring_glow`.
 */
export const RETIRED_LAB_KEYS: ReadonlySet<string> = new Set(["minimap", "app-accents", "ui-weight", "ring-glow"])

/**
 * Lab tokens scoot now reads natively under a look key of its own: an old
 * lab file's comment is read as that key (`[apps.scootbar]`), unless the
 * look sets it already, with an import warning saying so (scoot itself
 * ignores the comment until the look is exported again). `bar-shape` is scootbar's `bar.shape`;
 * `workspace-style = "underline"` is `workspaces.pill-shape = "underline"`
 * (`"native"` was the look's own pill, so it maps to nothing).
 */
export const MOVED_LAB_KEYS: Readonly<Record<string, (v: unknown) => [string, string] | null | undefined>> = {
  // `[key, value]` to set, `null` for a value that maps to nothing
  // (`"native"`), `undefined` for one the old token never took.
  "bar-shape": (v) => (v === "span" || v === "island" || v === "islands" ? ["bar.shape", v] : undefined),
  "workspace-style": (v) => (v === "underline" ? ["workspaces.pill-shape", "underline"] : v === "native" ? null : undefined),
}

/** Whether a lab token is set to something that changes the picture. */
export function labKeyActive(ext: LabExt, key: LabKey): boolean {
  const v = ext[key]
  if (v === undefined || v === null) return false
  switch (key) {
    case "glass":
      return v === "live" || v === "baked"
    case "corners":
      return v === "continuous"
    case "notify-card":
      return v === "header"
    case "notify-direction":
      return false // a native presentation switch, not a gap
    case "launcher-style":
      return v === "spotlight"
    case "window-shadow":
      return v !== "none"
    case "bar-edge":
      return v === "left" || v === "right"
    case "window-glass":
      return v === "baked"
    case "ring-gradient-angle":
    case "wallpaper-gradient-angle":
    case "glass-blur":
    case "window-glass-alpha":
      return false // modifiers only
    default:
      if (typeof v === "number") return v !== 0
      if (typeof v === "boolean") return v
      if (Array.isArray(v)) return v.length > 0
      if (typeof v === "object") return true
      return v !== ""
  }
}

/** The gap ids a lab block switches on. */
export function activeGaps(ext: LabExt | undefined): GapId[] {
  if (!ext) return []
  const out = new Set<GapId>()
  for (const leaf of LAB_LEAVES) {
    if (!labKeyActive(ext, leaf.key)) continue
    const gap = gapOf(leaf, ext[leaf.key])
    if (gap) out.add(gap)
  }
  return [...out]
}

/** Whether a leaf can switch on gap `id` (its own gap or one of its values'). */
export function leafTouches(leaf: LabLeaf, id: string): boolean {
  return (leaf.gap !== undefined && leaf.gap === id) || Object.values(leaf.gapByValue ?? {}).some((g) => g === id)
}

/** The gap a set leaf switches on: its value's own gap, else the leaf's (none for a native switch). */
export function gapOf(leaf: LabLeaf, value: unknown): GapId | null {
  return (typeof value === "string" && leaf.gapByValue && Object.prototype.hasOwnProperty.call(leaf.gapByValue, value) && leaf.gapByValue[value]) || leaf.gap || null
}

/**
 * Concentric radius: the inner shape's radius is the outer radius minus
 * the inset between them, never below `min` and never above half the
 * inner shape's smaller side.
 */
export function innerRadius(outer: number, inset: number, innerSide = Infinity, min = 0): number {
  const r = Math.max(min, Math.round(outer - inset))
  return Math.max(0, Math.min(r, Math.floor(innerSide / 2)))
}

/** Validate a lab block; returns `path: message` strings. */
export function validateLab(ext: LabExt): string[] {
  const errors: string[] = []
  const hex = /^#[0-9a-fA-F]{6}$/
  for (const [key, value] of Object.entries(ext)) {
    const leaf = LAB_LEAF_BY_KEY.get(key)
    if (!leaf) {
      errors.push(`lab.${clip(key)}: unknown lab token`)
      continue
    }
    const bad = (m: string) => errors.push(`lab.${key}: ${m}`)
    switch (leaf.kind) {
      case "color":
        if (typeof value !== "string" || !hex.test(value)) bad("must be #rrggbb")
        break
      case "color-pair":
        if (!Array.isArray(value) || value.length !== 2 || !value.every((v) => typeof v === "string" && hex.test(v)))
          bad("must be two #rrggbb stops")
        break
      case "colors":
        if (!Array.isArray(value) || value.length < 2 || value.length > 4 || !value.every((v) => typeof v === "string" && hex.test(v)))
          bad("must be 2 to 4 #rrggbb stops")
        break
      case "alpha":
      case "int":
      case "float":
        if (typeof value !== "number" || Number.isNaN(value)) bad("must be a number")
        else if ((leaf.min !== undefined && value < leaf.min) || (leaf.max !== undefined && value > leaf.max))
          bad(`must be ${leaf.min} to ${leaf.max}`)
        else if (leaf.kind === "int" && !Number.isInteger(value)) bad("must be a whole number")
        break
      case "enum":
        if (!leaf.options?.includes(String(value))) bad(`must be one of ${leaf.options?.join(", ")}`)
        break
      case "bool":
        if (typeof value !== "boolean") bad("must be true or false")
        break
      case "text":
        if (typeof value !== "string" || value.length > 64) bad("must be text up to 64 characters")
        break
      case "scene": {
        const r = validateSpec(value)
        if (!r.spec) bad(`not a valid scene spec: ${r.errors.slice(0, 3).join("; ")}`)
        break
      }
    }
  }
  return errors
}

/**
 * A sample of gap effects layered on any look, for seeing what each would
 * add (the Gaps tab's "Try" button and the agent's examples). Not a look.
 */
export const GAP_SAMPLE: LabExt = {
  hairline: 0.1,
  highlight: 0.12,
  glass: "live",
  "glass-blur": 22,
  "window-shadow": "deep",
  "aa-corners": true,
  scrim: 0.35,
  "launcher-hints": true,
  "tabular-nums": true,
  "unfocused-dim": 0.16,
  transitions: true,
}
