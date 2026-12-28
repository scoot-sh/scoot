// Scene variant sets: one authored scene as a family (day, dusk, night, the
// light twin). A spec's `variants` each name when they show (`when`: a
// scheme, a time of day, a season) and what they change (`patch`: layer
// params by layer `id`, pins, role remaps, the `time` preset). A variant is
// the base with its patch merged in, validated as a whole scene.
//
// The selection rule is shared with scootbg (crates/scootbg/src/variant.rs),
// and both test it against one file of cases
// (lab/tests/fixtures/wallpaper-variants.json): a variant matches when every
// condition in its `when` holds; each condition weighs scheme 1, time 2,
// season 4; the heaviest match wins, else the base. The weights are bits, so
// two matching variants weigh the same only with the same condition keys,
// which with both matching means the same `when`: refused by the validator.
//
// The `time` preset shifts the palette at render (timePalette) from a fixed
// sun elevation per time, and gives a terrain3d layer with no `hour` the
// light of that time (spec.ts). Pure and DOM-free.

import type { Params } from "./catalog.ts"
import { ROLES, type ColorRef, type Role, type WallPalette } from "./palette.ts"
import { mixOklab } from "../tokens/color.ts"

export const SCHEMES = ["dark", "light"] as const
export type Scheme = (typeof SCHEMES)[number]
export const TIMES = ["dawn", "day", "dusk", "night"] as const
export type TimeOfDay = (typeof TIMES)[number]
/** Lab-only: a season needs a hemisphere, so a location (lab/src/fidelity/approximations/scene-variants.ts). */
export const SEASONS = ["spring", "summer", "autumn", "winter"] as const
export type Season = (typeof SEASONS)[number]

export interface VariantWhen {
  scheme?: Scheme
  time?: TimeOfDay
  season?: Season
}

export interface VariantPatch {
  /** Params by layer id, merged over that layer's (never `type` or `id`). */
  layers?: Record<string, Params>
  /** Pins merged over the base's. */
  pin?: Partial<Record<Role, string>>
  /** Role remaps (from → to) in every color, stops and colors param. */
  roles?: Partial<Record<Role, Role>>
  /** The time preset (timePalette, and a terrain3d layer's hour). */
  time?: TimeOfDay
}

export interface Variant {
  name: string
  when: VariantWhen
  patch: VariantPatch
}

export const VARIANT_LIMITS = {
  /** Variants per scene. */
  variants: 8,
  /** The sum of the base's and every variant's raster cost, in full-canvas passes. */
  raster: 34,
} as const

/** A layer id or a variant name: lowercase, starting with a letter, at most 32 characters. */
export const NAME = /^[a-z][a-z0-9-]{0,31}$/

/** How much each condition weighs: bits, so the heaviest match is unique. */
export const WEIGHTS = { scheme: 1, time: 2, season: 4 } as const

/** What holds now: the look's scheme, the local time of day and the season (each unknown when absent). */
export interface VariantNow {
  scheme?: Scheme
  time?: TimeOfDay
  season?: Season
}

/** A `when`'s weight: the sum of its conditions' weights. */
export function whenWeight(when: VariantWhen): number {
  let w = 0
  for (const k of ["scheme", "time", "season"] as const) if (when[k] !== undefined) w += WEIGHTS[k]
  return w
}

/** Whether every condition in `when` holds `now` (a condition on something unknown does not). */
export function matches(when: VariantWhen, now: VariantNow): boolean {
  for (const k of ["scheme", "time", "season"] as const) if (when[k] !== undefined && when[k] !== now[k]) return false
  return true
}

/** The variant that shows `now`: the heaviest match, or null for the base. */
export function selectVariant(variants: readonly { name: string; when: VariantWhen }[], now: VariantNow): string | null {
  let best: string | null = null
  let weight = 0
  for (const v of variants) {
    const w = whenWeight(v.when)
    if (w > weight && matches(v.when, now)) {
      best = v.name
      weight = w
    }
  }
  return best
}

/** A `when` as a stable key: two variants with one key are refused. */
export const whenKey = (when: VariantWhen) => `${when.scheme ?? ""}/${when.time ?? ""}/${when.season ?? ""}`

/** Remaps a color reference's roles. */
function remapColor(v: unknown, roles: Partial<Record<Role, Role>>): unknown {
  if (typeof v === "string") return (roles as Record<string, Role | undefined>)[v] ?? v
  if (v && typeof v === "object" && !Array.isArray(v) && Array.isArray((v as { mix?: unknown }).mix)) {
    const m = v as { mix: unknown[]; t: unknown }
    return { mix: m.mix.map((r) => remapColor(r, roles)), t: m.t }
  }
  return v
}

/** Remaps a param of kind color, stops or colors; anything else is returned as is. */
export function remapParam(kind: string, v: unknown, roles: Partial<Record<Role, Role>>): unknown {
  if (kind === "color") return remapColor(v, roles)
  if (kind === "colors" && Array.isArray(v)) return v.map((c) => remapColor(c, roles))
  if (kind === "stops" && Array.isArray(v)) return v.map((s) => (Array.isArray(s) && s.length === 2 ? [s[0], remapColor(s[1], roles)] : s))
  return v
}

// --- the time preset's palette ----------------------------------------------------

/** The sun's elevation per time, in degrees: what the palette shift is derived from. */
export const SUN_ELEVATION: Record<TimeOfDay, number> = { dawn: 2, day: 40, dusk: 2, night: -18 }

/** The night sky the sky roles move toward, per role (a deep blue that darkens upward). */
const NIGHT_SKY: Partial<Record<Role, string>> = {
  "sky-top": "#080b1c",
  "sky-mid": "#10163a",
  horizon: "#252b5c",
  glow: "#3a3d74",
  haze: "#1e2448",
}

/**
 * The palette at `time`: night moves the sky roles toward a night sky and
 * the sun roles toward `paper` (a moon), dawn and dusk warm the horizon roles
 * toward `sun-low`, day changes nothing. The amounts follow the sun's
 * elevation (SUN_ELEVATION): below the horizon the night sky takes over,
 * fully at the end of astronomical twilight (-18 degrees); near it the warm
 * light is strongest.
 */
export function timePalette(p: WallPalette, time: TimeOfDay | undefined): WallPalette {
  if (!time || time === "day") return p
  const elev = SUN_ELEVATION[time]
  const out: WallPalette = { ...p }
  // How dark: 0 at the horizon and above, 1 at -18 degrees; how warm: most near the horizon.
  const dark = Math.min(1, Math.max(0, -elev / 18))
  const warm = Math.max(0, 1 - Math.abs(elev) / 8)
  if (warm > 0) {
    const w = 0.32 * warm
    for (const r of ["sky-mid", "horizon", "glow", "haze"] as const) out[r] = mixOklab(p[r], p["sun-low"], r === "sky-mid" ? w * 0.5 : w)
  }
  if (dark > 0) {
    for (const [r, night] of Object.entries(NIGHT_SKY) as [Role, string][]) out[r] = mixOklab(out[r], night, 0.78 * dark)
    out.sun = mixOklab(p.sun, p.paper, 0.85 * dark)
    out["sun-low"] = mixOklab(p["sun-low"], p.paper, 0.7 * dark)
    out.star = mixOklab(p.star, "#ffffff", 0.5 * dark)
  }
  return out
}

/** The terrain3d hour a time gives a layer that names none (undefined: day's, left out). */
export function timeHour(time: TimeOfDay | undefined): "golden" | "blue" | undefined {
  return time === "dawn" || time === "dusk" ? "golden" : time === "night" ? "blue" : undefined
}

export const VARIANT_HELP = `Top-level "variants" (at most ${VARIANT_LIMITS.variants}): one scene as a family. Each is { "name", "when": { "scheme"?: "dark"|"light", "time"?: "dawn"|"day"|"dusk"|"night", "season"?: "spring"|"summer"|"autumn"|"winter" }, "patch": { "layers"?: { <layer id>: params }, "pin"?: { role: "#rrggbb" }, "roles"?: { role: role }, "time"? } }. Give the layers a patch touches an "id" (${NAME.source}). A variant is the base with its patch merged in and must validate as a scene; the base and every variant share a raster budget of ${VARIANT_LIMITS.raster} passes. Selection (shared with scootbg): a variant shows when every condition in its when holds; scheme weighs 1, time 2, season 4; the heaviest match wins, else the base. Two variants with one when are refused, and so is an empty when. Natively scootbg follows the look's scheme and the local clock (dawn 06:00, day 08:00, dusk 18:00, night 20:00 unless [wallpaper.times] says otherwise); season is lab-only. Top-level "time" (also a patch key) shifts the palette from the sun's elevation (night: the sky toward a night sky, the sun toward paper; dawn and dusk: the horizon warms toward sun-low) and gives a terrain3d layer with no hour golden (dawn, dusk) or blue (night).`

/** Every role, for the remap checks. */
export const ROLE_SET: ReadonlySet<string> = new Set(ROLES)

export type { ColorRef }
