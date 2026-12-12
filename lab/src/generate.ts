// The wallpaper generator: the Generate tab's logic, also `lab.generateScene`
// for an agent, so a person and an agent build the same spec. A scene to
// start from (the slot's own, a look's, a library scene) is restyled with one
// of the catalog's recipes (flat, duotone, lineart, pixel), its terrain given
// a shape and an hour, and reseeded; lab.sweep then draws and scores the
// variants and the one you keep goes through lab.generateFromSeeds and
// lab.composeWallpaper. Nothing here draws; only keepVariant changes a look.

import type { Slot } from "./edit"
import { composeWallpaper, seedLook, slotOf, target, unpin } from "./design"

export { unpin }
import { state } from "./state"
import { clip } from "./clip"
import { PRESETS } from "./tokens/presets"
import { SCENES, sceneByName } from "./wallpaper/library.ts"
import { glSupport, NO_WEBGL } from "./wallpaper/gl/bitmaps.ts"
import { HOURS, LIGHT_KEYS, type Hour } from "./wallpaper/gl/light.ts"
import { SHAPES, SHAPE_PARAMS, type Shape } from "./wallpaper/gl/shapes.ts"
import { isSubject, PRIMITIVE_BY_TYPE } from "./wallpaper/catalog.ts"
import { describeCatalog, specHash, usesGl, validateSpec, type Layer, type SceneSpec } from "./wallpaper/spec.ts"
import { SWEEP_MAX } from "./critique/loop"

type Fail = { ok: false; error: string; errors?: string[] }
const fail = (error: string, errors?: string[]): Fail => (errors ? { ok: false, error, errors } : { ok: false, error })
const isPlain = (v: unknown): v is Record<string, unknown> => !!v && typeof v === "object" && !Array.isArray(v)
const copy = <T>(v: T): T => JSON.parse(JSON.stringify(v)) as T

/** "own" keeps the scene's own style (its filters, if any); the rest are describeCatalog().styles' recipes. */
export const STYLES = ["own", "flat", "duotone", "lineart", "pixel"] as const
export type GenStyle = (typeof STYLES)[number]
/** The largest seed a spec takes. */
export const SEED_MAX = 2147483647
/** Shuffle draws seeds under this, so they stay short enough to read and type. */
export const SHUFFLE_MAX = 100_000

/** Filter layers: each transforms every layer before it. */
const FILTERS = new Set(["duotone", "pixelate", "outline"])

// --- where a scene starts ------------------------------------------------------------

export interface StartScene {
  /** What `from` takes: "current", a look's name, or a library scene's name. */
  value: string
  label: string
  origin: "current" | "look" | "library"
  /** Whether it needs WebGL2 to draw (a shader, terrain3d or scene3d layer, or a style chain). */
  gl: boolean
  /** Whether it has a terrain3d layer (shape and hour apply). */
  terrain: boolean
}

const hasTerrain = (s: SceneSpec) => s.layers.some((l) => l.type === "terrain3d")
const withScene = () => PRESETS.filter((p) => p.look.lab?.["wallpaper-scene"])

/** Every scene to start from: the slot's own (when it has one), each look's, then the library's. */
export function startScenes(slot: Slot = "a"): StartScene[] {
  const out: StartScene[] = []
  const own = target(slot)?.look.lab?.["wallpaper-scene"]
  if (own) out.push({ value: "current", label: `${slot === "a" ? "A" : "B"}'s own scene`, origin: "current", gl: usesGl(own), terrain: hasTerrain(own) })
  for (const p of withScene()) {
    const s = p.look.lab!["wallpaper-scene"]!
    out.push({ value: p.name, label: `${p.look.title ?? p.name}'s scene`, origin: "look", gl: usesGl(s), terrain: hasTerrain(s) })
  }
  // A library scene named like a look is reached by the look's name first (as lab.presetScene does), so it is left out.
  for (const s of SCENES) if (!out.some((o) => o.value === s.name)) out.push({ value: s.name, label: s.title, origin: "library", gl: s.gl, terrain: hasTerrain(s.scene) })
  return out
}

/** The spec `from` names, as a copy: "current" (the slot's own), a look's name, or a library scene's. */
export function startSpec(from: unknown, slot: Slot = "a"): SceneSpec | Fail {
  if (typeof from !== "string" || !from) return fail('from must be "current", a look\'s name or a library scene\'s name')
  if (from === "current") {
    if (!target(slot)) return fail("no look B: turn compare on first")
    const own = target(slot)!.look.lab?.["wallpaper-scene"]
    return own ? copy(own) : fail(`slot ${slot}'s look has no scene of its own (its wallpaper is an image or a color): start from a look's or a library scene`)
  }
  const look = withScene().find((p) => p.name === from)
  if (look) return copy(look.look.lab!["wallpaper-scene"]!)
  const lib = sceneByName(from)
  if (lib) return copy(lib.scene)
  return fail(`no scene named ${clip(from)}; looks with one: ${withScene().map((p) => p.name).join(", ")}; library scenes: ${SCENES.map((s) => s.name).join(", ")}`)
}

// --- style ------------------------------------------------------------------------------

/** The catalog's recipe text per style (describeCatalog().styles), read once. */
let recipes: Record<string, string> | null = null
export function styleRecipe(style: GenStyle): string {
  if (style === "own") return "The scene as it is drawn, with its own filters."
  recipes ??= describeCatalog().styles as Record<string, string>
  return recipes[style] ?? ""
}

/**
 * The scene in a style, following the catalog's recipes. Every style but
 * "own" first drops the scene's own filter layers, so styles never stack:
 * - flat: the scene's subjects (and a `shadowed` layer right after one) over
 *   two flat fills, a field and a ground band from the horizon (flat-planet);
 * - duotone: the scene under a duotone of ground and glow (duotone-range);
 * - lineart: the scene under an outline in ink on a flat ground (ink-range);
 * - pixel: the scene pixelated in mode color, so each cell keeps its color
 *   (pixel-planet).
 * Pure; the spec is normalized (validated) or as given.
 */
export function restyle(given: SceneSpec, style: GenStyle): SceneSpec | Fail {
  if (style === "own") return given
  // A restyle redraws the layers, so the variants' patches (by layer id) no
  // longer fit: they go with the old style.
  const { variants: _, ...spec } = given
  const layers = spec.layers.filter((l) => !FILTERS.has(String(l.type)))
  const name = spec.name ? `${spec.name} (${style})` : undefined
  const out = (ls: Layer[]): SceneSpec => ({ ...spec, ...(name ? { name } : {}), layers: ls })
  switch (style) {
    case "flat": {
      const kept: Layer[] = []
      layers.forEach((l, i) => {
        if (isSubject(PRIMITIVE_BY_TYPE.get(String(l.type)), l)) kept.push(l)
        else if (l.type === "shadowed" && i > 0 && kept.includes(layers[i - 1]!)) kept.push(l)
      })
      if (!kept.length) return fail("flat keeps a scene's subjects (a sun, crescent, emblem, peak, building, skyline, ...) over flat fields, and this scene has none: start from another scene or pick another style")
      return out([
        { type: "fill", color: { mix: ["accent", "sky-mid"], t: 0.55 } },
        { type: "fill", color: { mix: ["accent", "ground"], t: 0.7 }, top: "horizon" },
        ...kept,
      ])
    }
    case "duotone":
      return out([...layers, { type: "duotone", colors: ["ground", "glow"] }])
    case "lineart":
      return out([...layers, { type: "outline", line: "ink", ground: { mix: ["bg", "accent"], t: 0.06 }, weight: 2.5, threshold: 0.03, opacity: 0.9 }])
    case "pixel":
      return out([...layers, { type: "pixelate", cell: 10, mode: "color", smooth: 0 }])
  }
}

// --- terrain -------------------------------------------------------------------------------

/**
 * Every terrain3d layer given a shape and/or an hour (undefined keeps the
 * layer's own). A new shape drops the params another shape owns and the
 * layer's amp (each shape has its own default height: dunes at a mountain's
 * amp would be cliffs); hour "day" drops the light params it refuses. Pure.
 */
export function relight(spec: SceneSpec, o: { shape?: Shape; hour?: Hour }): SceneSpec {
  if (o.shape === undefined && o.hour === undefined) return spec
  return {
    ...spec,
    layers: spec.layers.map((l) => {
      if (l.type !== "terrain3d") return l
      const n: Layer = { ...l }
      if (o.shape !== undefined && (n.shape ?? "mountains") !== o.shape) {
        for (const [k, d] of Object.entries(SHAPE_PARAMS)) if (!(d.shapes as readonly string[]).includes(o.shape)) delete n[k]
        delete n.amp
        // A mountains layer carries no shape key (its hash and job are what they were before shapes).
        if (o.shape === "mountains") delete n.shape
        else n.shape = o.shape
      }
      if (o.hour !== undefined && (n.hour ?? "day") !== o.hour) {
        if (o.hour === "day") {
          for (const k of LIGHT_KEYS) delete n[k]
          delete n.hour
        } else n.hour = o.hour
      }
      return n
    }),
  }
}

// --- seeds and shipped looks --------------------------------------------------------------

/** A scene's hash without its name and description: the picture, whatever it is called. */
const pictureHash = (spec: unknown) => {
  if (!isPlain(spec)) return null
  const { name: _n, description: _d, ...rest } = spec
  return specHash(rest)
}
let shippedHashes: Map<string, string> | null = null

/**
 * The look whose own wallpaper this scene is (the same picture: every layer,
 * param and seed), or null. A generated variant that lands on one is that
 * look's wallpaper, not a new one.
 */
export function shippedTwin(spec: unknown): string | null {
  if (!shippedHashes) {
    shippedHashes = new Map()
    for (const p of withScene()) {
      const h = pictureHash(p.look.lab!["wallpaper-scene"])
      if (h && !shippedHashes.has(h)) shippedHashes.set(h, p.name)
    }
  }
  const h = pictureHash(spec)
  return (h && shippedHashes.get(h)) ?? null
}

/**
 * `n` different seeds for `spec` (1 to SHUFFLE_MAX - 1), none giving a
 * look's own wallpaper back. `random` returns [0, 1); bounded, so a random
 * source that keeps repeating ends with fewer seeds, never a hang.
 */
export function shuffleSeeds(spec: SceneSpec, n: number, random: () => number = Math.random): number[] {
  const want = Math.max(0, Math.min(SWEEP_MAX, Math.floor(n)))
  const out: number[] = []
  for (let tries = 0; out.length < want && tries < want * 50; tries++) {
    const seed = 1 + Math.floor(Math.min(0.999999, Math.max(0, random())) * (SHUFFLE_MAX - 1))
    if (out.includes(seed) || shippedTwin({ ...spec, seed })) continue
    out.push(seed)
  }
  return out
}

/** `n` consecutive seeds from `seed`, kept within 0..SEED_MAX (they count down from the top). */
export function seedRun(seed: number, n: number): number[] {
  const want = Math.max(1, Math.min(SWEEP_MAX, Math.floor(n)))
  const s = Math.max(0, Math.min(SEED_MAX, Math.round(Number.isFinite(seed) ? seed : 0)))
  const start = Math.min(s, SEED_MAX - want + 1)
  return Array.from({ length: want }, (_, i) => start + i)
}

// --- the spec -----------------------------------------------------------------------------

/**
 * Whether the scene `from` names keeps its pinned roles on slot `slot`:
 * only while the slot's palette is still the one those pins were chosen
 * for (the look the scene belongs to, unrepainted). A repainted afterglow
 * drawing afterglow's pinned sky would carry afterglow's colors.
 */
export function pinsFit(from: string, slot: Slot): boolean {
  const t = target(slot)
  if (!t) return false
  const owner = from === "current" ? t.basePreset : from
  const p = withScene().find((x) => x.name === owner)?.look.palette
  if (!p) return false
  const key = (q: { background?: string; foreground?: string; accent?: string }) => `${q.background}|${q.foreground}|${q.accent}`.toLowerCase()
  return key(p) === key(t.look.palette)
}

export interface GenerateSceneOptions {
  /** "current" (the slot's own scene), a look's name or a library scene's name; or give `spec`. */
  from?: unknown
  spec?: unknown
  style?: unknown
  shape?: unknown
  hour?: unknown
  seed?: unknown
  slot?: unknown
  /**
   * "drop": the scene's pinned roles are dropped, so it is drawn in the
   * palette alone; "keep": they stay. The default keeps them only for the
   * "own" style of a scene given by `from` whose look's palette the slot
   * still has (pinsFit), and drops them otherwise: a `spec`, a restyle, or a
   * repainted slot.
   */
  pins?: unknown
}

export interface GeneratedScene {
  ok: true
  spec: SceneSpec
  raster: number
  elements: number
  gl: boolean
  terrain: boolean
  warnings: string[]
  /** The look whose own wallpaper this is (same picture and seed), or null. */
  twin: string | null
}

/**
 * The spec the Generate tab sweeps: a start scene, restyled, its terrain
 * given a shape and hour, reseeded, and validated. Applies nothing. A spec
 * the validator refuses (keep-clear, the raster budget) or that needs WebGL2
 * this page does not have returns the reason.
 */
export function generateScene(o: GenerateSceneOptions = {}): GeneratedScene | Fail {
  if (!isPlain(o)) return fail("options must be { from | spec, style?, shape?, hour?, seed?, slot?, pins? }")
  const slot = slotOf(o.slot)
  if (!slot) return fail('slot must be "a" or "b"')
  if ((o.from === undefined) === (o.spec === undefined)) return fail("give from or spec: one scene to start from")
  if (o.style !== undefined && !(STYLES as readonly unknown[]).includes(o.style)) return fail(`style must be ${STYLES.join(", ")}`)
  if (o.shape !== undefined && !(SHAPES as readonly unknown[]).includes(o.shape)) return fail(`shape must be ${SHAPES.join(", ")}`)
  if (o.hour !== undefined && !(HOURS as readonly unknown[]).includes(o.hour)) return fail(`hour must be ${HOURS.join(", ")}`)
  if (o.pins !== undefined && o.pins !== "keep" && o.pins !== "drop") return fail('pins must be "keep" or "drop"')
  if (o.seed !== undefined && !(typeof o.seed === "number" && Number.isInteger(o.seed) && o.seed >= 0 && o.seed <= SEED_MAX)) return fail(`seed must be a whole number 0 to ${SEED_MAX}`)
  let base: SceneSpec
  if (o.spec !== undefined) {
    const v = validateSpec(o.spec)
    if (!v.spec) return fail("the scene spec was refused", v.errors)
    base = v.spec
  } else {
    const s = startSpec(o.from, slot)
    if ("ok" in s) return s
    base = s
  }
  if ((o.shape !== undefined || o.hour !== undefined) && !hasTerrain(base)) return fail("shape and hour apply to a terrain3d layer, and this scene has none")
  const style = (o.style as GenStyle | undefined) ?? "own"
  const restyled = restyle(base, style)
  if ("ok" in restyled) return restyled
  // By default pins stay only where they fit: the scene's own style, from a named scene whose look's palette the slot still has.
  // A given spec is drawn, not `from`: only a scene named by `from` can fit the slot's palette.
  const keep = o.pins === undefined ? o.spec === undefined && style === "own" && typeof o.from === "string" && pinsFit(o.from, slot) : o.pins === "keep"
  const styled = keep ? restyled : unpin(restyled)
  const lit = relight(styled, { shape: o.shape as Shape | undefined, hour: o.hour as Hour | undefined })
  const seeded = o.seed === undefined ? lit : { ...lit, seed: o.seed as number }
  const v = validateSpec(seeded)
  if (!v.spec) return fail("the scene spec was refused", v.errors)
  const gl = usesGl(v.spec)
  if (gl && glSupport() === false) return fail(NO_WEBGL)
  return { ok: true, spec: v.spec, raster: v.raster, elements: v.elements, gl, terrain: hasTerrain(v.spec), warnings: v.warnings, twin: shippedTwin(v.spec) }
}

// --- one parameter --------------------------------------------------------------------------

export interface ParamChoice {
  /** A stable id for a menu: "composition", "horizon" or "<layer>.<key>". */
  id: string
  label: string
  /** lab.sweep's param, without values. */
  param: { layer?: number; key: string }
  /** Where the values are spread from: a range, or the options. */
  range: { min: number; max: number; int: boolean } | { options: readonly string[] }
}

const TOP: ParamChoice[] = [
  { id: "composition", label: "composition (the subject's third)", param: { key: "composition" }, range: { options: ["left", "center", "right"] } },
  { id: "horizon", label: "horizon", param: { key: "horizon" }, range: { min: 0.4, max: 0.85, int: false } },
  { id: "grain", label: "grain", param: { key: "grain" }, range: { min: 0, max: 0.12, int: false } },
]

/**
 * What a parameter sweep can vary in this spec: the composition, horizon and
 * grain, and each layer's numeric and enum params (a shader's program params
 * only under their program; positions, colors and nested objects are left
 * out: they do not spread over a line).
 */
export function paramChoices(spec: SceneSpec): ParamChoice[] {
  const out = [...TOP]
  spec.layers.forEach((l, i) => {
    const prim = PRIMITIVE_BY_TYPE.get(String(l.type))
    if (!prim) return
    for (const [key, d] of Object.entries(prim.params)) {
      if (d.only && !(typeof l[d.only.param] === "string" && d.only.is.includes(l[d.only.param] as string))) continue
      if (key === "type") continue
      const label = `${i}: ${l.type}.${key}`
      if (d.kind === "number") out.push({ id: `${i}.${key}`, label, param: { layer: i, key }, range: { min: d.min, max: d.max, int: false } })
      else if (d.kind === "int") out.push({ id: `${i}.${key}`, label, param: { layer: i, key }, range: { min: d.min, max: d.max, int: true } })
      else if (d.kind === "enum") out.push({ id: `${i}.${key}`, label, param: { layer: i, key }, range: { options: d.options } })
    }
  })
  return out
}

/**
 * `n` values across a choice: its options (up to n), or evenly spread over
 * its range, ends included (whole numbers deduplicated). Numbers keep at
 * most 3 decimals.
 */
export function spreadValues(c: ParamChoice, n: number): (number | string)[] {
  const want = Math.max(1, Math.min(SWEEP_MAX, Math.floor(n)))
  if ("options" in c.range) return c.range.options.slice(0, want)
  const { min, max, int } = c.range
  if (want === 1) return [int ? Math.round((min + max) / 2) : Math.round(((min + max) / 2) * 1000) / 1000]
  const vals = Array.from({ length: want }, (_, i) => min + ((max - min) * i) / (want - 1)).map((v) => (int ? Math.round(v) : Math.round(v * 1000) / 1000))
  return [...new Set(vals)]
}

/** Values typed as "a, b, c": numbers where they parse, text otherwise; 1 to SWEEP_MAX, or why not. */
export function parseValues(text: string): (number | string)[] | string {
  if (typeof text !== "string") return "values must be text"
  const parts = text
    .split(",")
    .map((s) => s.trim())
    .filter(Boolean)
  if (!parts.length) return "give 1 to 8 values, separated by commas"
  if (parts.length > SWEEP_MAX) return `at most ${SWEEP_MAX} values`
  return parts.map((p) => (/^-?(\d+\.?\d*|\.\d+)$/.test(p) ? Number(p) : p))
}

// --- keep -------------------------------------------------------------------------------------

export interface Seeds {
  base: string
  accent: string
  contrast?: number
}

/**
 * Make a variant the slot's wallpaper: with seeds, repaint the slot first
 * (lab.generateFromSeeds), then compose the scene (lab.composeWallpaper:
 * rasterized and timed against the 2 s ceiling first). When the compose is
 * refused, the slot's look is put back as it was, so a failed keep changes
 * nothing.
 */
export async function keepVariant(spec: unknown, slot: Slot, palette?: Seeds | null) {
  if (!target(slot)) return fail("no look B: turn compare on first")
  const before = target(slot)!.look
  let seeded: unknown = null
  if (palette) {
    const r = seedLook(palette, slot)
    if (!r.ok) return r
    seeded = target(slot)!.look
  }
  const c = await composeWallpaper(spec, slot)
  // Put the look back only while it is still the one seeded here: a change
  // made while the scene rasterized (a look applied) is someone else's.
  if (!c.ok && seeded && target(slot)?.look === seeded) {
    if (slot === "a") state.look = before
    else if (state.compare) state.compare.look = before
  }
  return c
}
