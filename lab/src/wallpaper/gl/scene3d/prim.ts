// The scene3d layer as a catalog primitive: one WebGL bitmap holding a
// lit 3D still (a camera, a room, props from the registry, one key light
// with a shadow, baked AO). It resolves its params to a job (job.ts),
// exports its props' projected anchors to every layer of the scene
// (prop:<id>, prop:<id>.<anchor>, set:window), reports its subject's place
// for the critique, and checks what spans its params: triangle, proxy and
// AO-bake caps, and a framing that keeps props out of the bar band.

import type { Env, LayerContext, Params, Primitive } from "../../catalog.ts"
import { COST } from "../../cost.ts"
import { embed } from "../prims.ts"
import { sceneCounts } from "./build.ts"
import type { Scene3dJob } from "./job.ts"
import { SCENE3D_LIMITS, SCENE3D_PARAMS } from "./layer.ts"
import { anchorNames, boundLight, frameErrors, frameWarnings, lightNodes, projectAnchors, sceneModel, solveView, subjectOnScreen, type SceneModel } from "./view.ts"
import { SET_PARTS } from "./set.ts"
import { PROP_BY_KIND } from "./props/index.ts"

const N = (v: unknown) => v as number

/** The JS AO bake's work: every vertex against every proxy (an upper bound: far proxies are skipped). */
export function aoPairs(c: { verts: number; proxies: number }) {
  return c.verts * c.proxies
}

/**
 * A scene3d layer's raster cost (cost.ts): its bitmap, the shaded raster
 * over the canvas, the shadow pass, its triangles and the AO bake. Params
 * not yet normalized take their defaults; ones that do not check cost
 * Infinity (the validator refuses them anyway).
 */
export function scene3dCost(p: Params): number {
  const q: Params = { ...p }
  for (const [k, def] of Object.entries(SCENE3D_PARAMS)) {
    if (def.kind !== "object") continue
    let ok = true
    const v = def.check(q[k] === undefined ? def.default : q[k], () => (ok = false))
    if (!ok) return Infinity
    q[k] = v
  }
  const c = sceneCounts(sceneModel(q, 0))
  return COST.gl + COST.scene3dPixel + COST.scene3dShadow + c.tris * COST.tri + aoPairs(c) * COST.aoPair
}

/**
 * A scene3d layer's G-buffer ID draw (chain/idmap.ts): its bitmap and its
 * geometry built again (no AO bake) and drawn once, flat (no shadow pass,
 * no shaded raster). Params that do not check cost Infinity, as scene3dCost.
 */
export function scene3dIdCost(p: Params): number {
  const q: Params = { ...p }
  for (const [k, def] of Object.entries(SCENE3D_PARAMS)) {
    if (def.kind !== "object") continue
    let ok = true
    const v = def.check(q[k] === undefined ? def.default : q[k], () => (ok = false))
    if (!ok) return Infinity
    q[k] = v
  }
  return COST.gl + sceneCounts(sceneModel(q, 0)).tris * COST.tri
}

/** Whether a scene3d layer's own `anchor` could depend on its own props: an exported point (alone or in { at, d }) or a mirror of the subject. */
export function circularAnchor(a: unknown): boolean {
  if (typeof a === "string") return /^(prop|set):/.test(a)
  if (typeof a !== "object" || a === null) return false
  const o = a as { at?: unknown; mirror?: unknown }
  return o.mirror !== undefined || /^(prop|set):/.test(String(o.at))
}

const DOWN: [number, number, number] = [0, -1, 0]

/** The lamp's light: at its bound node's bulb, pointing along its shade, or at `at` pointing down. */
function lampJob(m: SceneModel, lamp: Record<string, unknown>, color: (v: unknown) => string): NonNullable<Scene3dJob["light"]["lamp"]> {
  const bound = typeof lamp.on === "string" ? boundLight(m, lamp.on) : null
  const cone = N(lamp.cone)
  return {
    at: bound ? bound.at : [...(lamp.at as [number, number, number])],
    dir: bound ? bound.dir : DOWN,
    cone: cone > 0 ? Math.cos((cone * Math.PI) / 180) : -1,
    color: color(lamp.color),
    strength: N(lamp.strength),
    reach: N(lamp.reach),
  }
}

/** The camera's anchor in NDC (-1 left, 1 right), from the layer's `anchor` param. */
const anchorNdc = (p: Params, x: (v: unknown) => number, W: number) => (x(p.anchor) / W) * 2 - 1

function view(p: Params, ctx: LayerContext): { m: SceneModel; v: ReturnType<typeof solveView> } {
  const m = sceneModel(p, ctx.seed)
  return { m, v: solveView(m, ctx.comp.W / ctx.comp.H, anchorNdc(p, ctx.x, ctx.comp.W)) }
}

export const SCENE3D_PRIMITIVE: Primitive = {
  type: "scene3d",
  help: `A lit 3D still in one WebGL bitmap: a camera (perspective or ortho) trucked so the subject prop lands on \`anchor\`, a room (desk, wall, floor, a window whose clear glass shows the layers drawn before this one: the scene's own sky), props from the registry (nodes: kind, at, yaw, params, roles), one key light with a soft shadow, the window's fill, hemisphere ambient, baked contact AO, poster bands and split-tone warmth. Exports its props' screen points as anchors for every layer (x: "prop:turntable.spindle", "set:window"). Caps: ${SCENE3D_LIMITS.nodes} nodes, ${SCENE3D_LIMITS.tris} triangles, ${SCENE3D_LIMITS.proxies} AO proxies; no prop may reach the top ${Math.round(SCENE3D_LIMITS.band * 100)}% (the bar band). At most 3 GL layers. Meters, y up; the wall stands behind, toward -z. A prop's emissive parts (a lamp's bulb and inside, a deck's meters and power light) draw at their color's full strength, unlit, whatever the node's material: add a glow layer at prop:lamp.bulb for the halo and a wisp at prop:mug.steam for steam. Every layer of the scene, before or after this one, can use the exported points as any x or y, or either half of a point such as the stars' pole, alone or as { "at": "prop:turntable.needle", "d": 0.01 }: prop:<id> (a node's center) and prop:<id>.<anchor>, where id defaults to the kind (records, then records-2), and set:window (the opening's center), set:window.tl and set:window.br (the top-left and bottom-right of the box the opening projects to). A name no scene3d layer exports is refused, with the names that are; the validator and the renderer run the same projection. The validator refuses, with a path and a reason: a prop reaching the bar band or sitting behind the camera (checked at 1920x1080), more than ${SCENE3D_LIMITS.tris} triangles, more than ${SCENE3D_LIMITS.proxies} AO proxies, an AO bake over ${SCENE3D_LIMITS.aoPairs} vertex-proxy pairs, an unknown prop, param or part, a duplicate id, a window without a wall, bands 1 or 2, and a light.lamp.on that names no node that gives light. Cost: ${COST.gl} for its bitmap, ${COST.scene3dPixel} for its shaded raster, ${COST.scene3dShadow} for its shadow pass, ${COST.tri} per triangle and ${COST.aoPair} per AO vertex-proxy pair (the occlusion is baked in JS before the draw, and counts toward the 2 s ceiling). The props are original procedural geometry (no models, textures or fonts); lab.describeCatalog().props lists each one's params, parts, anchors and triangles.`,
  cost: "expensive",
  gl: true,
  subjectComputed: true,
  params: SCENE3D_PARAMS,
  elements: () => 2,
  raster: scene3dCost,
  checkFramed(p, ctx) {
    // Its own anchor can be neither an exported point nor a mirror of the
    // subject: either can depend on where this layer puts its props (a
    // circle the validator and the renderer would resolve differently).
    // Refused before anything resolves it.
    if (circularAnchor(p.anchor)) return ["anchor: must be a fraction, an anchor such as focus, or { at, d } (a scene3d layer cannot aim at an exported anchor or mirror the subject)"]
    const errors: string[] = []
    const { m, v } = view(p, ctx)
    const c = sceneCounts(m)
    if (c.tris > SCENE3D_LIMITS.tris) errors.push(`nodes: too many triangles: ${c.tris}, at most ${SCENE3D_LIMITS.tris} (fewer or simpler props)`)
    if (c.proxies > SCENE3D_LIMITS.proxies) errors.push(`nodes: too many AO proxies: ${c.proxies}, at most ${SCENE3D_LIMITS.proxies} (fewer props: each declares one or more)`)
    if (aoPairs(c) > SCENE3D_LIMITS.aoPairs) errors.push(`nodes: the AO bake is too large: ${c.verts} vertices x ${c.proxies} proxies, at most ${SCENE3D_LIMITS.aoPairs} pairs (fewer props, or a smaller desk)`)
    if (m.subject < 0 && !m.set.desk && !m.set.wall && !m.set.floor) errors.push("nodes: the scene is empty (no node and no set)")
    const on = ((p.light as Record<string, unknown>).lamp as Record<string, unknown> | null)?.on
    if (typeof on === "string" && !boundLight(m, on)) {
      const lights = lightNodes(m)
      errors.push(`light.lamp.on: "${on}" is not a node that gives light (${lights.length ? `nodes that do: ${lights.join(", ")}` : "add a lamp node"})`)
    }
    for (const e of frameErrors(m, v, ctx.comp.W, ctx.comp.H)) errors.push(e)
    return errors
  },
  warnFramed(p, ctx) {
    if (circularAnchor(p.anchor)) return []
    const { m, v } = view(p, ctx)
    return frameWarnings(m, v, ctx.comp.W, ctx.comp.H)
  },
  anchors(p, ctx) {
    const { m, v } = view(p, ctx)
    return projectAnchors(m, v, ctx.comp.W, ctx.comp.H)
  },
  anchorNames: (p) => anchorNames(sceneModel(p, 0)),
  example: {
    type: "scene3d",
    set: { desk: { w: 1.6, d: 0.7, y: 0.75 }, wall: { z: -0.45 }, window: { x: 0.1, y: 1.4, w: 1, h: 0.9 } },
    nodes: [
      { kind: "turntable", at: [0, 0, 0], yaw: -12, params: { labelArt: "strip" } },
      { kind: "records", at: [0.4, 0, 0.12], yaw: 15, params: { mode: "stack", count: 4 } },
    ],
    light: { bands: 4 },
  },
  render(p, e: Env) {
    const fr = e.frame
    const ctx: LayerContext = { comp: e.c, seed: e.seed, x: e.x }
    const { m, v } = view(p, ctx)
    const L = p.light as Record<string, unknown>
    const key = L.key as Record<string, unknown>
    const amb = L.ambient as Record<string, unknown>
    const lamp = L.lamp as Record<string, unknown> | null
    const set = p.set as Record<string, Record<string, unknown> | null>
    const none = "#000000"
    const setColors = SET_PARTS.map((part) => {
      if (part === "deskTop") return set.desk ? e.color(set.desk.top) : none
      if (part === "deskEdge") return set.desk ? e.color(set.desk.edge) : none
      if (part === "wall") return set.wall ? e.color(set.wall.color) : none
      if (part === "floor") return set.floor ? e.color(set.floor.color) : none
      return set.window ? e.color(set.window.frame) : none
    })
    const nodes = (p.nodes as Record<string, unknown>[]).map((n) => {
      const def = PROP_BY_KIND.get(n.kind as string)!
      const roles = n.roles as Record<string, unknown>
      return def.parts.map((part) => e.color(roles[part.name] ?? part.role))
    })
    const job: Scene3dJob = {
      kind: "scene3d",
      W: e.c.W,
      H: e.c.H,
      w: fr.w,
      h: fr.h,
      seed: e.seed,
      model: m,
      anchorX: e.x(p.anchor),
      colors: { set: setColors, nodes, art: (p.art as unknown[]).map(e.color) },
      light: {
        key: e.color(key.color),
        strength: N(key.strength),
        softness: N(key.softness),
        shadow: N(L.shadow),
        fill: N(L.fill),
        sky: e.color(amb.sky),
        ground: e.color(amb.ground),
        ambient: N(amb.strength),
        lamp: lamp ? lampJob(m, lamp, e.color) : null,
        ao: N(L.ao),
        bands: N(L.bands),
        warmth: N(L.warmth),
        shade: e.color(L.shade),
        tint: e.color(L.tint),
        env: [set.desk ? e.color(set.desk.top) : e.color("ground"), set.wall ? e.color(set.wall.color) : e.color("sky-mid"), e.color(L.outside)],
      },
      opacity: N(p.opacity),
    }
    const svg = embed(e, e.gl(job))
    const s = subjectOnScreen(m, v, e.c.W, e.c.H)
    return s ? { svg, subject: s } : svg
  },
}
