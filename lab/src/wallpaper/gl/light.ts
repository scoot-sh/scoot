// The terrain3d layer's light: the `hour` presets and the params they set.
//
// "day" is the original shading (one light tinted by `lit`, sRGB fog by
// distance) and draws exactly what it always drew: a day layer carries no
// light params, its job has no `light`, and the GPU runs the original
// shader. "golden" and "blue" switch to a three-light rig computed in
// linear light with one final gamma: a key light from the sun whose shadow
// is baked per vertex (terrain.ts) and tinted warm at its edge, a sky fill
// from above, a bounce from the side away from the sun, then fog that pools
// in the valleys (an analytic height-fog integral) and brightens toward the
// sun. Each light param left out takes its hour's value.
//
// Pure and DOM-free: the catalog, the validator and Node import it.

import type { ColorRef } from "../palette.ts"

export type Hour = "day" | "golden" | "blue"
export const HOURS: readonly Hour[] = ["day", "golden", "blue"]
export type LitHour = Exclude<Hour, "day">

/** What a lit hour sets: every light param. */
export interface HourLight {
  key: ColorRef
  fill: ColorRef
  bounce: ColorRef
  sunGlow: ColorRef
  keyStrength: number
  penumbra: number
  shadows: number
  keyLine: number
  fogHeight: number
  fogSun: number
}

export const LIGHT_KEYS = ["key", "fill", "bounce", "sunGlow", "keyStrength", "penumbra", "shadows", "keyLine", "fogHeight", "fogSun"] as const satisfies readonly (keyof HourLight)[]

/**
 * The presets. Golden: a strong warm key low over the range, long soft
 * shadows with orange edges, fog in the valleys glowing toward the sun.
 * Blue: the sun has set for all but the peaks (keyLine), so a pink key
 * catches only the snow over a land lit by the violet sky, in deeper fog.
 */
export const HOUR_LIGHT: Record<LitHour, HourLight> = {
  golden: {
    key: { mix: ["yellow", "glow"], t: 0.45 },
    fill: { mix: ["blue", "sky-mid"], t: 0.3 },
    bounce: { mix: ["glow", "far"], t: 0.4 },
    sunGlow: { mix: ["sun", "yellow"], t: 0.4 },
    keyStrength: 3.5,
    penumbra: 0.5,
    shadows: 1,
    keyLine: 0,
    fogHeight: 0.5,
    fogSun: 0.75,
  },
  blue: {
    key: { mix: ["red", "magenta"], t: 0.5 },
    fill: { mix: ["blue", "sky-mid"], t: 0.3 },
    bounce: { mix: ["magenta", "blue"], t: 0.5 },
    sunGlow: { mix: ["magenta", "horizon"], t: 0.5 },
    keyStrength: 2.5,
    penumbra: 0.8,
    shadows: 1,
    keyLine: 0.6,
    fogHeight: 0.8,
    fogSun: 0.35,
  },
}

/** How the hours work, for an agent (lab.describeCatalog().light). */
export const TERRAIN_LIGHT_HELP =
  'terrain3d "hour" picks the light. "day" (the default) is one light tinted by lit and fog by distance. "golden" and "blue" light the land with a key (the sun, from azimuth and elevation, its cast shadow baked per vertex), a sky fill from above and a bounce from the side away from the sun, in linear light, then add fog that pools in valleys (fogHeight) and turns toward sunGlow near the sun (fogSun). They set key, fill, bounce, sunGlow, keyStrength, penumbra, shadows, keyLine, fogHeight and fogSun; name any of these to change it. "blue" sets keyLine so only the peaks keep the sun: give it a blue-hour sky (no sun disc) and a violet fogColor. Light roles give the light its hue only (its brightness is the strength), so a dark palette lights the land as much as a light one. The light params are refused with hour "day"; lit is day\'s tint and unused by "golden" and "blue" (key replaces it). Set fogColor to the sky\'s color at the horizon, as with day.'

const fmt = (v: unknown) => (typeof v === "number" ? String(v) : JSON.stringify(v))

/** A light param's help suffix: what each hour sets it to when it is left out. */
export const presetNote = (k: keyof HourLight) => `left out: the hour's (golden ${fmt(HOUR_LIGHT.golden[k])}, blue ${fmt(HOUR_LIGHT.blue[k])})`

/**
 * The refusal of a terrain3d layer's light params (its catalog `check`, on
 * the normalized params): they need a lit hour. A light param the spec left
 * out is never filled in, so one present here was named. `lit` is not
 * refused under a lit hour, only unused: the normalized spec always carries
 * it, and validating a normalized spec again must accept it.
 */
export function checkLight(p: Record<string, unknown>): string | null {
  if ((p.hour ?? "day") !== "day") return null
  const named = LIGHT_KEYS.filter((k) => Object.prototype.hasOwnProperty.call(p, k))
  return named.length ? `${named.join(", ")} ${named.length > 1 ? "need" : "needs"} hour "golden" or "blue" (hour "day" is the one-light shading, tinted by lit)` : null
}

/** A lit hour's light, resolved to hex, as the renderer gets it. */
export interface TerrainLight {
  hour: LitHour
  key: string
  fill: string
  bounce: string
  sunGlow: string
  keyStrength: number
  penumbra: number
  shadows: number
  keyLine: number
  fogHeight: number
  fogSun: number
}

/**
 * A normalized layer's light, or undefined for day (the job then has no
 * `light` key at all, so a day layer's job, and its cache key, are what they
 * were before hours existed). Params left out take the hour's values.
 */
export function resolveLight(p: Record<string, unknown>, color: (v: unknown) => string): TerrainLight | undefined {
  const hour = (p.hour ?? "day") as Hour
  if (hour === "day") return undefined
  const preset = HOUR_LIGHT[hour]
  const pick = <K extends keyof HourLight>(k: K): HourLight[K] => (p[k] ?? preset[k]) as HourLight[K]
  return {
    hour,
    key: color(pick("key")),
    fill: color(pick("fill")),
    bounce: color(pick("bounce")),
    sunGlow: color(pick("sunGlow")),
    keyStrength: pick("keyStrength"),
    penumbra: pick("penumbra"),
    shadows: pick("shadows"),
    keyLine: pick("keyLine"),
    fogHeight: pick("fogHeight"),
    fogSun: pick("fogSun"),
  }
}
