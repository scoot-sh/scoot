// The style chain for agents and tools: its JSON Schema branch and its
// catalog entry (every stage with its params, ranges, class, cost and an
// example). spec.ts passes its own param-to-schema function in, so a
// stage's params read exactly like a layer's.

import type { ParamDef } from "../catalog.ts"
import { COST } from "../cost.ts"
import { planChain, planCost } from "./plan.ts"
import { allStages, classOf, className } from "./registry.ts"
import { QUIET_FEATHER } from "./glsl.ts"
import { CLASS_NAMES, type StageDef } from "./types.ts"
import { REGION_PARAMS, SHARED_PARAMS, STYLE_LIMITS } from "./validate.ts"

const ORDER = CLASS_NAMES.map((n, i) => `${i + 1} ${n}`).join(", ")

const SUMMARY = `Optional post-process styles over the whole raster, in order: after the SVG and its WebGL layers, before the grain. A stage is a curated program with typed, ranged params (never GLSL). The validator holds the chain to the class order ${ORDER} and never reorders it: a stage out of order is refused with the move that fixes it. At most ${STYLE_LIMITS.styles} stages, one print stage (class 6), and one stage that adds noise (none when the top-level grain is over 0); at most ${STYLE_LIMITS.stylePasses} shader passes after merging (consecutive point-wise stages share a pass, and point-wise stages after a convolution stage join its last pass). Every stage also takes mix (0..1, default 1), quiet (0..1, default 0.6: its screens, hatching, grain or dither turned down inside the bar band, fading out over ${QUIET_FEATHER} design px below it) and region ({ top, bottom, feather }: where it applies). Colors are palette roles and lengths are design px, so a styled scene re-themes and looks the same at every size. A styled scene needs WebGL2 and exists only as a raster: the live SVG never shows the chain.`

/** The `style` property of the scene's JSON Schema. */
export function styleSchema(paramSchema: (def: ParamDef) => object): object {
  const stages = allStages()
  const shared = Object.fromEntries(Object.entries(SHARED_PARAMS).map(([k, d]) => [k, paramSchema(d)]))
  const region = {
    type: "object",
    additionalProperties: false,
    description: "Where the stage applies: from top to bottom (positions), with a soft edge. Absent: the whole canvas.",
    properties: Object.fromEntries(Object.entries(REGION_PARAMS).map(([k, d]) => [k, paramSchema(d)])),
  }
  return {
    type: "array",
    maxItems: STYLE_LIMITS.styles,
    description: SUMMARY,
    // No stage ships yet: an empty chain is all that validates.
    items: stages.length
      ? {
          oneOf: stages.map((s) => ({
            type: "object",
            description: `${s.help} Class ${classLabel(s)}; ${s.kind === "point" ? "point-wise" : "convolution"}.`,
            additionalProperties: false,
            required: ["type"],
            properties: { type: { const: s.type }, note: { type: "string", maxLength: 200 }, ...shared, region, ...Object.fromEntries(Object.entries(s.params).map(([k, d]) => [k, paramSchema(d)])) },
          })),
        }
      : false,
  }
}

const classLabel = (s: StageDef) => {
  if (typeof s.class === "number") return `${s.class} (${className(s.class)})`
  return "by its params"
}

/** The chain as catalog data: the rules and every stage. */
export function describeStyles() {
  return {
    help: SUMMARY,
    order: CLASS_NAMES,
    limits: STYLE_LIMITS,
    shared: { ...SHARED_PARAMS, region: REGION_PARAMS },
    cost: `A chain costs ${COST.styleBase} full-canvas passes for reading the raster and writing it back, plus ${COST.styleTap} per texture tap per pixel over the canvas (a pass at half scale costs a quarter)${COST.gbuffer ? `, plus ${COST.gbuffer} when a stage reads the G-buffer` : ""}; it counts toward the raster budget with the layers.`,
    stages: allStages().map((s) => {
      const example = { ...s.example }
      let cost: number | null = null
      try {
        cost = Math.round(planCost(planChain([{ type: s.type, params: defaults(s) }])) * 100) / 100
      } catch {
        cost = null
      }
      return {
        type: s.type,
        help: s.help,
        class: typeof s.class === "number" ? { n: s.class, name: className(s.class) } : { n: classOf(s, defaults(s)), name: `${className(classOf(s, defaults(s)))} at its defaults; it depends on its params` },
        kind: s.kind,
        gbuffer: !!s.gbuffer,
        params: Object.fromEntries(Object.entries(s.params).map(([k, d]) => [k, { ...d }])),
        /** Its raster cost alone at its defaults, in full-canvas passes (the chain's fixed part included). */
        cost: { raster: cost },
        example,
      }
    }),
  }
}

const defaults = (s: StageDef) => Object.fromEntries(Object.entries(s.params).map(([k, d]) => [k, d.default]))
