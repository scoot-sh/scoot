// The scene spec: a wallpaper as plain JSON (layers of catalog primitives
// whose colors are palette roles), its validator and its JSON Schema.
//
// The validator follows the token importer's rules: it returns errors and
// never throws, refuses prototype keys and inherited names (`toString`),
// caps sizes (text, layers, arrays, per-primitive counts, mirroring water
// layers) and refuses a spec whose estimated element count or raster cost
// would make rendering slow. Both estimates are running totals: a water
// layer mirrors everything drawn before it, so it doubles the total so far
// (every term of it). The raster cost is an upper bound built from every
// primitive's painted area (cost.ts), calibrated by lab/scripts/raster-fuzz.cjs.
// The renderer (render.ts) adds a hard output-size and time guard behind
// them, but that guard times only building the markup; the page times the
// raster itself (scene/raster.ts) and refuses a scene that passes a hard
// ceiling.

import { CATALOG, CHARS_PER_ELEMENT, holds, PRIMITIVE_BY_TYPE, SUBJECT_TYPES, type ParamDef, type Params } from "./catalog.ts"
import { legacySceneHash, sceneHash } from "./grain.ts"
import { ROLES, type ColorRef, type Role } from "./palette.ts"
import { clip } from "../clip.ts"
import { COST } from "./cost.ts"
import { PROGRAM_EVALS, PROGRAM_HELP, PROGRAM_PARAMS, PROGRAMS } from "./gl/programs.ts"
import { STYLE_LIMITS, validateStyle } from "./chain/validate.ts"
import { idLayers } from "./chain/idrules.ts"
import { MAX_IDS } from "./chain/gbuffer.ts"
import { describeStyles, styleSchema } from "./chain/describe.ts"
import type { StyleStage } from "./chain/types.ts"
import { TERRAIN_LIGHT_HELP } from "./gl/light.ts"
import { ANCHOR_HELP, ANCHORS, MIRROR_SCALE, NAMED, SUN_ANCHOR, SUN_ANCHOR_HELP, isAnchor, isNamed, resolvePos } from "./anchors.ts"
import { BOXED, KEEP_CLEAR, isMirror, keepClearRules, subjectIndex, subjectPoint, type KeepClear } from "./keepclear.ts"
import { composition, defaultGeometry, exportedAnchors } from "./render.ts"
import { TERRAIN_SHAPE_HELP } from "./gl/shapes.ts"
import { HORIZON_MIN, PROGRAM_EXAMPLES } from "./gl/prims.ts"
import { describeProps, SCENE3D_LIMITS } from "./gl/scene3d/layer.ts"
import { scene3dIdCost } from "./gl/scene3d/prim.ts"
import { propCounts, propLayout } from "./gl/scene3d/props/index.ts"

export { COST }

/** Own properties only: `params.toString` is not a param. */
const own = (o: object, k: string): boolean => Object.prototype.hasOwnProperty.call(o, k)

export const SPEC_VERSION = 1
export const LIMITS = {
  /** Largest spec text accepted, in characters. */
  textChars: 65536,
  layers: 24,
  /** Estimated SVG elements across every layer. */
  elements: 40000,
  /** Estimated markup characters (under the renderer's own 8 MB guard, RENDER_LIMITS.chars). */
  chars: 7_000_000,
  /** Layers that need a blur or shadow filter (blob, columns, aurora, shadowed). */
  filtered: 12,
  /** Water layers: each one with a mirror copies every layer before it. */
  water: 2,
  /**
   * WebGL layers (shader, terrain3d, scene3d): each draws a bitmap up to the
   * output's size. The raster budget bounds their time; this bounds the
   * bitmaps held at once (measured in lab/scripts/raster-fuzz.cjs, GL=cap).
   */
  gl: 3,
  /** Filter layers (duotone, pixelate, outline): each redraws the whole picture below it through a filter. */
  wraps: 3,
  /** Estimated raster cost, in full-canvas filter passes (see cost.ts): eight full-canvas blurs and the canvas fit. */
  raster: 8.5,
  /** Stages in a style chain, and its shader passes after merging (chain/validate.ts). */
  styles: STYLE_LIMITS.styles,
  stylePasses: STYLE_LIMITS.stylePasses,
  errors: 40,
} as const

/**
 * A scene's raster cost, unrounded: each layer's painted area (its
 * Primitive.raster) plus its elements, a mirroring water layer doubling the
 * whole running total first, and the canvas itself. The layers must be
 * normalized (defaults filled), as validateSpec makes them.
 */
export function rasterCost(layers: readonly Params[]): number {
  let total = 0
  for (let i = 0; i < layers.length; i++) total = layerCost(layers[i]!, layers[i - 1], total)
  return total + COST.base
}

/**
 * What drawing a scene's G-buffer costs beyond COST.gbuffer (a style chain
 * that reads it, chain/idmap.ts): its solid layers drawn again, their light
 * off and no mirror, by the layer model, except the GL ones. A terrain3d's ID
 * draw is a flat shader over the mesh its color draw built (gl/draw.ts keeps
 * it), so it costs about its fixed part, whatever its overdraw: on
 * SwiftShader at 1920x1080 it measured 42 to 57 ms (90 to 97 ms with the
 * mesh rebuilt) against 61 to 128 ms for the color draw, and COST.gl (1.4
 * passes, about 100 ms) bounds both. A scene3d's is a flat shader over its
 * geometry built again without the AO bake: COST.gl plus its triangles
 * (scene3dIdCost).
 */
export function idRasterCost(layers: readonly Params[]): number {
  const drawn = idLayers(layers, MAX_IDS)
  let gl = 0
  for (const l of drawn) gl += l.type === "terrain3d" ? COST.gl : l.type === "scene3d" ? scene3dIdCost(l) : 0
  return rasterCost(drawn.filter((l) => l.type !== "terrain3d" && l.type !== "scene3d")) - COST.base + gl
}

/** The running raster total after one more layer (`previous` is the one before it). */
function layerCost(l: Params, previous: Params | undefined, total: number): number {
  const prim = typeof l.type === "string" ? PRIMITIVE_BY_TYPE.get(l.type) : undefined
  if (!prim) return total
  // A mirror draws every layer so far again.
  if (prim.type === "water" && (l.mirror as number) > 0) total *= 2
  const guess = prim.elements(l)
  const cost = prim.raster(l, previous) + (Number.isFinite(guess) && guess >= 0 ? guess : LIMITS.elements + 1) * COST.element
  return total + (Number.isFinite(cost) && cost >= 0 ? cost : LIMITS.raster + 1)
}

export interface Layer extends Params {
  type: string
  /** A free-text note for humans and agents; ignored by the renderer. */
  note?: string
}

export interface SceneSpec {
  version: 1
  name?: string
  description?: string
  seed: number
  /** Film grain added at rasterize time (also the dither that stops banding), 0..0.2. */
  grain: number
  /** Horizon height as a fraction of the canvas, 0.3..0.95. */
  horizon: number
  /**
   * Which third of the output the focal subject sits in: where the `focus`
   * anchor resolves. Absent means "right" (kept absent, so a spec that never
   * set it keeps its hash and its file name).
   */
  composition?: SceneComposition
  /**
   * The keep-clear rules (keepclear.ts): `bar` refuses a crisp layer in the
   * bar band (plus `margin` of the height). Absent means the defaults (bar
   * on, margin 0.03). It decides validation only, never a pixel, so the
   * hash leaves it out (hashForm): setting it never renames the file.
   */
  keepClear?: KeepClear
  /** Roles pinned to a hex color: they stop following the look. */
  pin: Partial<Record<Role, string>>
  layers: Layer[]
  /**
   * Post-process styles over the raster, in order (chain/). Absent when the
   * spec has none (an empty array normalizes to absent), so a spec without
   * one keeps its hash and its file name.
   */
  style?: StyleStage[]
}

/** Where a scene's focal subject sits: the third of the output the `focus` anchor resolves to. */
export type SceneComposition = "left" | "center" | "right"
export const COMPOSITIONS: readonly SceneComposition[] = ["left", "center", "right"]
const COMPOSITION_HELP =
  'which third of the output the focal subject sits in, where the focus anchor resolves: "right" (the default; the side scoot\'s first columns leave open), "left" (shows on an empty workspace, covered once the first window opens) or "center" (shows on an empty workspace; the first window covers about half of it)'

const KEEP_CLEAR_HELP = `Keep-clear rules, checked at validate time at the default 1920x1080 output with the default bar. bar (default ${KEEP_CLEAR.bar}): refuse a crisp layer (${BOXED.join(", ")}, and a shader with program grooves) drawn at opacity ${KEEP_CLEAR.opacity} or more whose box reaches into the bar band, down to the bar's bottom plus margin (${KEEP_CLEAR.margin.min} to ${KEEP_CLEAR.margin.max} of the height, default ${KEEP_CLEAR.margin.default}). Always on, as a warning: a subject the one-window layout (a 1/2 column at the left edge) mostly covers (a counterweight whose x mirrors the subject excepted). Buildings and trees on land are checked by x only; land, fields, shadowed and filters are not checked.`

const TOP_KEYS = ["version", "name", "description", "seed", "grain", "horizon", "composition", "keepClear", "pin", "layers", "style"]
const BAD_KEYS = new Set(["__proto__", "constructor", "prototype"])
/** A position's exported anchor (prop:<id>, set:window), if it names one. */
const namedIn = (v: unknown): string | null => (isNamed(v) ? v : isPlain(v) && isNamed(v.at) ? v.at : null)
const HEX = /^#[0-9a-fA-F]{6}$/
const FILTERED = new Set(["blob", "columns", "aurora", "shadowed"])

const isPlain = (v: unknown): v is Record<string, unknown> => {
  if (typeof v !== "object" || v === null || Array.isArray(v)) return false
  const proto = Object.getPrototypeOf(v)
  return proto === Object.prototype || proto === null
}
const isNum = (v: unknown): v is number => typeof v === "number" && Number.isFinite(v)

export function isRole(v: unknown): v is Role {
  return typeof v === "string" && (ROLES as readonly string[]).includes(v)
}

function checkColor(v: unknown, optional: boolean): string | null {
  if (optional && v === "none") return null
  if (isRole(v)) return null
  if (isPlain(v)) {
    const keys = Object.keys(v)
    if (keys.length === 2 && keys.includes("mix") && keys.includes("t")) {
      const m = v.mix
      if (Array.isArray(m) && m.length === 2 && isRole(m[0]) && isRole(m[1]) && isNum(v.t) && v.t >= 0 && v.t <= 1) return null
    }
    return 'must be a role or { "mix": [role, role], "t": 0..1 }'
  }
  return `must be a role (${ROLES.join(", ")})${optional ? ' or "none"' : ""}`
}

const POS_FORMS = `a fraction, an anchor (${ANCHORS.join(", ")}, or a scene3d layer's prop:<id>, prop:<id>.<anchor>, set:window, set:window.tl, set:window.br), { "at": anchor, "d": -1..1 } or { "mirror": "subject", "scale": ${MIRROR_SCALE.min}..${MIRROR_SCALE.max} }`

/** A param marked `sun` (a shader's sunX, sunY) also takes the scene's sun as an anchor. */
const anchorOk = (v: unknown, sun: boolean) => isAnchor(v) || (sun && v === SUN_ANCHOR)

function checkPos(v: unknown, sun = false): string | null {
  if (isNum(v)) return v >= -0.5 && v <= 1.5 ? null : "must be -0.5 to 1.5 (fraction of the canvas)"
  if (typeof v === "string") return anchorOk(v, sun) || isNamed(v) ? null : `must be a number, one of ${[...ANCHORS, ...(sun ? [SUN_ANCHOR] : [])].join(", ")}, or a scene3d layer's anchor (prop:<id>, prop:<id>.<anchor>, set:window, set:window.tl, set:window.br)`
  if (isPlain(v)) {
    const keys = Object.keys(v)
    if (keys.length === 2 && (anchorOk(v.at, sun) || isNamed(v.at)) && isNum(v.d) && v.d >= -1 && v.d <= 1) return null
    if (v.mirror === "subject" && keys.every((k) => k === "mirror" || k === "scale")) {
      if (v.scale === undefined || (isNum(v.scale) && v.scale >= MIRROR_SCALE.min && v.scale <= MIRROR_SCALE.max)) return null
      return `mirror scale must be ${MIRROR_SCALE.min} to ${MIRROR_SCALE.max}`
    }
  }
  return `must be ${sun ? POS_FORMS.replace(`${ANCHORS.join(", ")}, or`, `${ANCHORS.join(", ")}, ${SUN_ANCHOR}, or`) : POS_FORMS}`
}

/** The keep-clear options, filled with their defaults; null with errors reported. */
function checkKeepClear(v: unknown, err: (path: string, m: string) => void): KeepClear | null {
  if (!isPlain(v)) {
    err("keepClear", '{ "bar": true|false, "margin": 0..0.1 }')
    return null
  }
  let ok = true
  for (const k of Object.keys(v))
    if (k !== "bar" && k !== "margin") {
      err(`keepClear.${clip(k)}`, BAD_KEYS.has(k) ? "refused key" : "unknown key (allowed: bar, margin)")
      ok = false
    }
  const bar = v.bar === undefined ? KEEP_CLEAR.bar : v.bar
  if (typeof bar !== "boolean") {
    err("keepClear.bar", "must be true or false")
    ok = false
  }
  const margin = v.margin === undefined ? KEEP_CLEAR.margin.default : v.margin
  if (!isNum(margin) || margin < KEEP_CLEAR.margin.min || margin > KEEP_CLEAR.margin.max) {
    err("keepClear.margin", `must be ${KEEP_CLEAR.margin.min} to ${KEEP_CLEAR.margin.max} (a fraction of the canvas height)`)
    ok = false
  }
  return ok ? { bar: bar as boolean, margin: margin as number } : null
}

function checkParam(def: ParamDef, v: unknown): string | null {
  switch (def.kind) {
    case "number":
    case "int":
      if (!isNum(v)) return "must be a finite number"
      if (def.kind === "number" && def.steps) return def.steps.includes(v) ? null : `must be one of ${def.steps.join(", ")}`
      if (v < def.min || v > def.max) return `must be ${def.min} to ${def.max}`
      if (def.kind === "int" && !Number.isInteger(v)) return "must be a whole number"
      return null
    case "enum":
      return typeof v === "string" && def.options.includes(v) ? null : `must be one of ${def.options.join(", ")}`
    case "bool":
      return typeof v === "boolean" ? null : "must be true or false"
    case "color":
      return checkColor(v, !!def.optional)
    case "pos":
      return checkPos(v, !!def.sun)
    case "point": {
      if (!Array.isArray(v) || v.length !== 2) return "must be [x, y], each a position"
      const e = checkPos(v[0]) ?? checkPos(v[1])
      return e ? `each of [x, y] ${e}` : null
    }
    case "stops": {
      if (!Array.isArray(v) || v.length < def.min || v.length > def.max) return `must be ${def.min} to ${def.max} [offset, color] stops`
      let last = -1
      for (const s of v) {
        if (!Array.isArray(s) || s.length !== 2 || !isNum(s[0]) || s[0] < 0 || s[0] > 1) return "each stop must be [offset 0..1, color]"
        if (s[0] < last) return "stop offsets must not decrease"
        last = s[0]
        const e = checkColor(s[1], false)
        if (e) return `stop color ${e}`
      }
      return null
    }
    case "colors": {
      if (!Array.isArray(v) || v.length < def.min || v.length > def.max) return `must be ${def.min} to ${def.max} colors`
      for (const c of v) {
        const e = checkColor(c, false)
        if (e) return e
      }
      return null
    }
    case "object": {
      // Checked by its own checker (validateSpec), which reports by path.
      let first: string | null = null
      def.check(v, (path, m) => (first ??= `${path ? `${path}: ` : ""}${m}`))
      return first
    }
  }
}

export interface SpecResult {
  /** The spec with every default filled in, or null when refused. */
  spec: SceneSpec | null
  errors: string[]
  /** Estimated SVG elements (the render budget is LIMITS.elements). */
  elements: number
  /** Estimated raster cost in full-canvas filter passes, an upper bound (the budget is LIMITS.raster). */
  raster: number
  /**
   * `path: message` advice that does not refuse the spec: a subject the
   * one-window layout covers (keepclear.ts). Empty when the spec is refused.
   */
  warnings: string[]
}

/**
 * Validate a spec (an object, or JSON text). Never throws. Returns the
 * normalized spec (defaults filled) or null with `path: message` errors.
 */
export function validateSpec(input: unknown): SpecResult {
  const errors: string[] = []
  const err = (path: string, m: string) => {
    if (errors.length < LIMITS.errors) errors.push(`${path}: ${m}`)
  }
  let raw = input
  if (typeof input === "string") {
    if (input.length > LIMITS.textChars) return { spec: null, errors: [`spec: longer than ${LIMITS.textChars} characters`], raster: 0, elements: 0, warnings: [] }
    try {
      raw = JSON.parse(input)
    } catch (e) {
      return { spec: null, errors: [`spec: not JSON (${clip((e as Error).message, 120)})`], raster: 0, elements: 0, warnings: [] }
    }
  }
  if (!isPlain(raw)) return { spec: null, errors: ["spec: must be an object"], raster: 0, elements: 0, warnings: [] }
  for (const k of Object.keys(raw)) {
    if (BAD_KEYS.has(k)) err(k, "refused key")
    else if (!TOP_KEYS.includes(k)) err(clip(k), `unknown key (allowed: ${TOP_KEYS.join(", ")})`)
  }
  if (raw.version !== SPEC_VERSION) err("version", `must be ${SPEC_VERSION}`)
  const seed = raw.seed ?? 1
  if (!isNum(seed) || !Number.isInteger(seed) || seed < 0 || seed > 2147483647) err("seed", "must be a whole number 0 to 2147483647")
  const grain = raw.grain ?? 0.04
  if (!isNum(grain) || grain < 0 || grain > 0.2) err("grain", "must be 0 to 0.2")
  const horizon = raw.horizon ?? 0.72
  if (!isNum(horizon) || horizon < HORIZON_MIN || horizon > 0.95) err("horizon", `must be ${HORIZON_MIN} to 0.95`)
  const composition_ = raw.composition
  if (composition_ !== undefined && !COMPOSITIONS.includes(composition_ as SceneComposition))
    err("composition", `must be "left", "center" or "right" (${typeof composition_ === "string" ? `got "${clip(composition_)}"` : `got ${composition_ === null ? "null" : typeof composition_}`}; absent means "right")`)
  const keepClear = raw.keepClear === undefined ? undefined : checkKeepClear(raw.keepClear, err)
  for (const k of ["name", "description"] as const)
    if (raw[k] !== undefined && (typeof raw[k] !== "string" || (raw[k] as string).length > 200)) err(k, "must be text up to 200 characters")
  const pin: Partial<Record<Role, string>> = {}
  if (raw.pin !== undefined) {
    if (!isPlain(raw.pin)) err("pin", "must be an object of role → #rrggbb")
    else
      for (const [k, v] of Object.entries(raw.pin)) {
        if (BAD_KEYS.has(k)) err(`pin.${clip(k)}`, "refused key")
        else if (!isRole(k)) err(`pin.${clip(k)}`, "not a role")
        else if (typeof v !== "string" || !HEX.test(v)) err(`pin.${clip(k)}`, "must be #rrggbb")
        else pin[k] = v
      }
  }
  const layers: Layer[] = []
  let elements = 0
  let chars = 0
  let cost = 0
  let filtered = 0
  let water = 0
  let gl = 0
  let wraps = 0
  /** Positions that mirror the subject: checked once every layer is known. */
  const mirrors: { layer: number; path: string }[] = []
  if (!Array.isArray(raw.layers) || raw.layers.length === 0) err("layers", "must be a non-empty array")
  else if (raw.layers.length > LIMITS.layers) err("layers", `at most ${LIMITS.layers} layers`)
  else
    raw.layers.forEach((l: unknown, i: number) => {
      const at = `layers[${i}]`
      if (!isPlain(l)) return err(at, "must be an object")
      const prim = typeof l.type === "string" ? PRIMITIVE_BY_TYPE.get(l.type) : undefined
      if (!prim) return err(`${at}.type`, `must be one of ${CATALOG.map((p) => p.type).join(", ")}`)
      const out: Layer = { type: prim.type }
      const before = errors.length
      for (const k of Object.keys(l)) {
        if (k === "type") continue
        if (BAD_KEYS.has(k)) {
          err(`${at}.${clip(k)}`, "refused key")
          continue
        }
        if (k === "note") {
          if (typeof l.note !== "string" || l.note.length > 200) err(`${at}.note`, "must be text up to 200 characters")
          else out.note = l.note
          continue
        }
        const def = own(prim.params, k) ? prim.params[k] : undefined
        if (!def) {
          err(`${at}.${clip(k)}`, `unknown param for ${prim.type} (allowed: ${Object.keys(prim.params).join(", ")})`)
          continue
        }
        if (def.only && !holds(def.only, l, prim.params)) {
          err(`${at}.${clip(k)}`, `only for ${def.only.param} ${def.only.is.join(" or ")} (this layer's ${def.only.param} is ${clip(JSON.stringify(own(l, def.only.param) ? l[def.only.param] : prim.params[def.only.param]?.default) ?? "unset")})`)
          continue
        }
        if (def.kind === "object") {
          let ok = true
          const v = def.check(l[k], (path, m) => {
            ok = false
            err(`${at}.${clip(k)}${path}`, m)
          })
          if (ok) out[k] = v
          continue
        }
        const e = checkParam(def, l[k])
        if (e) err(`${at}.${clip(k)}`, e)
        else {
          out[k] = l[k]
          // A default is never a mirror: only a param the spec sets can be.
          if ((def.kind === "pos" && isMirror(l[k])) || (def.kind === "point" && (l[k] as unknown[]).some(isMirror))) mirrors.push({ layer: layers.length, path: `${at}.${k}` })
        }
      }
      // An object param's default is its own checker's normalized copy (never shared).
      for (const [k, def] of Object.entries(prim.params)) if (!own(out, k) && def.absent === undefined && (!def.only || holds(def.only, out, prim.params))) out[k] = def.kind === "object" ? def.check(def.default, () => {}) : def.defaultFrom ? def.defaultFrom(out) : def.default
      // A shadow wraps the layer before it alone in a filter group, where an
      // add layer has nothing to add to: it would paint its light instead.
      const prevLayer = layers[layers.length - 1]
      if (prim.type === "shadowed" && prevLayer?.type === "shader" && prevLayer.blend === "add")
        err(at, 'shadowed cannot follow a shader with blend "add": the shadow isolates that layer, so its light would be painted over the scene instead of added (use blend "normal", or shadow another layer)')
      // Cross-param rules only once every named param is valid on its own.
      const rule = errors.length === before ? prim.check?.(out) : null
      if (rule) err(at, rule)
      const guess = prim.elements(out)
      const est = Number.isFinite(guess) && guess >= 0 ? guess : LIMITS.elements + 1
      // A mirror inlines every layer drawn so far, so both totals double.
      if (prim.type === "water") {
        water++
        if ((out.mirror as number) > 0) {
          elements *= 2
          chars *= 2
        }
      }
      elements += est
      chars += est * (prim.chars ?? CHARS_PER_ELEMENT)
      cost = layerCost(out, layers[layers.length - 1], cost)
      if (FILTERED.has(prim.type)) filtered++
      if (prim.gl) gl++
      if (prim.wraps) wraps++
      layers.push(out)
    })
  if (elements > LIMITS.elements) err("layers", `too heavy: about ${Math.round(elements)} elements, the budget is ${LIMITS.elements} (fewer stars, rays or trees, or a larger halftone step)`)
  if (chars > LIMITS.chars && elements <= LIMITS.elements)
    err("layers", `too heavy: about ${(chars / 1e6).toFixed(1)} MB of markup, the budget is ${LIMITS.chars / 1e6} MB (fewer or larger trees, birds or spires, fewer ridge, dune or wave lines)`)
  if (filtered > LIMITS.filtered) err("layers", `at most ${LIMITS.filtered} blob, columns, aurora or shadowed layers`)
  if (water > LIMITS.water) err("layers", `at most ${LIMITS.water} water layers (each mirror copies every layer before it)`)
  if (wraps > LIMITS.wraps) err("layers", `at most ${LIMITS.wraps} duotone, pixelate or outline layers (each redraws everything below it through a filter)`)
  if (gl > LIMITS.gl) err("layers", `at most ${LIMITS.gl} shader, terrain3d or scene3d layers (each draws a WebGL bitmap up to the size of the output)`)
  // A scope names layers by index: check those only when every layer validated (else the indices shift).
  const scoped = Array.isArray(raw.layers) && layers.length === raw.layers.length ? layers : null
  const idRaster = () => idRasterCost(layers)
  const style = validateStyle(raw.style, { grain, grainSet: raw.grain !== undefined, check: checkParam, err, layers: scoped, idRaster })
  // Checks across a layer's params (a scene3d layer's caps and framing, at
  // the reference 1920x1080 output), and every exported anchor a position
  // names: it must come from some scene3d layer (before or after it).
  const framed: string[] = []
  if (!errors.length) {
    const comp = composition(defaultGeometry(1920, 1080), horizon as number, composition_ as SceneComposition | undefined)
    const exported = new Set<string>()
    layers.forEach((l, i) => {
      const prim = PRIMITIVE_BY_TYPE.get(l.type)!
      const seedOf = (seed as number) + i * 7919
      let found: string[] = []
      try {
        found = prim.checkFramed?.(l, { comp, seed: seedOf, x: (v) => resolvePos(v, "x", comp) }) ?? []
      } catch (e) {
        found = [`type: could not be checked (${clip(String((e as Error)?.message ?? e), 120)})`]
      }
      for (const e of found) {
        const cut = e.indexOf(": ")
        err(`layers[${i}].${e.slice(0, cut)}`, e.slice(cut + 2))
      }
      for (const name of prim.anchorNames?.(l) ?? []) exported.add(name)
      // Framing warnings at the reference output and at 16:10 (a laptop), where the same design width is taller.
      if (prim.warnFramed)
        for (const [w, h] of [
          [1920, 1080],
          [1280, 800],
        ] as const) {
          const c = composition(defaultGeometry(w, h), horizon as number, composition_ as SceneComposition | undefined)
          try {
            for (const e of prim.warnFramed(l, { comp: c, seed: seedOf, x: (v) => resolvePos(v, "x", c) })) framed.push(`layers[${i}].${e} at ${w}x${h}`)
          } catch {
            /* the errors above say why */
          }
        }
    })
    layers.forEach((l, i) => {
      const prim = PRIMITIVE_BY_TYPE.get(l.type)!
      for (const [k, def] of Object.entries(prim.params)) {
        // A point is two positions, each of which can name an anchor (stars.pole).
        const vs = def.kind === "pos" ? [l[k]] : def.kind === "point" && Array.isArray(l[k]) ? (l[k] as unknown[]) : []
        vs.forEach((v, j) => {
          const name = namedIn(v)
          if (name && !exported.has(name) && (j === 0 || name !== namedIn(vs[0]))) err(`layers[${i}].${k}`, `"${name}" is not an anchor any scene3d layer exports${exported.size ? ` (exported: ${[...exported].join(", ")})` : ""}`)
        })
      }
    })
    // A style region's edge is a position too: the same rule.
    style.stages.forEach((st, i) => {
      for (const k of ["top", "bottom"] as const) {
        const name = st.region ? namedIn(st.region[k]) : null
        if (name && !exported.has(name)) err(`style[${i}].region.${k}`, `"${name}" is not an anchor any scene3d layer exports${exported.size ? ` (exported: ${[...exported].join(", ")})` : ""}`)
      }
    })
  }
  const raster = Math.round((cost + COST.base + style.cost) * 100) / 100
  if (raster > LIMITS.raster)
    err(
      "layers",
      `too slow to rasterize: about ${raster.toFixed(1)} full-canvas filter passes${style.cost ? ` (the style chain ${style.cost.toFixed(1)} of them)` : ""}, the budget is ${LIMITS.raster} (fewer or smaller layers: blur, shadow and texture filters cost most, then masks such as a pattern's fade or a sun's bands, then gradients and patterns over the whole canvas; or put water before them: a mirror doubles everything above it)`,
    )
  // A style region's edge can mirror the subject too (render.ts resolves it like a layer's).
  style.stages.forEach((st, i) => {
    for (const k of ["top", "bottom"] as const) if (st.region && isMirror(st.region[k])) mirrors.push({ layer: -1, path: `style[${i}].region.${k}` })
  })
  // A counterweight mirrors the subject: there must be one, and it cannot mirror itself.
  if (mirrors.length) {
    const subject = subjectIndex(layers)
    for (const m of mirrors)
      if (subject < 0) err(m.path, `mirrors the subject, but the scene has none (${SUBJECT_TYPES}, or a shader with program grooves)`)
      else if (m.layer === subject) err(m.path, "the subject cannot mirror itself (it is the first subject layer)")
  }
  const warnings: string[] = []
  if (!errors.length) {
    // At the default output: the size scoot's wallpapers bake at.
    const comp = composition(defaultGeometry(), horizon as number, (composition_ as SceneComposition | undefined) ?? "right")
    // Positions at a scene3d layer's exported anchors land where the renderer puts them.
    const named = exportedAnchors({ seed: seed as number, layers }, comp, subjectPoint({ layers }, comp))
    const kc = keepClearRules(layers, comp, keepClear ?? { bar: KEEP_CLEAR.bar, margin: KEEP_CLEAR.margin.default }, named)
    for (const e of kc.errors) err(e.at, e.message)
    for (const w of kc.warnings) warnings.push(`${w.at}: ${w.message}`)
    warnings.push(...framed)
  }
  if (errors.length) return { spec: null, errors, elements: Math.round(elements), raster, warnings: [] }
  const spec: SceneSpec = { version: 1, seed: seed as number, grain: grain as number, horizon: horizon as number, pin, layers }
  if (composition_ !== undefined) spec.composition = composition_ as SceneComposition
  if (keepClear) spec.keepClear = keepClear
  if (style.stages.length) spec.style = style.stages
  if (typeof raw.name === "string") spec.name = raw.name
  if (typeof raw.description === "string") spec.description = raw.description
  return { spec, errors: [], elements: Math.round(elements), raster, warnings }
}

/** Whether a (normalized) scene draws with WebGL2: a WebGL layer (shader, terrain3d, scene3d) or a style chain. */
export function usesGl(spec: SceneSpec): boolean {
  return !!spec.style?.length || spec.layers.some((l) => PRIMITIVE_BY_TYPE.get(l.type)?.gl === true)
}

/**
 * A normalized spec as it is hashed: `composition: "right"` is the default,
 * so it is left out here (the spec itself keeps it, so a shipped file can
 * say so explicitly), `keepClear` decides only whether a spec validates,
 * never a pixel, so it is always left out, and so is every late param
 * (ParamDef.late) at its default. Anything that is not a normalized spec
 * passes through.
 */
export function hashForm(spec: unknown): unknown {
  if (!spec || typeof spec !== "object" || Array.isArray(spec)) return spec
  const s = spec as SceneSpec
  const layers = Array.isArray(s.layers) ? s.layers.map(lateDefaultsOut) : undefined
  const late = layers !== undefined && layers.some((l, i) => l !== s.layers[i])
  if (s.composition !== "right" && !own(s, "keepClear") && !late) return spec
  // A copy with the keys deleted: the rest keep their order, which the legacy
  // file name (legacySpecFile, order-sensitive) sees; specHash sorts them.
  const rest: Partial<SceneSpec> = { ...s }
  if (rest.composition === "right") delete rest.composition
  delete rest.keepClear
  if (late) rest.layers = layers
  return rest
}

/**
 * A layer without the params added after scenes shipped (ParamDef.late)
 * that hold their default, so adding one keeps every older scene's hash.
 */
function lateDefaultsOut(l: Layer): Layer {
  const prim = l && typeof l.type === "string" ? PRIMITIVE_BY_TYPE.get(l.type) : undefined
  if (!prim) return l
  let out: Layer | undefined
  for (const [k, def] of Object.entries(prim.params))
    if (def.late && own(l, k) && JSON.stringify(l[k]) === JSON.stringify(def.default)) {
      out ??= { ...l }
      delete out[k]
    }
  return out ?? l
}

/**
 * The hash a scene is known by (its file name, the bitmap cache, refusals):
 * of the normalized spec, so a spec with its defaults left out and the same
 * spec with them filled in are one scene (`composition: "right"` included),
 * and of its canonical JSON, so the order its keys were written in (or the
 * validator builds them in) never matters.
 * A param with `absent` (a terrain3d's hour light, a skyline's archetype
 * params) is not filled in, so leaving it out and spelling out the value it
 * would get are two scenes with two hashes; the same picture either way. That
 * is on purpose: left out means "whatever the hour or archetype says", which
 * can change with it, and a written value does not.
 */
export function specHash(spec: unknown): string {
  return sceneHash(hashForm(validateSpec(spec).spec ?? spec))
}

/** The file a scene rasterizes to: wallpaper-<specHash>.webp. */
export const specFile = (spec: unknown) => `wallpaper-${specHash(spec)}.webp`

/**
 * The name specFile gave the same scene before its hash ignored key order: a
 * look saved in the page or exported before then still names it, and is
 * still that scene's own file (scene/wallpaper.ts isStandIn).
 */
export const legacySpecFile = (spec: unknown) => `wallpaper-${legacySceneHash(hashForm(validateSpec(spec).spec ?? spec))}.webp`

// --- JSON Schema ----------------------------------------------------------------------

const colorSchema = (optional: boolean) => {
  const alts: object[] = [
    { enum: [...ROLES] },
    { type: "object", additionalProperties: false, required: ["mix", "t"], properties: { mix: { type: "array", minItems: 2, maxItems: 2, items: { enum: [...ROLES] } }, t: { type: "number", minimum: 0, maximum: 1 } } },
  ]
  if (optional) alts.push({ const: "none" })
  return { anyOf: alts }
}
const namedSchema = { type: "string", pattern: NAMED.source, description: "a point a scene3d layer exports: prop:<id> (a prop's center), prop:<id>.<anchor>, set:window (the opening's center), set:window.tl and set:window.br (the top-left and bottom-right of its screen box)" }
const posSchema = (sun: boolean) => ({
  anyOf: [
    { type: "number", minimum: -0.5, maximum: 1.5 },
    { enum: sun ? [...ANCHORS, SUN_ANCHOR] : [...ANCHORS] },
    namedSchema,
    { type: "object", additionalProperties: false, required: ["at", "d"], properties: { at: { anyOf: [{ enum: sun ? [...ANCHORS, SUN_ANCHOR] : [...ANCHORS] }, namedSchema] }, d: { type: "number", minimum: -1, maximum: 1 } } },
    {
      type: "object",
      additionalProperties: false,
      required: ["mirror"],
      properties: { mirror: { const: "subject" }, scale: { type: "number", minimum: MIRROR_SCALE.min, maximum: MIRROR_SCALE.max, default: MIRROR_SCALE.default } },
    },
  ],
})

function paramSchema(def: ParamDef): object {
  // A param left out of the normalized spec has no one default: its help says what decides it.
  const help = def.only ? `${def.help} (only when ${def.only.param} is ${def.only.is.join(" or ")})` : def.help
  const base = def.absent === undefined ? { description: help, default: def.default } : { description: `${help}; ${def.absent}` }
  switch (def.kind) {
    case "number":
      return def.steps ? { ...base, type: "number", enum: [...def.steps] } : { ...base, type: "number", minimum: def.min, maximum: def.max }
    case "int":
      return { ...base, type: "integer", minimum: def.min, maximum: def.max }
    case "enum":
      return { ...base, enum: def.options }
    case "bool":
      return { ...base, type: "boolean" }
    case "color":
      return { ...base, ...colorSchema(!!def.optional) }
    case "pos":
      return { ...base, ...posSchema(!!def.sun) }
    case "point":
      return { ...base, type: "array", prefixItems: [posSchema(false), posSchema(false)], items: false, minItems: 2, maxItems: 2 }
    case "stops":
      return { ...base, type: "array", minItems: def.min, maxItems: def.max, items: { type: "array", prefixItems: [{ type: "number", minimum: 0, maximum: 1 }, colorSchema(false)], minItems: 2, maxItems: 2 } }
    case "colors":
      return { ...base, type: "array", minItems: def.min, maxItems: def.max, items: colorSchema(false) }
    case "object":
      return { ...base, ...def.schema() }
  }
}

/**
 * The params that exist only under a condition (a shader program's own), as
 * if/else clauses: where the condition fails (the param it names absent, so
 * at its default, or another value) those params may not appear.
 */
function onlySchema(params: Record<string, ParamDef>): object {
  const groups = new Map<string, { param: string; is: readonly string[]; keys: string[] }>()
  for (const [k, d] of Object.entries(params)) {
    if (!d.only) continue
    const id = JSON.stringify(d.only)
    const g = groups.get(id) ?? { param: d.only.param, is: d.only.is, keys: [] }
    g.keys.push(k)
    groups.set(id, g)
  }
  if (!groups.size) return {}
  return {
    allOf: [...groups.values()].map((g) => {
      // Absent, the param is at its default: the condition holds then only if the default is one of `is`.
      const byDefault = g.is.includes(params[g.param]?.default as string)
      return {
        if: { ...(byDefault ? {} : { required: [g.param] }), properties: { [g.param]: { enum: [...g.is] } } },
        else: { properties: Object.fromEntries(g.keys.map((k) => [k, false])) },
      }
    }),
  }
}

/** The JSON Schema (draft 2020-12) of a scene spec, generated from the catalog. */
export function sceneJsonSchema(): object {
  return {
    $schema: "https://json-schema.org/draft/2020-12/schema",
    $id: "https://scoot.sh/schemas/wallpaper-scene-1.json",
    title: "scoot wallpaper scene",
    description: `A procedural wallpaper: layers of primitives whose colors are palette roles, so the scene re-themes with any look. Validators also cap the total at ${LIMITS.elements} estimated elements and ${LIMITS.raster} full-canvas filter passes of raster cost (every fill, gradient, pattern, mask and filter costs by the share of the canvas it covers; a mirroring water layer doubles both totals before it), ${LIMITS.filtered} filtered layers, ${LIMITS.water} water layers, ${LIMITS.gl} WebGL layers and ${LIMITS.wraps} filter layers (duotone, pixelate, outline).`,
    type: "object",
    additionalProperties: false,
    required: ["version", "layers"],
    properties: {
      version: { const: SPEC_VERSION },
      name: { type: "string", maxLength: 200 },
      description: { type: "string", maxLength: 200 },
      seed: { type: "integer", minimum: 0, maximum: 2147483647, default: 1 },
      grain: { type: "number", minimum: 0, maximum: 0.2, default: 0.04 },
      horizon: { type: "number", minimum: HORIZON_MIN, maximum: 0.95, default: 0.72 },
      composition: { enum: [...COMPOSITIONS], default: "right", description: `${COMPOSITION_HELP[0]!.toUpperCase()}${COMPOSITION_HELP.slice(1)}.` },
      keepClear: {
        type: "object",
        additionalProperties: false,
        description: KEEP_CLEAR_HELP,
        properties: {
          bar: { type: "boolean", default: KEEP_CLEAR.bar },
          margin: { type: "number", minimum: KEEP_CLEAR.margin.min, maximum: KEEP_CLEAR.margin.max, default: KEEP_CLEAR.margin.default, description: "extra band below the bar, a fraction of the canvas height" },
        },
      },
      pin: { type: "object", additionalProperties: false, properties: Object.fromEntries(ROLES.map((r) => [r, { type: "string", pattern: "^#[0-9a-fA-F]{6}$" }])) },
      layers: {
        type: "array",
        minItems: 1,
        maxItems: LIMITS.layers,
        items: {
          oneOf: CATALOG.map((p) => ({
            type: "object",
            description: `${p.help} CPU: ${p.cost}.`,
            additionalProperties: false,
            required: ["type"],
            properties: { type: { const: p.type }, note: { type: "string", maxLength: 200 }, ...Object.fromEntries(Object.entries(p.params).map(([k, d]) => [k, paramSchema(d)])) },
            ...onlySchema(p.params),
          })),
        },
      },
      style: styleSchema(paramSchema),
    },
  }
}

/** The catalog as data for an agent: every primitive, its params with ranges, cost and an example. */
export function describeCatalog() {
  return {
    version: SPEC_VERSION,
    limits: LIMITS,
    raster: `Raster cost is budgeted in full-canvas filter passes (at most ${LIMITS.raster}; one Gaussian blur over the whole 1920x1080 canvas is 1). Each paint costs the share of the canvas it covers times: blur ${COST.blur} (its box grown by 3 std deviations a side), drop shadow ${COST.shadow}, noise texture ${COST.noise}, mask ${COST.mask} (by its region: a pattern's fade and a sun's bands mask the whole canvas), offscreen group ${COST.layer}, pattern ${COST.pattern}, gradient ${COST.gradient}, solid fill ${COST.fill}; each element adds ${COST.element.toPrecision(2)} and the canvas ${COST.base}. A WebGL layer costs ${COST.gl} for its bitmap plus its draw: a shader ${COST.shaderEval} per noise evaluation per pixel (its program's fixed shading over the canvas, plus, over the rectangle it covers (top, bottom, left, right; an anchored edge counts as the whole axis), its evaluations per octave times octaves, or rain's drop cells plus its evaluations per streak times streaks) times its resolution squared, and ${COST.add} more with blend add, a terrain3d ${COST.terrainPixel} for its raster plus ${COST.terrainVertex.toPrecision(2)} per vertex and ${COST.terrainNoise.toPrecision(2)} per vertex and noise evaluation ((detail + 1)^2 vertices; mountains and mesas take one evaluation per octave, twice with ridged noise, dunes octaves plus 2, snowfield one per octave), plus, when hour is golden or blue, ${COST.terrainLight} for its lit raster and ${COST.terrainShadow.toPrecision(2)} per vertex for the shadow bake (with shadows above 0), all times 1 + ${COST.terrainSteep} per unit of steepness past 0.7 (the overdraw of steep land: amp / scale, amp / (0.6 scale) for mesas, whose caps stand at amp, amp / wavelength for dunes); a wireframe costs 1.2 times. The framing (camera, horizon, depth, fov, plains) is priced at its costliest, whatever it is. Measured worst, on SwiftShader on a quiet machine: about 1.18x the budget's reference, from moderate steepness (amp / scale 2 to 3) at the highest detail the budget allows under a low camera (the fuzz bound is 1.25); the 2 s ceiling is the backstop. A mirroring water layer doubles the whole total before it. lab.validateWallpaper reports a spec's \`raster\`.`,
    scene3d: `A scene3d layer is a lit 3D still in one GL bitmap. camera: perspective { fov, eye, look } or ortho { azimuth, elevation, zoom, look }, in meters (y up; the wall stands behind, toward -z); the camera trucks sideways so the subject node's center lands on \`anchor\` (focus by default) whatever the composition; the room moves with it, so check each composition's framing (lab.validateWallpaper warns when a prop runs off the canvas at 1920x1080 or 1280x800). set: desk, wall, floor, window (clear glass: the layers before the scene3d layer are the view outside, so paint the look's sky and sun first and aim them at "set:window"). nodes: props from \`props\` below, each { kind, at: [x, y above the desk, z], yaw, scale 0.7..1.3, seed, vary 0..1, subject, material (lit, toon, flat, emissive), params, roles: part -> color }. light: key { from: window | angle, color, strength, softness }, fill, ambient { sky, ground, strength }, lamp, ao, bands (0 or 3..6), warmth, shadow. Every node exports anchors for every layer: "prop:<id>" (its center) and "prop:<id>.<anchor>" (id defaults to its kind, then kind-2), plus "set:window" (the opening's center) and "set:window.tl", "set:window.br" (its screen box's corners: clip a rain shader to the glass with them); use them as x or y ({ "at": "prop:turntable.needle", "d": 0.01 } too). Caps: ${SCENE3D_LIMITS.nodes} nodes, ${SCENE3D_LIMITS.tris} triangles, ${SCENE3D_LIMITS.proxies} AO proxies, ${SCENE3D_LIMITS.aoPairs} AO vertex-proxy pairs; no prop may reach the top ${Math.round(SCENE3D_LIMITS.band * 100)}% of the canvas (the bar band) or sit behind the camera (checked at 1920x1080). Cost: ${COST.gl} for its bitmap, ${COST.scene3dPixel} for its raster, ${COST.scene3dShadow} for its shadow pass, ${COST.tri.toPrecision(2)} per triangle and ${COST.aoPair.toPrecision(2)} per AO vertex-proxy pair.`,
    props: describeProps((def) => {
      const p = Object.fromEntries(Object.entries(def.params).map(([k, d]) => [k, d.default]))
      return propCounts(def, p, propLayout(def, p, 1, 0.5)).tris
    }),
    gl: `shader, terrain3d and scene3d layers are drawn with WebGL2 (three.js) into a bitmap up to the size of the output, embedded in the scene in their place: layers before them show through their transparent parts (a terrain's sky, a shader's band edges, a density program's thin parts), layers after them paint on top, a water mirror reflects them, and the grain covers them. A shader's blend "add" adds its light to the layers behind instead of painting over them; its resolution 0.5 or 0.25 draws the bitmap at that share of the output size and stretches it smoothly (softer, and the draw costs resolution squared); sunX and sunY ("sun" by default: the scene's first sun, crescent or sun emblem layer, else where a default sun stands) place the light a program is lit from. At most ${LIMITS.gl} per scene. They need WebGL2 in the page (lab.validateWallpaper and lab.composeWallpaper say so when it is missing) and render the same pixels every time in headless Chromium's SwiftShader, where the shipped WebP is baked; scoot itself only loads the WebP. Shader programs are a curated list (no raw GLSL: its cost could not be bounded before it runs).`,
    light: TERRAIN_LIGHT_HELP,
    shapes: TERRAIN_SHAPE_HELP,
    roles: ROLES,
    positions: `x and y are fractions of the canvas (0..1, -0.5..1.5 allowed), an anchor, { at, d } for an anchor plus an offset fraction (-1..1), or { mirror: "subject", scale } for a counterweight: the scene's subject (its first subject layer) mirrored across the canvas center on that axis, at scale (${MIRROR_SCALE.min}..${MIRROR_SCALE.max}, default ${MIRROR_SCALE.default}) of its distance from the center. An anchor resolves on each axis: ${ANCHORS.map((a) => `${a} (${ANCHOR_HELP[a]})`).join("; ")}. A point (stars.pole) is [x, y], each a position. A shader's sunX and sunY also take ${SUN_ANCHOR}: ${SUN_ANCHOR_HELP}.`,
    keepClear: KEEP_CLEAR_HELP,
    composition: `Top-level "composition": ${COMPOSITION_HELP}. Put the subject at x: "focus" and lay the other layers out around it (a counterweight at x: { mirror: "subject" } lands on the other side), so changing the side keeps the picture balanced. lab_validate_wallpaper warns when one window covers a subject. lab_critique reports which default layouts hide each subject.`,
    canvas: "Design space is 1920 px wide, height by the output's aspect; px params are in that space and scale with the output.",
    colors: 'A color is a role name, or { "mix": [role, role], "t": 0..1 }. Roles derive from the look, so the scene re-themes; `pin` fixes a role to a hex.',
    styleChain: describeStyles(),
    programs: Object.fromEntries(
      PROGRAMS.map((p) => [p, { help: PROGRAM_HELP[p], evals: PROGRAM_EVALS[p], params: PROGRAM_PARAMS[p], example: PROGRAM_EXAMPLES[p], ...(p === "grooves" ? { cost: "its shading over its disc's box only (2r by 2r(1 - tilt)), not the canvas" } : {}) }]),
    ),
    order: "Layers paint in order, back to front. ridges, lowpoly and dunes publish lines that later forest, cypresses, building and linework layers use (on: land, line). water mirrors everything above it; shadowed shadows the previous layer. duotone, pixelate and outline are filters (wraps: true): each transforms every layer before it, WebGL layers included, and layers after it draw on top unchanged.",
    filters: `duotone, pixelate and outline recolor, pixelate or trace everything listed before them (at most ${LIMITS.wraps} per scene; they nest). A ramp of roles (duotone, pixelate) is ordered dark to light by the look's own lightness when it renders, so a scene keeps its tones under a light and a dark look; low and high pick the luma range the ramp spans (raise low and lower high when a scene uses only part of the ramp), invert turns it over. pixelate's cell is rounded to whole output pixels, so cells stay square and sharp at every size. Raster cost: duotone ${COST.duotone}, pixelate ${COST.pixelate} plus ${COST.pixelateSmooth} with smooth above 0, outline ${COST.outline} plus ${COST.outlineWeight} per px of weight, each plus an offscreen group (${COST.layer}); a linework stroke ${COST.stroke} per px of width per line or hatch line.`,
    styles: {
      flat: "A bold flat field behind one subject: fill (a saturated role: accent, accent-2, red, blue, ...), optionally a second fill as a ground band, then emblem at x: focus (it lands in the open third the composition names) with a highlight and a hard shadow (shadow: a darker mix of the field, dx/dy). Library: flat-planet.",
      duotone: "Draw the picture in grays ({ mix: [black, white], t }), so its tones are the same under every look, then duotone with 2 roles (dark, light; e.g. ground and glow) or 3 to 4 for a tritone: only the ramp names look roles. Over a scene drawn in look roles it works too, but its tones then move with the look (under a light look they can all land in the light half of the ramp). Library: duotone-range.",
      lineart: "Strokes only on a flat ground: ridges (or lowpoly, dunes) then linework with ground set (an engraving, hatched), or outline over a whole scene for its contours (ground: a flat role, or none to ink over the picture), with a crisp accent subject after it. Library: ink-range, engraving.",
      pixel: "Draw the picture in grays, then pixelate (cell 8 to 16 at 1080p) in mode ramp with 4 to 7 roles from dark to light and a dither; keep the band under the bar on one quantization level (a flat gray there) so the dither does not make it busy. Or pixelate a scene in look roles in mode color, which keeps each cell's color (an emblem becomes pixel art). Layers after it (stars, a crisp emblem) draw over the pixels. Library: pixel-dusk, pixel-planet.",
    },
    primitives: CATALOG.map((p) => ({
      type: p.type,
      help: p.help,
      cost: p.cost,
      // Always a boolean. true: a subject (a scene3d layer reports its prop
      // from its render; a skyline is one unless it is a lone tower). A
      // primitive that is one only under a param says so in subjectWhen
      // ({ param, is }) and is false here (a shader with program grooves).
      subject: p.subject === true || !!p.subjectComputed || (typeof p.subject === "function" && !p.subjectWhen),
      subjectWhen: p.subjectWhen ?? null,
      gl: !!p.gl,
      wraps: !!p.wraps,
      // `late` is the hash's business (hashForm), not an agent's: left out.
      params: Object.fromEntries(Object.entries(p.params).map(([k, { late: _, ...d }]) => [k, d.kind === "object" ? { kind: d.kind, help: d.help, default: d.default, schema: d.schema() } : d])),
      example: p.example,
    })),
  }
}

export type { ColorRef, Role }
