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
import { CLASS_NAMES, type StageClass, type StageDef } from "./types.ts"

/** Keys of a stage entry that are not its own params. */
export const SHARED_KEYS = ["type", "note", "mix", "quiet", "region"] as const
/** Reserved for the G-buffer's scoping params; no stage may declare them. */
const RESERVED = new Set<string>([...SHARED_KEYS, "layers", "exceptLayers", "seed", "__proto__", "constructor", "prototype"])
const NAME = /^[a-z][a-zA-Z0-9]{0,23}$/

const stages = new Map<string, StageDef>()

/** A stage by its type, or undefined. */
export const stageByType = (type: string): StageDef | undefined => stages.get(type)

/** Every registered stage, in registration order. */
export const allStages = (): StageDef[] => [...stages.values()]

/** A stage's class at its params. */
export function classOf(def: StageDef, p: Params): StageClass {
  return typeof def.class === "function" ? def.class(p) : def.class
}

/** A class's name (`lens`). */
export const className = (c: StageClass) => CLASS_NAMES[c - 1]!

/**
 * Add a stage; returns the function that removes it. Throws on a malformed
 * definition (a stage author's error, caught by its tests): a name taken or
 * not camelCase, a param named like a shared one, a class out of 1..7, a
 * point-wise stage whose GLSL does not define `$apply`, or GLSL (a
 * convolution stage's at its defaults) declaring a top-level name without
 * the `$` prefix: two stages in one pass, or one stage twice, would collide.
 */
export function registerStage(def: StageDef): () => void {
  if (!NAME.test(def.type)) throw new Error(`stage type "${def.type}" must be camelCase, 1 to 24 characters`)
  if (stages.has(def.type)) throw new Error(`stage type "${def.type}" is already registered`)
  for (const k of Object.keys(def.params)) {
    if (RESERVED.has(k)) throw new Error(`stage ${def.type}: param "${k}" is reserved (shared by every stage)`)
    if (!NAME.test(k)) throw new Error(`stage ${def.type}: param "${k}" must be camelCase`)
  }
  if (typeof def.class === "number" && !(def.class >= 1 && def.class <= 7 && Number.isInteger(def.class))) throw new Error(`stage ${def.type}: class must be 1 to 7`)
  if (def.kind === "point" && !/\bvec3\s+\$apply\s*\(/.test(def.glsl)) throw new Error(`stage ${def.type}: its GLSL must define vec3 $apply(vec3 c, vec2 p, ivec2 ip, float hf)`)
  if (def.example.type !== def.type) throw new Error(`stage ${def.type}: its example must name its type`)
  const sources = def.kind === "point" ? [def.glsl] : def.passes(Object.fromEntries(Object.entries(def.params).map(([k, d]) => [k, d.default])), 1).map((p) => p.glsl)
  for (const src of sources) {
    const bare = globalNames(src).find((n) => !n.startsWith("$"))
    if (bare !== undefined) throw new Error(`stage ${def.type}: its GLSL declares "${bare}" without the $ prefix (two of it in one pass would collide)`)
  }
  stages.set(def.type, def)
  return () => {
    if (stages.get(def.type) === def) stages.delete(def.type)
  }
}

for (const def of SHIPPED_STAGES) registerStage(def)
