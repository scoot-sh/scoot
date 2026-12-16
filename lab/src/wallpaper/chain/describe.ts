// The style chain for agents and tools: its JSON Schema branch and its
// catalog entry (every stage with its params, ranges, class, cost and an
// example). spec.ts passes its own param-to-schema function in, so a
// stage's params read exactly like a layer's.

import type { ParamDef } from "../catalog.ts"
import { COST } from "../cost.ts"
import { planChain, planCost } from "./plan.ts"
import { allStages, classOf, className, lastClassOf } from "./registry.ts"
import { QUIET_FEATHER } from "./glsl.ts"
import { CLASS_NAMES, type StageDef } from "./types.ts"
import { REGION_PARAMS, SHARED_PARAMS, STYLE_LIMITS } from "./validate.ts"
import { ID_RULES } from "./idrules.ts"
import { MAX_IDS } from "./gbuffer.ts"

const ORDER = CLASS_NAMES.map((n, i) => `${i + 1} ${n}`).join(", ")

const SUMMARY = `Optional post-process styles over the whole raster, in order: after the SVG and its WebGL layers, before the grain. A stage is a curated program with typed, ranged params (never GLSL). The validator holds the chain to the class order ${ORDER} and never reorders it: a stage out of order is refused with the move that fixes it. A stage can span classes (film: its lens parts at 5, its grain at 7); a stage of a class it spans may not follow it. At most ${STYLE_LIMITS.styles} stages, one print stage (class 6), and one stage that adds noise (none when the top-level grain is over 0); at most ${STYLE_LIMITS.stylePasses} shader passes after merging (consecutive point-wise stages share a pass, and point-wise stages after a convolution stage join its last pass). Every stage also takes mix (0..1, default 1), quiet (0..1, default 0.6: its screens, hatching, grain or dither turned down inside the bar band, fading out over ${QUIET_FEATHER} design px below it), region ({ top, bottom, feather }: where it applies) and layers or exceptLayers (a layer scope: only, or everywhere but, where the named layers are on top, per pixel from the G-buffer). Colors are palette roles and lengths are design px, so a styled scene re-themes and looks the same at every size. An unknown stage or param is refused. One print stage, because two screens moiré. The top-level grain defaults to 0.04, so a chain with a noise stage sets "grain": 0. An out-of-order error reads like: style[2]: \`outline\` (line) comes after style[1] \`film\` (lens): the order is paint, tone, line, material, lens, print, grain; move \`outline\` before \`film\`. The chain counts toward the raster budget: ${COST.styleBase} passes for reading the raster and writing it back, plus ${COST.styleTap} per texture tap per pixel over the canvas (each pass adds 2 taps for its draw; a pass at half scale costs a quarter); lab.validateWallpaper reports the total in raster, and an over-budget error says how much of it is the chain. A kernel in design px takes more taps at a larger output, so a 3840-wide export of a chain with a wide kernel can be refused where the 1920-wide one is not. A chain that reads the G-buffer (a layer scope, or a stage such as paper) costs ${COST.gbuffer} more plus the scene's solid layers priced again without their light or mirror (a terrain3d reuses its mesh and adds a flat ${COST.gl} for its ID bitmap), so a scene with heavy solid layers can have no room for one. A styled scene needs WebGL2 and exists only as a raster: the live SVG never shows the chain; the raster the lab paints and the baked WebP do. Without WebGL2, lab.validateWallpaper, lab.composeWallpaper and lab.generateLook refuse it with one sentence and nothing changes. The chain's time counts toward the 2 s ceiling, and the bitmap cache key includes it. A spec without style, or with an empty one, keeps its hash, file name and bytes. A stage whose shader fails to compile in this browser fails the raster with a sentence naming the stage; nothing is painted, cached or baked.`

/** What a layer scope (layers, exceptLayers) is, for the schema and the catalog. */
const SCOPE_HELP =
  'A layer scope, per pixel from the G-buffer: "solid" (every layer that writes an ID), "all" (the same as leaving it out), or a list of layer indices (into layers) and layer types, such as ["sun"] or [2, "ridges"]; exceptLayers: ["sun"] keeps the sun clean. A stage takes layers or exceptLayers, not both. Only solid layers can be named (see lab.describeCatalog().styleChain.gbuffer.layers): land, sky, buildings, suns, water and the like. A fill, waves, water, terrain3d or scene3d layer under 0.5 opacity is a tint and writes no ID; light and marks (glow, stars, patterns, shaders, linework) write none, so a faint pattern never claims the canvas; the filter layers leave the IDs below them as they are; a scene3d layer\'s room and props are one ID and its window\'s glass is a hole, so the sky and sun seen through it keep theirs. Naming a layer that writes no ID is refused (style[0].layers[0]: layers[1] is a glow, which writes no ID): name the layer under it, or use exceptLayers to leave the solid layers around it out. lab.wallpaperIdMap() (lab_wallpaper_id_map) draws the G-buffer for any scene, with every ID and the share of the canvas it covers: look at it before scoping a stage. A scope reads the G-buffer, which costs.'

const scopeSchema = (except: boolean) => ({
  description: `${except ? "Everywhere but where these layers are on top." : "Only where these layers are on top."} ${SCOPE_HELP}`,
  oneOf: [{ enum: except ? ["solid"] : ["solid", "all"] }, { type: "array", minItems: 1, maxItems: 24, uniqueItems: true, items: { oneOf: [{ type: "integer", minimum: 0, maximum: MAX_IDS - 1 }, { type: "string" }] } }],
})

/** The `style` property of the scene's JSON Schema. */
export function styleSchema(paramSchema: (def: ParamDef) => object): object {
  const stages = allStages()
  const shared = Object.fromEntries(Object.entries(SHARED_PARAMS).map(([k, d]) => [k, paramSchema(d)]))
  const region = {
    type: "object",
    additionalProperties: false,
    description: "Where the stage applies: from top to bottom (positions on the y axis, in any form a layer's position takes; { mirror: subject } needs a subject layer), with a soft edge. Absent: the whole canvas. top must land above bottom: two fractions out of order are refused by the validator, and anchors that land out of order in the scene's composition ({ top: horizon, bottom: bar }) fail the render with a sentence.",
    properties: Object.fromEntries(Object.entries(REGION_PARAMS).map(([k, d]) => [k, paramSchema(d)])),
  }
  return {
    type: "array",
    maxItems: STYLE_LIMITS.styles,
    description: SUMMARY,
    // One branch per registered stage (quantize ships, so there is always one;
    // an empty oneOf is not valid JSON Schema, hence `false`: only [] validates).
    items: stages.length
      ? {
          oneOf: stages.map((s) => ({
            type: "object",
            description: `${s.help} Class ${classLabel(s)}; ${s.kind === "point" ? "point-wise" : "convolution"}.`,
            additionalProperties: false,
            required: ["type"],
            not: { required: ["layers", "exceptLayers"] },
            properties: { type: { const: s.type, description: `the stage: ${s.type}` }, note: { type: "string", maxLength: 200, description: "a comment, never drawn; it changes the scene's hash like any key" }, ...shared, region, layers: scopeSchema(false), exceptLayers: scopeSchema(true), ...Object.fromEntries(Object.entries(s.params).map(([k, d]) => [k, paramSchema(d)])) },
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
    shared: { ...SHARED_PARAMS, region: REGION_PARAMS, layers: SCOPE_HELP, exceptLayers: `the complement of layers; ${SCOPE_HELP}` },
    cost: `A chain costs ${COST.styleBase} full-canvas passes for reading the raster and writing it back, plus ${COST.styleTap} per texture tap per pixel over the canvas (a pass at half scale costs a quarter); when a stage reads the G-buffer (or is scoped to layers), plus ${COST.gbuffer} and the scene's solid layers priced again (their light off, a water layer's mirror off, a terrain3d's draw without its mesh, a scene3d's flat draw of its geometry). It counts toward the raster budget with the layers.`,
    gbuffer: {
      help: "The G-buffer is the scene's structure map, drawn again in ID mode when a stage reads it: per pixel R = layer index + 1 (0: no solid layer), G = depth 0 far .. 255 near (the sky 0; each later solid layer a step nearer, a ridges or waves layer one step per band, terrain3d and scene3d their true view depth inside their step), B = the sub-index inside the layer (a ridge band, a tree, a window), A = coverage. Only solid layers write IDs, flat and without anti-aliasing (their light, gradients, opacity and filters off). lab_wallpaper_id_map draws it for any scene.",
      layers: Object.fromEntries(Object.entries(ID_RULES).map(([t, r]) => [t, { kind: typeof r.kind === "function" ? "solid (under half opacity: atmosphere)" : r.kind, sub: r.sub ?? null, why: r.why }])),
    },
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
        class: classEntry(s),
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

/** A stage's class for the catalog; a stage that splits itself also says where it ends (`through`). */
function classEntry(s: StageDef) {
  const d = defaults(s)
  const n = classOf(s, d)
  const entry: { n: number; name: string; through?: { n: number; name: string } } =
    typeof s.class === "number" && !s.lastClass ? { n, name: className(n) } : { n, name: `${className(n)} at its defaults; it depends on its params` }
  const last = lastClassOf(s, d)
  if (last !== n) entry.through = { n: last, name: `${className(last)}: ${s.split ? `no stage between may follow it; to put one between, ${s.split.clean(`\`${s.type}\``)}` : "no stage between may follow it"}` }
  return entry
}

const defaults = (s: StageDef) => Object.fromEntries(Object.entries(s.params).map(([k, d]) => [k, d.default]))
