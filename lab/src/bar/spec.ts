// A declarative bar design: which modules sit in which section, the bar's
// outline and module chrome, and its spacing. Every field maps to a key
// native scootbar already reads (src/scootbar/config_parse.blood), so a
// design exported here runs as is (`scootbar daemon --check --config`):
// lab == native without a native change.
//
// `barToml` writes the design over scootbar's built-in default
// (resources/default-bar.toml), keeping its module tables (the icon
// paths, `[bell.notifications]`), so only the structure changes.

import { parse, stringify } from "smol-toml"
import { DEFAULT_BAR_SOURCE } from "../tokens/default-bar"
import { BAR_CHROMES, BAR_SHAPES, PILL_SHAPES, type BarChrome, type BarShape, type PillShape } from "../tokens/desktop"

/** The modules the built-in default bar places (default-bar.toml). */
export const BAR_MODULES = ["workspaces", "minimap", "window-title", "activities", "agent", "network", "volume", "battery", "bluetooth", "media", "brightness", "tray", "notifications", "clock", "power"] as const
export type BarModule = (typeof BAR_MODULES)[number]

/** `margin = "gap"` floats the bar on the windows' grid; `flush` sets no margin (scootbar's default, 0). */
export const BAR_MARGINS = ["gap", "flush"] as const
export type BarMargin = (typeof BAR_MARGINS)[number]

/**
 * The bar's height is scootbar's default (no `height` key is written), 28
 * px, and `bar.radius` is refused above half of it.
 */
export const MAX_RADIUS = 14

export interface BarDesign {
  version: 1
  left: BarModule[]
  center: BarModule[]
  right: BarModule[]
  /** `bar.shape`. */
  shape: BarShape
  /** `bar.chrome`. */
  chrome: BarChrome
  /** `bar.margin`: "gap" or none. */
  margin: BarMargin
  /** `bar.radius`, 0 to 14. */
  radius: number
  /** `bar.padding`, 0 to 24. */
  padding: number
  /** `bar.spacing`, 0 to 16. */
  spacing: number
  /** `bar.opacity`, 0.5 to 1. */
  opacity: number
  /** `workspaces.pill-shape`. */
  workspaces: PillShape
  /** `window-title.app-dot`. */
  titleDot: boolean
}

const RANGES = { radius: [0, MAX_RADIUS], padding: [0, 24], spacing: [0, 16], opacity: [0.5, 1] } as const

/** The JSON Schema (draft 2020-12) of a bar design. */
export function barJsonSchema(): Record<string, unknown> {
  const section = { type: "array", items: { enum: [...BAR_MODULES] }, uniqueItems: true }
  return {
    $schema: "https://json-schema.org/draft/2020-12/schema",
    $id: "https://scoot.sh/schema/bar-design.json",
    title: "scootbar bar design",
    description: "A bar's structure: modules per section, shape, chrome and spacing. Each field is a bar.toml key; a module appears at most once across the sections.",
    type: "object",
    additionalProperties: false,
    required: ["version", "left", "center", "right", "shape", "chrome", "margin", "radius", "padding", "spacing", "opacity", "workspaces", "titleDot"],
    properties: {
      version: { const: 1 },
      left: { ...section, description: "the left section, outer edge first" },
      center: { ...section, description: "the center section" },
      right: { ...section, description: "the right section; the last module sits at the far edge" },
      shape: { enum: [...BAR_SHAPES], description: "bar.shape: span (one fill), islands (a capsule per section), island (one centered capsule)" },
      chrome: { enum: [...BAR_CHROMES], description: "bar.chrome: none, chips (a capsule under each module) or separators (hairlines)" },
      margin: { enum: [...BAR_MARGINS], description: 'bar.margin: "gap" floats the bar on the windows\' grid; flush sets none. islands and island need gap' },
      radius: { type: "integer", minimum: RANGES.radius[0], maximum: RANGES.radius[1], description: "bar.radius, px (at most half the 28 px bar)" },
      padding: { type: "integer", minimum: RANGES.padding[0], maximum: RANGES.padding[1], description: "bar.padding, px at each end" },
      spacing: { type: "integer", minimum: RANGES.spacing[0], maximum: RANGES.spacing[1], description: "bar.spacing, px between modules (chips widen it to 4)" },
      opacity: { type: "number", minimum: RANGES.opacity[0], maximum: RANGES.opacity[1], description: "bar.opacity" },
      workspaces: { enum: [...PILL_SHAPES], description: "workspaces.pill-shape" },
      titleDot: { type: "boolean", description: "window-title.app-dot: the app-color dot before the title" },
    },
  }
}

export interface BarValidation {
  ok: boolean
  /** Why the design is refused: each a sentence naming the field. */
  errors: string[]
  /** What is valid but works against the design. */
  warnings: string[]
  design?: BarDesign
}

/** A value for an error message: a quoted, clipped string, or its type (never throws, unlike JSON.stringify on a BigInt or a cycle). */
function describe(v: unknown): string {
  return typeof v === "string" ? JSON.stringify(v.slice(0, 40)) : v === null ? "null" : Array.isArray(v) ? "a list" : typeof v
}

const isObj = (v: unknown): v is Record<string, unknown> => typeof v === "object" && v !== null && !Array.isArray(v)

/** Check a design; `design` is set (a clean copy) only when there are no errors. */
export function validateBar(spec: unknown): BarValidation {
  const errors: string[] = []
  const warnings: string[] = []
  if (!isObj(spec)) return { ok: false, errors: ["a bar design is an object (lab.barSchema())"], warnings }
  const known = new Set(Object.keys(barJsonSchema().properties as object))
  for (const k of Object.keys(spec)) if (!known.has(k)) errors.push(`${k}: not a bar design field`)
  if (spec.version !== 1) errors.push("version: must be 1")
  const seen = new Set<string>()
  const sections: Record<"left" | "center" | "right", BarModule[]> = { left: [], center: [], right: [] }
  for (const s of ["left", "center", "right"] as const) {
    const list = spec[s]
    if (!Array.isArray(list)) {
      errors.push(`${s}: a list of modules`)
      continue
    }
    for (const m of list) {
      if (typeof m !== "string" || !(BAR_MODULES as readonly string[]).includes(m)) errors.push(`${s}: ${describe(m)} is not a module (${BAR_MODULES.join(", ")})`)
      else if (seen.has(m)) errors.push(`${s}: ${m} is already placed`)
      else {
        seen.add(m)
        sections[s].push(m as BarModule)
      }
    }
  }
  if (seen.size === 0 && !errors.some((e) => /^(left|center|right):/.test(e))) errors.push("left, center, right: the bar shows nothing")
  const oneOf = <T extends string>(key: string, names: readonly T[]): T | undefined => {
    const v = spec[key]
    if (typeof v === "string" && (names as readonly string[]).includes(v)) return v as T
    errors.push(`${key}: one of ${names.join(", ")}`)
    return undefined
  }
  const shape = oneOf("shape", BAR_SHAPES)
  const chrome = oneOf("chrome", BAR_CHROMES)
  const margin = oneOf("margin", BAR_MARGINS)
  const workspaces = oneOf("workspaces", PILL_SHAPES)
  const num = (key: keyof typeof RANGES, int: boolean): number | undefined => {
    const v = spec[key]
    const [lo, hi] = RANGES[key]
    if (typeof v !== "number" || !Number.isFinite(v) || (int && !Number.isInteger(v)) || v < lo || v > hi) {
      errors.push(`${key}: ${int ? "a whole number" : "a number"} from ${lo} to ${hi}`)
      return undefined
    }
    return v
  }
  const radius = num("radius", true)
  const padding = num("padding", true)
  const spacing = num("spacing", true)
  const opacity = num("opacity", false)
  if (typeof spec.titleDot !== "boolean") errors.push("titleDot: true or false")
  // Coherence the native bar does not refuse, but which defeats the design.
  if ((shape === "islands" || shape === "island") && margin === "flush")
    errors.push(`shape: ${shape} floats capsules on the grid; it needs margin "gap" (a flush capsule bar touches the output's edge)`)
  if (workspaces === "underline" && chrome === "chips") warnings.push("workspaces: an underline inside a chip reads as two indicators; pair it with chrome none or separators")
  if (chrome === "chips" && radius !== undefined && radius > 0 && radius < 6) warnings.push("radius: chips take the bar's radius less 4 px; under 6 they are nearly square but not quite")
  if (margin === "flush" && radius !== undefined && radius > 0 && shape === "span") warnings.push("radius: a flush span bar rounds corners against the output's edge")
  if (errors.length) return { ok: false, errors, warnings }
  const design: BarDesign = {
    version: 1,
    ...sections,
    shape: shape!,
    chrome: chrome!,
    margin: margin!,
    radius: radius!,
    padding: padding!,
    spacing: spacing!,
    opacity: Math.round(opacity! * 100) / 100,
    workspaces: workspaces!,
    titleDot: spec.titleDot as boolean,
  }
  return { ok: true, errors, warnings, design }
}

/**
 * Measured paint cost, µs at 1x, median: a full repaint and a module's
 * tick (dev/benches/scootbar/bar-shape-chrome/README.md, run at e54e595:
 * 1920x36, three modules, radius 14, opacity 0.86, the soft shadow).
 */
export const BAR_COST: Readonly<Record<string, { full: number; tick: number }>> = {
  "span/none": { full: 174.3, tick: 1.3 },
  "islands/none": { full: 70.2, tick: 6.5 },
  "island/none": { full: 52.1, tick: 5.8 },
  "span/chips": { full: 191.8, tick: 5.0 },
  "islands/chips": { full: 81.4, tick: 9.4 },
  "span/separators": { full: 174.9, tick: 1.3 },
}

export interface BarCost {
  fullUs: number
  tickUs: number
  /** "measured", or the combination whose numbers stand in. */
  basis: string
  note: string
}

/** The design's paint cost from the measured table; an unmeasured pair borrows its nearest. */
export function barCost(d: Pick<BarDesign, "shape" | "chrome">): BarCost {
  const key = `${d.shape}/${d.chrome}`
  const exact = BAR_COST[key]
  // Separators draw a 1 px line per gap: measured equal to none on span.
  const near = exact ? key : d.chrome === "separators" ? `${d.shape}/none` : d.shape === "island" ? "islands/chips" : key
  const c = BAR_COST[near]!
  const basis = exact ? "measured" : near
  const note =
    `${c.full} µs a full repaint, ${c.tick} µs a clock tick at 1x (soft shadow, 1920 px)` +
    (exact ? "" : `; not measured, ${near}'s numbers stand in`) +
    (d.shape === "span" ? "" : "; the capsule buffer declares no opaque region, so the compositor blends the whole strip")
  return { fullUs: c.full, tickUs: c.tick, basis, note }
}

/**
 * Where scootbar reads its file (src/scootbar/config_parse.blood
 * `default_path`): `$XDG_CONFIG_HOME/scoot/bar.toml`, `~/.config` when unset.
 */
export const BAR_TOML_PATH = "~/.config/scoot/bar.toml ($XDG_CONFIG_HOME/scoot/bar.toml)"

const HEADER = `# A generated bar (scoot design lab: lab.generateBar / lab.composeBar).
# The structure below is the design; the module tables are scootbar's
# built-in default's (resources/default-bar.toml), so the icons match.
`

/** The design as bar.toml: the built-in default with the design's keys over it. */
export function barToml(d: BarDesign): string {
  const base = parse(DEFAULT_BAR_SOURCE) as Record<string, unknown>
  // The default's [bar] keys stay; the design's own keys go over them.
  const bar: Record<string, unknown> = { ...(base.bar as Record<string, unknown> | undefined) }
  if (d.margin === "gap") bar.margin = "gap"
  else delete bar.margin
  Object.assign(bar, { radius: d.radius, opacity: d.opacity, padding: d.padding, spacing: d.spacing, shape: d.shape, chrome: d.chrome })
  const out: Record<string, unknown> = { left: [...d.left], center: [...d.center], right: [...d.right], bar }
  for (const [k, v] of Object.entries(base)) {
    if (k === "left" || k === "center" || k === "right" || k === "bar") continue
    out[k] = v
  }
  out.workspaces = { ...(out.workspaces as object), "pill-shape": d.workspaces }
  out["window-title"] = { ...(out["window-title"] as object), "app-dot": d.titleDot }
  return HEADER + stringify(out) + "\n"
}
