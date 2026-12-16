// Validating a spec's `style` chain: each stage's params (typed and ranged,
// unknown ones refused, as a layer's are), the shared params every stage
// takes (mix, quiet, region), and the chain's own rules:
//
// - the canonical class order (paint, tone, line, material, lens, print,
//   grain), never reordered silently: a stage out of order is an error that
//   names the order and the move that fixes it;
// - at most one print stage (class 6): two screens moiré;
// - at most one stage that adds noise, and none when the spec's top-level
//   grain is over 0 (two noise sources double the grain);
// - at most STYLE_LIMITS.styles stages and STYLE_LIMITS.stylePasses shader
//   passes after merging (plan.ts).
//
// It returns the chain's raster cost for the spec's budget. Never throws.
// spec.ts passes its own param checker in (`check`), so a stage's params
// read exactly like a layer's.

import type { ParamDef, Params } from "../catalog.ts"
import { clip } from "../../clip.ts"
import { ANCHORS } from "../anchors.ts"
import { planChain, planCost, type PlanStage } from "./plan.ts"
import { allStages, classOf, className, lastClassOf, SHARED_KEYS, stageByType } from "./registry.ts"
import { CLASS_NAMES, PRINT_CLASS, type LayerScope, type StageClass, type StageDef, type StageRegion, type StyleStage } from "./types.ts"
import { idKind, idRule } from "./idrules.ts"
import { MAX_IDS } from "./gbuffer.ts"

export const STYLE_LIMITS = {
  /** Stages in a chain. */
  styles: 6,
  /** Shader passes after merging (point-wise stages merge into the pass before them). */
  stylePasses: 12,
} as const

/** The params every stage takes, run by the runner rather than the stage. */
export const SHARED_PARAMS = {
  mix: { kind: "number", min: 0, max: 1, default: 1, help: "how much of the stage shows over its input (0 leaves the input as it was)" },
  quiet: {
    kind: "number",
    min: 0,
    max: 1,
    default: 0.6,
    help: "how far the stage's high-frequency work (a screen, hatching, grain, a dither) is turned down inside the bar band, so the bar stays calm (1 removes it there); it fades out over 24 design px below the band. Low-frequency work (a shadow, bloom, a vignette) stays",
  },
} as const satisfies Record<string, ParamDef>

/** A region's keys: where a stage applies. */
export const REGION_PARAMS = {
  top: { kind: "pos", axis: "y", default: 0, help: `where the region starts: a fraction of the canvas height, an anchor (${ANCHORS.join(", ")}), { at, d } or { mirror: "subject", scale }` },
  bottom: { kind: "pos", axis: "y", default: 1, help: "where the region ends: the same forms as top" },
  feather: { kind: "number", min: 0, max: 400, default: 0, help: "the region's soft edge, design px" },
} as const satisfies Record<string, ParamDef>

const BAD_KEYS = new Set(["__proto__", "constructor", "prototype"])
const own = (o: object, k: string) => Object.prototype.hasOwnProperty.call(o, k)
const isPlain = (v: unknown): v is Record<string, unknown> => {
  if (typeof v !== "object" || v === null || Array.isArray(v)) return false
  const proto = Object.getPrototypeOf(v)
  return proto === Object.prototype || proto === null
}

export interface StyleOptions {
  /** The spec's top-level grain (validated or not), and whether the spec set it (else it is the default). */
  grain: unknown
  grainSet: boolean
  /** spec.ts's param checker: an error message, or null. */
  check: (def: ParamDef, v: unknown) => string | null
  /** Record an error at a path. */
  err: (path: string, message: string) => void
  /** The spec's normalized layers, for checking a scope's indices and types; null when they did not all validate (only a scope's shape is checked then). */
  layers: readonly Params[] | null
  /**
   * The ID-mode render's layers' raster cost (spec.ts prices them with the
   * layer model; COST.gbuffer is the rest), for a chain that reads the G-buffer.
   */
  idRaster: () => number
}

export interface StyleResult {
  /** The normalized stages (defaults filled); empty when the spec has none. */
  stages: StyleStage[]
  /** Raster cost in full-canvas passes (0 without a chain). */
  cost: number
  /** Shader passes after merging. */
  passes: number
}

/**
 * A validated chain's raster cost at `k` output px per design px (the
 * validator's is at 1, the 1920-wide reference): an export at another width
 * prices its chain with this.
 */
export function styleRaster(stages: readonly StyleStage[], k: number): number {
  return stages.length ? planCost(planChain(stages.map(planStage), k)) : 0
}

/** A normalized stage as the planner sees it: its own params, without the shared ones. */
export function planStage(s: StyleStage): PlanStage {
  const params: Params = {}
  for (const [k, v] of Object.entries(s)) if (!(SHARED_KEYS as readonly string[]).includes(k)) params[k] = v
  const scoped = s.layers !== undefined || s.exceptLayers !== undefined
  return scoped ? { type: s.type, params, scoped } : { type: s.type, params }
}

const ORDER = CLASS_NAMES.join(", ")

/** Validate `raw` (the spec's `style`, maybe absent). Never throws. */
export function validateStyle(raw: unknown, o: StyleOptions): StyleResult {
  const none: StyleResult = { stages: [], cost: 0, passes: 0 }
  if (raw === undefined) return none
  if (!Array.isArray(raw)) {
    o.err("style", "must be an array of style stages")
    return none
  }
  if (raw.length > STYLE_LIMITS.styles) {
    o.err("style", `at most ${STYLE_LIMITS.styles} stages`)
    return none
  }
  const stages: StyleStage[] = []
  const entries: { i: number; def: StageDef; stage: StyleStage }[] = []
  let failed = false
  const err = (path: string, m: string) => {
    failed = true
    o.err(path, m)
  }
  raw.forEach((s: unknown, i: number) => {
    const at = `style[${i}]`
    if (!isPlain(s)) return err(at, "must be an object")
    const def = typeof s.type === "string" ? stageByType(s.type) : undefined
    if (!def) {
      const known = allStages().map((d) => d.type)
      return err(`${at}.type`, known.length ? `must be one of ${known.join(", ")}` : `${typeof s.type === "string" ? `"${clip(s.type)}"` : "it"} is not a style stage (none ship yet)`)
    }
    const stage: StyleStage = { type: def.type, mix: SHARED_PARAMS.mix.default, quiet: SHARED_PARAMS.quiet.default }
    let paramsOk = true
    for (const k of Object.keys(s)) {
      if (k === "type") continue
      if (BAD_KEYS.has(k)) {
        err(`${at}.${clip(k)}`, "refused key")
        continue
      }
      if (k === "note") {
        if (typeof s.note !== "string" || s.note.length > 200) err(`${at}.note`, "must be text up to 200 characters")
        else stage.note = s.note
        continue
      }
      if (k === "region") {
        const r = checkRegion(s.region, `${at}.region`, o.check, err)
        if (r) stage.region = r
        continue
      }
      if (k === "layers" || k === "exceptLayers") {
        const sc = checkScope(s[k], `${at}.${k}`, k === "exceptLayers", o.layers, err)
        // layers: "all" is every pixel: the same as no scope, so it is dropped.
        if (sc !== null && !(k === "layers" && sc === "all")) stage[k] = sc
        continue
      }
      const def2 = own(SHARED_PARAMS, k) ? SHARED_PARAMS[k as keyof typeof SHARED_PARAMS] : own(def.params, k) ? def.params[k] : undefined
      if (!def2) {
        err(`${at}.${clip(k)}`, `unknown param for ${def.type} (allowed: ${[...Object.keys(def.params), "mix", "quiet", "region", "layers", "exceptLayers", "note"].join(", ")})`)
        continue
      }
      const e = o.check(def2, s[k])
      if (e) {
        err(`${at}.${clip(k)}`, e)
        paramsOk = false
      } else stage[k] = s[k]
    }
    for (const [k, d] of Object.entries(def.params)) if (!own(stage, k)) stage[k] = d.default
    if (own(s, "layers") && own(s, "exceptLayers")) err(at, "takes layers or exceptLayers, not both")
    const rule = paramsOk && def.check ? def.check(stage) : null
    if (rule) err(at, `${def.type}: ${rule}`)
    const done = canonical(def, stage)
    stages.push(done)
    entries.push({ i, def, stage: done })
  })

  // The canonical order: each stage's class at least the class every stage before it ends at (a
  // stage that splits itself, film, ends at its grain's class).
  const classes = entries.map((e) => classOf(e.def, e.stage))
  const lasts = entries.map((e, n) => Math.max(classes[n]!, lastClassOf(e.def, e.stage)) as StageClass)
  entries.forEach((e, n) => {
    const c = classes[n]!
    const first = entries.findIndex((_, m) => m < n && lasts[m]! > c)
    if (first < 0) return
    const b = entries[first]!
    const was = lasts[first]! !== classes[first]! ? `${className(classes[first]!)} through ${className(lasts[first]!)}` : className(classes[first]!)
    const advice = orderFixes(entries, n, first).join(", or ")
    err(`style[${e.i}]`, `\`${e.def.type}\` (${className(c)}) comes after style[${b.i}] \`${b.def.type}\` (${was}): the order is ${ORDER}${advice ? `; ${advice}` : ""}`)
  })
  const prints = entries.filter((_, n) => classes[n] === PRINT_CLASS)
  if (prints.length > 1)
    err(`style[${prints[1]!.i}]`, `\`${prints[1]!.def.type}\` is a second print stage after style[${prints[0]!.i}] \`${prints[0]!.def.type}\`: a chain takes one (two screens moiré)`)
  const noisy = entries.filter((e) => e.def.addsNoise?.(e.stage) === true)
  if (noisy.length > 1)
    err(`style[${noisy[1]!.i}]`, `\`${noisy[1]!.def.type}\` adds noise, and so does style[${noisy[0]!.i}] \`${noisy[0]!.def.type}\`: keep one (two noise sources double the grain)`)
  if (noisy.length && typeof o.grain === "number" && o.grain > 0)
    err("grain", `must be 0 when a style stage adds noise (style[${noisy[0]!.i}] \`${noisy[0]!.def.type}\`)${o.grainSet ? "" : `; the default is ${o.grain}`}: set "grain": 0`)
  if (failed) return { stages, cost: 0, passes: 0 }

  try {
    const plan = planChain(stages.map(planStage))
    // Planned at a 4K export's scale too: a stage whose pass count follows the size is refused here, not at bake time.
    planChain(stages.map(planStage), 2)
    const passes = plan.passes.length
    if (passes > STYLE_LIMITS.stylePasses)
      err("style", `${passes} shader passes after merging, the budget is ${STYLE_LIMITS.stylePasses} (point-wise stages merge into the pass before them; each convolution pass counts)`)
    return { stages, cost: planCost(plan) + (plan.gbuffer ? o.idRaster() : 0), passes }
  } catch (e) {
    err("style", `a stage could not be planned: ${clip(String((e as Error)?.message ?? e), 160)}`)
    return { stages, cost: 0, passes: 0 }
  }
}

interface Entry {
  i: number
  def: StageDef
  stage: StyleStage
}

/**
 * The fixes for entries[n] following entries[first] out of order, as the
 * error words them. Each candidate is built as the chain it would give, and
 * offered only when that chain no longer has this pair out of order, has no
 * pair out of order that the chain did not already have, and plans within
 * the pass budget:
 *
 * - move the follower before the earlier stage;
 * - when the earlier stage spans classes and the follower belongs between
 *   its parts: split it around the follower, or keep only its early part
 *   when another stage adds noise;
 * - when the follower spans classes and the earlier stage belongs between
 *   its parts: the same, with the follower's early part moved before it.
 */
function orderFixes(entries: readonly Entry[], n: number, first: number): string[] {
  const e = entries[n]!
  const b = entries[first]!
  // A type the chain holds more than once is named by its place.
  const name = (x: Entry) => (entries.filter((y) => y.def.type === x.def.type).length > 1 ? `style[${x.i}]` : `\`${x.def.type}\``)
  const noisyBesides = (x: Entry) => entries.some((y) => y !== x && y.def.addsNoise?.(y.stage) === true)
  const span = (x: Entry) => [classOf(x.def, x.stage), Math.max(classOf(x.def, x.stage), lastClassOf(x.def, x.stage))] as const
  // A part keeps its stage's place (`i`); a late part is told apart by `late`.
  const part = (x: Entry, p: Params, late = false): Entry => ({ i: late ? -1 - x.i : x.i, def: x.def, stage: p as StyleStage })
  const moved = (chain: Entry[], x: Entry, before: Entry) => {
    const out = chain.filter((y) => y !== x)
    out.splice(out.indexOf(before), 0, x)
    return out
  }
  const fixes: { text: string; chain: Entry[] }[] = []
  const move = `move ${name(e)} before ${name(b)}`
  fixes.push({ text: move, chain: moved([...entries], e, b) })
  const [bc, bl] = span(b)
  const [ec, el] = span(e)
  const c = classOf(e.def, e.stage)
  // The earlier stage spans and the follower belongs between its parts (or at its first).
  if (b.def.split && bl !== bc && c >= bc) {
    const swapped = entries.map((y) => (y === b ? part(b, b.def.split!.early(b.stage)) : y))
    if (noisyBesides(b)) fixes.push({ text: b.def.split.noisy(name(b)), chain: swapped })
    else fixes.push({ text: b.def.split.clean(name(b)), chain: [...swapped, part(b, b.def.split.late(b.stage), true)] })
  }
  // The follower spans and the earlier stage belongs strictly between its parts.
  if (e.def.split && ec < bc && bc < el) {
    const early = part(e, e.def.split.early(e.stage))
    const swapped = moved(
      entries.map((y) => (y === e ? early : y)),
      early,
      b,
    )
    if (noisyBesides(e)) fixes.push({ text: `${move} and ${e.def.split.noisy(name(e))}`, chain: swapped })
    else fixes.push({ text: `${move} and ${e.def.split.clean(name(e))}`, chain: [...swapped, part(e, e.def.split.late(e.stage), true)] })
  }
  const had = outOfOrder(entries)
  had.delete(`${b.i}>${e.i}`)
  return fixes.filter((f) => [...outOfOrder(f.chain)].every((k) => had.has(k)) && inBudget(f.chain)).map((f) => f.text)
}

/** Every pair in `chain` whose earlier stage ends past the later one's class, as "i>j" by their places. */
function outOfOrder(chain: readonly Entry[]): Set<string> {
  const out = new Set<string>()
  for (let k = 0; k < chain.length; k++)
    for (let m = 0; m < k; m++) {
      const last = Math.max(classOf(chain[m]!.def, chain[m]!.stage), lastClassOf(chain[m]!.def, chain[m]!.stage))
      if (last > classOf(chain[k]!.def, chain[k]!.stage)) out.add(`${chain[m]!.i}>${chain[k]!.i}`)
    }
  return out
}

/** Whether `chain` plans, within STYLE_LIMITS. */
function inBudget(chain: readonly Entry[]): boolean {
  if (chain.length > STYLE_LIMITS.styles) return false
  try {
    return planChain(chain.map((x) => planStage(x.stage))).passes.length <= STYLE_LIMITS.stylePasses
  } catch {
    return false
  }
}

/**
 * A stage with its keys in one order whatever order the spec wrote them in
 * (type, its own params as declared, mix, quiet, region, note), so the
 * chain's JSON, and with it the scene's hash, file name and raster cache
 * key, is canonical.
 */
function canonical(def: StageDef, s: StyleStage): StyleStage {
  const out: Record<string, unknown> = { type: s.type }
  for (const k of Object.keys(def.params)) out[k] = s[k]
  out.mix = s.mix
  out.quiet = s.quiet
  if (s.region) out.region = { top: s.region.top, bottom: s.region.bottom, feather: s.region.feather }
  if (s.layers !== undefined) out.layers = s.layers
  if (s.exceptLayers !== undefined) out.exceptLayers = s.exceptLayers
  if (s.note !== undefined) out.note = s.note
  return out as StyleStage
}

function checkRegion(v: unknown, at: string, check: StyleOptions["check"], err: (p: string, m: string) => void): StageRegion | null {
  if (!isPlain(v)) {
    err(at, 'must be { "top": position, "bottom": position, "feather": design px }')
    return null
  }
  const r: Record<string, unknown> = {}
  let ok = true
  for (const k of Object.keys(v)) {
    const def = own(REGION_PARAMS, k) ? REGION_PARAMS[k as keyof typeof REGION_PARAMS] : undefined
    if (!def) {
      err(`${at}.${clip(k)}`, "unknown key (allowed: top, bottom, feather)")
      ok = false
      continue
    }
    const e = check(def, v[k])
    if (e) {
      err(`${at}.${k}`, e)
      ok = false
    } else r[k] = v[k]
  }
  for (const [k, d] of Object.entries(REGION_PARAMS)) if (!own(r, k)) r[k] = d.default
  if (typeof r.top === "number" && typeof r.bottom === "number" && r.top >= r.bottom) {
    err(at, "top must be above bottom")
    ok = false
  }
  return ok ? { top: r.top, bottom: r.bottom, feather: r.feather as number } : null
}

/** The most entries a scope's list takes (one per layer). */
const SCOPE_MAX = 24

/**
 * A stage's `layers` or `exceptLayers`: "solid", "all" or a list of layer
 * indices and types, each naming a layer of this scene that writes an ID
 * (idrules.ts). Returns the scope (a list copied, in canonical order:
 * indices ascending, then types by name) or null after an error.
 */
function checkScope(v: unknown, at: string, except: boolean, layers: readonly Params[] | null, err: (p: string, m: string) => void): LayerScope | null {
  const shape = 'must be "solid", "all", or a list of layer indices (into layers) and layer types'
  if (v === "solid" || v === "all") {
    if (except && v === "all") {
      err(at, '"all" leaves no pixel for the stage: leave the stage out, or name the layers it skips')
      return null
    }
    return v
  }
  if (!Array.isArray(v) || v.length === 0 || v.length > SCOPE_MAX) {
    err(at, `${shape} (1 to ${SCOPE_MAX} entries)`)
    return null
  }
  let ok = true
  const seen = new Set<unknown>()
  const out: (number | string)[] = []
  v.forEach((item: unknown, n: number) => {
    const here = `${at}[${n}]`
    const bad = (m: string) => {
      err(here, m)
      ok = false
    }
    if (seen.has(item)) return bad("is listed twice")
    seen.add(item)
    if (typeof item === "number") {
      if (!Number.isInteger(item) || item < 0 || item >= MAX_IDS) return bad("a layer index is a whole number from 0")
      if (layers) {
        const l = layers[item]
        if (!l) return bad(`there is no layers[${item}] (the scene has ${layers.length} layers)`)
        const kind = idKind(l)
        if (kind !== "solid") return bad(`layers[${item}] is a ${String(l.type)}, which writes no ID (${kind}: ${idRule(l.type)?.why ?? "unknown"}): a scope names solid layers`)
      }
      out.push(item)
      return
    }
    if (typeof item === "string") {
      const rule = idRule(item)
      if (!rule) return bad(`"${clip(item)}" is not a layer type`)
      if (rule.kind !== "solid" && typeof rule.kind !== "function") return bad(`a ${item} writes no ID (${rule.kind}: ${rule.why}): a scope names solid layers`)
      if (layers && !layers.some((l, i) => i < MAX_IDS && l.type === item && idKind(l) === "solid"))
        return bad(layers.some((l) => l.type === item) ? `this scene's ${item} layers write no ID (${rule.why})` : `this scene has no ${item} layer`)
      out.push(item)
      return
    }
    bad("must be a layer index or a layer type")
  })
  // Canonical order (indices ascending, then types by name): a list's order means nothing, so two
  // orders of one scope are one scene with one hash.
  out.sort((a, b) => (typeof a === typeof b ? (a < b ? -1 : a > b ? 1 : 0) : typeof a === "number" ? -1 : 1))
  return ok ? out : null
}
