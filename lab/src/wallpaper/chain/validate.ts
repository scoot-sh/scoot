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
import { allStages, classOf, className, SHARED_KEYS, stageByType } from "./registry.ts"
import { CLASS_NAMES, PRINT_CLASS, type StageDef, type StageRegion, type StyleStage } from "./types.ts"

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
    help: "how far the stage's high-frequency work (a screen, hatching, grain, a dither) is turned down inside the bar band, so the bar stays calm (1 removes it there)",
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
  return { type: s.type, params }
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
      const def2 = own(SHARED_PARAMS, k) ? SHARED_PARAMS[k as keyof typeof SHARED_PARAMS] : own(def.params, k) ? def.params[k] : undefined
      if (!def2) {
        err(`${at}.${clip(k)}`, `unknown param for ${def.type} (allowed: ${[...Object.keys(def.params), "mix", "quiet", "region", "note"].join(", ")})`)
        continue
      }
      const e = o.check(def2, s[k])
      if (e) err(`${at}.${clip(k)}`, e)
      else stage[k] = s[k]
    }
    for (const [k, d] of Object.entries(def.params)) if (!own(stage, k)) stage[k] = d.default
    const done = canonical(def, stage)
    stages.push(done)
    entries.push({ i, def, stage: done })
  })

  // The canonical order: each stage's class at least the class of every stage before it.
  const classes = entries.map((e) => classOf(e.def, e.stage))
  entries.forEach((e, n) => {
    const c = classes[n]!
    const first = entries.findIndex((_, m) => m < n && classes[m]! > c)
    if (first < 0) return
    const b = entries[first]!
    err(
      `style[${e.i}]`,
      `\`${e.def.type}\` (${className(c)}) comes after style[${b.i}] \`${b.def.type}\` (${className(classes[first]!)}): the order is ${ORDER}; move \`${e.def.type}\` before \`${b.def.type}\``,
    )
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
    return { stages, cost: planCost(plan), passes }
  } catch (e) {
    err("style", `a stage could not be planned: ${clip(String((e as Error)?.message ?? e), 160)}`)
    return { stages, cost: 0, passes: 0 }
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
