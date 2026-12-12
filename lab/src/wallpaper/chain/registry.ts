// The style stage registry: every stage a spec's `style` chain can name.
// The validator, the JSON Schema, lab.describeCatalog(), the renderer's job
// builder and the runner all read it at call time.
//
// Shipped stages are listed in stages/index.ts (one file per stage under
// stages/). registerStage adds one at run time, which is how the tests and
// the runner's browser checks register their fixture stages.

import type { Params } from "../catalog.ts"
import { globalNames } from "./glsl.ts"
import { SHIPPED_STAGES } from "./stages/index.ts"
import { CLASS_NAMES, type StageClass, type StageContext, type StageDef } from "./types.ts"

/** Keys of a stage entry that are not its own params. */
export const SHARED_KEYS = ["type", "note", "mix", "quiet", "region", "layers", "exceptLayers"] as const
/** Names no stage may declare as its own param. */
const RESERVED = new Set<string>([...SHARED_KEYS, "seed", "__proto__", "constructor", "prototype"])
/**
 * The names (after the stage's prefix) a pass declares for the stage itself
 * (plan.ts: slotUniforms' mix, quiet, region and seed, a scoped stage's
 * scope; a convolution pass's samplers src, in and p0, p1, ...). A stage's
 * own `$` name, table or uniform taking one would be declared twice in the
 * pass and fail to compile, so the registry refuses it.
 */
const PASS_NAMES = new Set<string>(["mix", "quiet", "region", "seed", "scope", "src", "in"])
const passName = (n: string) => PASS_NAMES.has(n) || /^p[0-9]+$/.test(n)
const NAME = /^[a-z][a-zA-Z0-9]{0,23}$/

const stages = new Map<string, StageDef>()

/** A neutral context for running a stage's uniforms on its example at registration. */
const PROBE: StageContext = { k: 1, W: 1920, H: 1080, w: 1920, h: 1080, color: () => [0.5, 0.5, 0.5], x: () => 960, y: () => 540 }

/** A stage by its type, or undefined. */
export const stageByType = (type: string): StageDef | undefined => stages.get(type)

/** Every registered stage, in registration order. */
export const allStages = (): StageDef[] => [...stages.values()]

/** A stage's class at its params. */
export function classOf(def: StageDef, p: Params): StageClass {
  return typeof def.class === "function" ? def.class(p) : def.class
}

/** Where a stage ends at its params: its lastClass, else its class (types.ts). */
export function lastClassOf(def: StageDef, p: Params): StageClass {
  return def.lastClass ? def.lastClass(p) : classOf(def, p)
}

/** A class's name (`lens`). */
export const className = (c: StageClass) => CLASS_NAMES[c - 1]!

/**
 * Add a stage; returns the function that removes it. Throws on a malformed
 * definition (a stage author's error, caught by its tests): a name taken or
 * not camelCase, a param named like a shared one, a class out of 1..7, a
 * point-wise stage whose GLSL does not define `$apply`, GLSL (a
 * convolution stage's at its defaults) declaring a top-level name without
 * the `$` prefix (two stages in one pass, or one stage twice, would
 * collide), a table that is misnamed or not w x h RGBA8 bytes, a uniform
 * (from the stage's example) named like one of its tables, or a `$` name,
 * table or uniform named like one the pass declares for the stage (`scope`,
 * `src`, `p0`: PASS_NAMES).
 */
export function registerStage(def: StageDef): () => void {
  if (!NAME.test(def.type)) throw new Error(`stage type "${def.type}" must be camelCase, 1 to 24 characters`)
  if (stages.has(def.type)) throw new Error(`stage type "${def.type}" is already registered`)
  for (const k of Object.keys(def.params)) {
    if (RESERVED.has(k)) throw new Error(`stage ${def.type}: param "${k}" is reserved (shared by every stage)`)
    if (!NAME.test(k)) throw new Error(`stage ${def.type}: param "${k}" must be camelCase`)
  }
  if (typeof def.class === "number" && !(def.class >= 1 && def.class <= 7 && Number.isInteger(def.class))) throw new Error(`stage ${def.type}: class must be 1 to 7`)
  if (def.lastClass && !def.split) throw new Error(`stage ${def.type}: a stage with lastClass says how to split it (split)`)
  if (def.kind === "point" && !/\bvec3\s+\$apply\s*\(/.test(def.glsl)) throw new Error(`stage ${def.type}: its GLSL must define vec3 $apply(vec3 c, vec2 p, ivec2 ip, float hf)`)
  for (const [k, t] of Object.entries(def.tables ?? {})) {
    if (!NAME.test(k)) throw new Error(`stage ${def.type}: table "${k}" must be camelCase`)
    if (RESERVED.has(k) || passName(k)) throw new Error(`stage ${def.type}: table "${k}" is reserved (a name the pass declares for the stage)`)
    if (!(Number.isInteger(t.w) && Number.isInteger(t.h) && t.w > 0 && t.h > 0 && t.data.length === t.w * t.h * 4)) throw new Error(`stage ${def.type}: table "${k}" must be w x h RGBA8 bytes`)
  }
  if (def.example.type !== def.type) throw new Error(`stage ${def.type}: its example must name its type`)
  // A uniform named like a table would shadow it in the pass: catch it here, on the example's params.
  const exampleParams: Params = { ...Object.fromEntries(Object.entries(def.params).map(([k, d]) => [k, d.default])), ...def.example }
  const exampleUniforms = def.uniforms(exampleParams, PROBE)
  for (const k of Object.keys(def.tables ?? {})) if (k in exampleUniforms) throw new Error(`stage ${def.type}: uniform "${k}" is also a table's name`)
  for (const k of Object.keys(exampleUniforms)) if (passName(k)) throw new Error(`stage ${def.type}: uniform "${k}" is reserved (a name the pass declares for the stage)`)
  const sources = def.kind === "point" ? [def.glsl] : def.passes(Object.fromEntries(Object.entries(def.params).map(([k, d]) => [k, d.default])), 1).map((p) => p.glsl)
  for (const src of sources) {
    const bare = globalNames(src).find((n) => !n.startsWith("$"))
    if (bare !== undefined) throw new Error(`stage ${def.type}: its GLSL declares "${bare}" without the $ prefix (two of it in one pass would collide)`)
    const taken = globalNames(src).find((n) => passName(n.slice(1)))
    if (taken !== undefined) throw new Error(`stage ${def.type}: its GLSL declares "${taken}", a name the pass declares for the stage`)
  }
  stages.set(def.type, def)
  return () => {
    if (stages.get(def.type) === def) stages.delete(def.type)
  }
}

for (const def of SHIPPED_STAGES) registerStage(def)
