// The scene3d layer's params: the camera, the set (desk, wall, floor,
// window), the light and the nodes (props from the registry), as field
// tables (fields.ts). Each is a catalog param of kind "object" whose check
// normalizes it (defaults filled, path-scoped errors, never a throw) and
// whose schema is generated from the same table. Caps that span params
// (triangles, AO proxies, the bar band) are checked by the primitive
// (prim.ts) once every param is normalized.

import type { ParamDef } from "../../catalog.ts"
import { PROP_BY_KIND, PROP_KINDS, PROPS, type PropDef } from "./props/index.ts"
import { checkField, checkObject, defaults, isPlain, objectProperties, type Err, type Field, type Fields } from "./fields.ts"

/** The layer's caps, beside the scene-wide ones (LIMITS). */
export const SCENE3D_LIMITS = {
  nodes: 24,
  /** Triangles across the props and the set. */
  tris: 200_000,
  /** AO occluder proxies across the props. */
  proxies: 60,
  /** Vertices times proxies: the JS AO bake's work, which counts toward the 2 s ceiling (also priced: COST.aoPair). */
  aoPairs: 1_000_000,
  /** The top share of the canvas no prop may reach (the bar band). */
  band: 0.07,
} as const

const num = (min: number, max: number, d: number, help: string): Field => ({ kind: "number", min, max, default: d, help })
const vec3 = (min: number, max: number, d: [number, number, number], help: string): Field => ({ kind: "vec3", min, max, default: d, help })

export const PERSPECTIVE: Fields = {
  fov: num(10, 90, 30, "vertical field of view, degrees"),
  eye: vec3(-20, 20, [0, 1.02, 1.5], "the camera's position, meters (y up; the wall is behind, toward -z)"),
  look: vec3(-20, 20, [0, 0.82, 0], "the point it looks at, meters"),
}
export const ORTHO: Fields = {
  azimuth: num(-180, 180, 0, "the view's direction around the vertical, degrees (0: from the front, +z)"),
  elevation: num(0, 90, 35, "how far the view looks down, degrees (90: straight down, a flat lay)"),
  zoom: num(0.2, 10, 1, "magnification: the frame is 1.5 / zoom meters tall"),
  look: vec3(-20, 20, [0, 0.8, 0], "the point the view centers on, meters"),
}

export const DESK: Fields = {
  x: num(-5, 5, 0, "center, meters"),
  z: num(-5, 5, 0, "center, meters"),
  w: num(0.3, 5, 1.6, "width (x), meters"),
  d: num(0.2, 2, 0.7, "depth (z), meters"),
  y: num(0.05, 1.5, 0.75, "the top's height, meters"),
  thick: num(0.01, 0.1, 0.035, "the top's thickness"),
  top: { kind: "color", default: "near", help: "the top's color" },
  edge: { kind: "color", default: { mix: ["near", "ink"], t: 0.4 }, help: "the edges' and legs' color" },
  grain: num(0, 1, 0.5, "wood grain on the top and edges (0: none)"),
  legs: { kind: "bool", default: true, help: "four legs down to the floor" },
}
export const WALL: Fields = {
  z: num(-6, -0.05, -0.45, "where the wall stands, meters (behind the scene: negative)"),
  color: { kind: "color", default: "bg", help: "the wall's color" },
}
export const FLOOR: Fields = {
  color: { kind: "color", default: "ground", help: "the floor's color" },
}
export const WINDOW: Fields = {
  x: num(-5, 5, 0, "the opening's center, meters"),
  y: num(0.1, 4, 1.45, "the opening's center height, meters"),
  w: num(0.2, 4, 1, "the opening's width, meters"),
  h: num(0.2, 3, 1, "the opening's height, meters"),
  mullions: { kind: "ints2", min: 0, max: 6, default: [1, 1], help: "[vertical, horizontal] mullion bars across the glass" },
  frame: { kind: "color", default: "ink", help: "the frame, mullions and sill" },
  sill: { kind: "bool", default: true, help: "a sill under the opening" },
  depth: num(0.02, 0.4, 0.14, "how deep the opening runs into the wall (its reveal)"),
  glass: { kind: "enum", options: ["clear"], default: "clear", help: "clear: nothing drawn, so the layers drawn before this one show through (the scene's own sky)" },
}
export const SET: Fields = {
  desk: { kind: "object", fields: DESK, nullable: true, help: "a desk; null for none" },
  wall: { kind: "object", fields: WALL, nullable: true, help: "a back wall; null for none (the layers before show behind the props)" },
  floor: { kind: "object", fields: FLOOR, nullable: true, help: "a floor at height 0; null for none" },
  window: { kind: "object", fields: WINDOW, nullable: true, help: "a window in the wall (needs a wall); null for none" },
}

export const KEY: Fields = {
  from: { kind: "enum", options: ["window", "angle"], default: "window", help: "window: from the center of the pane nearest the window's center toward the subject, so a mullion never shades it (from azimuth and elevation when the set has no window); angle: from azimuth and elevation" },
  azimuth: num(-180, 180, 150, "angle: the light's direction around the vertical, degrees (0: from behind the scene, backlit, which a wall blocks; 180: from the camera's side). The default comes from the front right, so with no window the key lights the props"),
  elevation: num(2, 90, 30, "angle: the light's height, degrees"),
  color: { kind: "color", default: "glow", help: "the key light's tint" },
  strength: num(0, 2, 1, "the key light's strength"),
  softness: num(0, 1, 0.5, "how soft its shadow's edge is"),
}
export const AMBIENT: Fields = {
  sky: { kind: "color", default: "sky-mid", help: "ambient light from above" },
  ground: { kind: "color", default: "ground", help: "ambient light from below" },
  strength: num(0, 1.5, 0.5, "ambient strength"),
}
export const LAMP: Fields = {
  at: vec3(-20, 20, [0.5, 1.1, 0], "the bulb, world meters (not above the desk)"),
  color: { kind: "color", default: "glow", help: "the lamp's light" },
  strength: num(0, 3, 1, "its strength at 30 cm"),
  reach: num(0.1, 5, 1.2, "where its light falls to nothing, meters"),
  on: { kind: "id", help: "the id of a node that gives light (a lamp): the light sits at its bulb and points along its shade, and `at` is ignored" },
  cone: num(0, 90, 0, "the light's half-angle around where it points, degrees, with a soft edge (0: every way); a bound lamp's shade points it, otherwise it points straight down"),
}
export const LIGHT: Fields = {
  key: { kind: "object", fields: KEY, nullable: false, help: "the one key light (sun through the window), with a shadow" },
  fill: num(0, 2, 0.6, "soft light from the window's whole opening (no shadow; occlusion darkens it)"),
  ambient: { kind: "object", fields: AMBIENT, nullable: false, help: "hemisphere ambient: sky above, ground below" },
  lamp: { kind: "object", fields: LAMP, nullable: true, help: "a point light (no shadow, smooth falloff to `reach`); null for none" },
  ao: num(0, 1, 0.7, "ambient occlusion strength: contact darkening under and between props"),
  bands: { kind: "int", min: 0, max: 6, default: 0, help: "0: smooth light; 3 to 6: poster steps with a soft 1 px edge (1 and 2 are refused)" },
  warmth: num(0, 1, 0.3, "split-tone: shadows lean toward `shade`, lights toward `tint`"),
  outside: { kind: "color", default: "horizon", help: "the view through the window as light: what the window's fill is tinted by and what metal and vinyl reflect above them" },
  shade: { kind: "color", default: "ground", help: "what shadows lean toward under warmth (ground: the darkest role in a dark look, the strongest ink in a light one)" },
  tint: { kind: "color", default: "glow", help: "what lights lean toward under warmth" },
  shadow: num(0, 1, 0.85, "how dark the key light's shadow is"),
}

/** A node's own fields (beside params and roles, which depend on its kind). */
export const NODE: Fields = {
  id: { kind: "id", help: "the name its anchors export under (prop:<id>, prop:<id>.<anchor>); default: its kind, then kind-2, kind-3" },
  at: vec3(-5, 5, [0, 0, 0], "where it stands: x and z in meters, y above the desk's top (or the floor, with no desk)"),
  yaw: num(-180, 180, 0, "turn about the vertical, degrees (positive: counterclockwise seen from above)"),
  scale: num(0.7, 1.3, 1, "size against its real proportions"),
  seed: { kind: "seed", help: "its own seed (default: the layer's seed plus its place)" },
  vary: num(0, 1, 0.5, "how far its seeded proportions stray from the defaults"),
  subject: { kind: "bool", default: false, help: "the subject: the camera's anchor aims at it (default: the first node)" },
  material: { kind: "enum", options: ["lit", "toon", "flat", "emissive"], default: "lit", help: "lit: the scene's light; toon: lit in 3 steps; flat: its colors unlit, with occlusion; emissive: its colors at full strength, unlit" },
}
const NODE_KEYS = ["kind", ...Object.keys(NODE), "params", "roles"]

const propParams = (def: PropDef): Fields => def.params as Fields
const propRoles = (def: PropDef): Fields => Object.fromEntries(def.parts.map((part) => [part.name, { kind: "color", default: part.role, help: part.help } as Field]))

/**
 * Every node's id: its own, or its kind for the first unnamed node of that
 * kind, then kind-2, kind-3 (counting only the unnamed ones). The model
 * (view.ts) names nodes with this, and the validator refuses a repeat.
 */
export function nodeIds(nodes: readonly Record<string, unknown>[]): string[] {
  const counts = new Map<string, number>()
  return nodes.map((n) => {
    if (typeof n.id === "string") return n.id
    const kind = String(n.kind)
    const k = (counts.get(kind) ?? 0) + 1
    counts.set(kind, k)
    return k === 1 ? kind : `${kind}-${k}`
  })
}

/** Check one node: its kind picks its params and roles. */
function checkNode(v: unknown, path: string, err: Err): Record<string, unknown> | undefined {
  if (!isPlain(v)) return err(path, "must be an object") as undefined
  const def = typeof v.kind === "string" ? PROP_BY_KIND.get(v.kind) : undefined
  if (!def) return err(`${path}.kind`, `must be one of ${PROP_KINDS.join(", ")}`) as undefined
  let ok = true
  const bad: Err = (p, m) => {
    ok = false
    err(p, m)
  }
  for (const k of Object.keys(v)) if (!NODE_KEYS.includes(k)) bad(`${path}.${k.slice(0, 40)}`, `unknown key for a node (allowed: ${NODE_KEYS.join(", ")})`)
  const { kind: _k, params: _p, roles: _r, ...rest } = v
  const own = checkObject(NODE, rest, path, bad)
  const params = checkObject(propParams(def), v.params === undefined ? {} : v.params, `${path}.params`, bad)
  const roles: Record<string, unknown> = {}
  if (v.roles !== undefined) {
    if (!isPlain(v.roles)) bad(`${path}.roles`, "must be an object of part → color")
    else
      for (const [k, c] of Object.entries(v.roles)) {
        if (!def.parts.some((p) => p.name === k)) bad(`${path}.roles.${k.slice(0, 40)}`, `not a part of ${def.kind} (parts: ${def.parts.map((p) => p.name).join(", ")})`)
        else {
          const r = checkField({ kind: "color", default: "ink", help: "" }, c, `${path}.roles.${k}`, bad)
          if (r !== undefined) roles[k] = r
        }
      }
  }
  if (!ok || !own || !params) return undefined
  return { kind: def.kind, ...own, params, roles }
}

function checkCamera(v: unknown, path: string, err: Err): Record<string, unknown> | undefined {
  if (!isPlain(v)) return err(path, 'must be { "kind": "perspective", fov, eye, look } or { "kind": "ortho", azimuth, elevation, zoom, look }') as undefined
  const kind = v.kind === undefined ? "perspective" : v.kind
  if (kind !== "perspective" && kind !== "ortho") return err(`${path}.kind`, "must be perspective or ortho") as undefined
  const { kind: _, ...rest } = v
  const out = checkObject(kind === "ortho" ? ORTHO : PERSPECTIVE, rest, path, err)
  if (!out) return undefined
  if (kind === "perspective") {
    const [e, l] = [out.eye as number[], out.look as number[]]
    if (Math.hypot(e[0]! - l[0]!, e[1]! - l[1]!, e[2]! - l[2]!) < 0.01) return err(`${path}.look`, "must be at least 1 cm from the eye") as undefined
  }
  return { kind, ...out }
}

function checkSet(v: unknown, path: string, err: Err): Record<string, unknown> | undefined {
  const out = checkObject(SET, v, path, err)
  // An omitted piece is none (a nullable object's default).
  if (!out) return undefined
  if (out.window && !out.wall) return err(`${path}.window`, "needs a wall to sit in") as undefined
  return out
}

function checkLight(v: unknown, path: string, err: Err): Record<string, unknown> | undefined {
  const out = checkObject(LIGHT, v, path, err)
  if (!out) return undefined
  if (out.bands === 1 || out.bands === 2) return err(`${path}.bands`, "must be 0 (smooth) or 3 to 6 poster steps") as undefined
  return out
}

function checkNodes(v: unknown, path: string, err: Err): unknown[] | undefined {
  if (!Array.isArray(v)) return err(path, "must be an array of nodes") as undefined
  if (v.length > SCENE3D_LIMITS.nodes) return err(path, `at most ${SCENE3D_LIMITS.nodes} nodes`) as undefined
  const out: unknown[] = []
  let ok = true
  v.forEach((n, i) => {
    const r = checkNode(n, `${path}[${i}]`, (p, m) => {
      ok = false
      err(p, m)
    })
    if (r) out.push(r)
  })
  if (!ok) return undefined
  // Ids name exported anchors: each once, given or implicit (kind, kind-2, ...).
  const nodes = out as Record<string, unknown>[]
  const ids = nodeIds(nodes)
  const first = new Map<string, number>()
  for (const [i, id] of ids.entries()) {
    const j = first.get(id)
    if (j === undefined) {
      first.set(id, i)
      continue
    }
    const how = (k: number) => (typeof nodes[k]!.id === "string" ? "its id" : "by default: its kind, then kind-2, kind-3")
    return err(`${path}[${i}].id`, `"${id}" names both nodes[${j}] (${how(j)}) and this node (${how(i)}): give one of them another id`) as undefined
  }
  return out
}

/** Wrap a checker as a catalog param (kind "object"); its normalized default comes from the same checker. */
function objectParam(help: string, check: (v: unknown, path: string, err: Err) => unknown, def: unknown, schema: () => object): ParamDef {
  return {
    kind: "object",
    help,
    default: def,
    check: (v, err) => check(v, "", err),
    schema,
  }
}

const cameraSchema = () => ({
  anyOf: [
    { type: "object", additionalProperties: false, properties: { kind: { const: "perspective", description: "a perspective camera at eye looking at look (the default kind)" }, ...objectProperties(PERSPECTIVE) } },
    { type: "object", additionalProperties: false, required: ["kind"], properties: { kind: { const: "ortho", description: "an orthographic view from azimuth and elevation (elevation 90: a flat lay), zoom sizing the frame" }, ...objectProperties(ORTHO) } },
  ],
})
const nodeSchema = (def: PropDef) => ({
  type: "object",
  additionalProperties: false,
  required: ["kind"],
  description: def.help,
  properties: {
    kind: { const: def.kind, description: `the prop: ${def.kind}` },
    ...objectProperties(NODE),
    params: { type: "object", additionalProperties: false, description: `the ${def.kind}'s own params`, properties: objectProperties(propParams(def)) },
    roles: { type: "object", additionalProperties: false, description: `colors for the ${def.kind}'s parts: part name to a role or mix`, properties: objectProperties(propRoles(def)) },
  },
})

export const DEFAULT_SET = { desk: defaults(DESK), wall: defaults(WALL), floor: null, window: null }

export const SCENE3D_PARAMS: Record<string, ParamDef> = {
  camera: objectParam(
    'the camera: { "kind": "perspective", fov, eye, look } or { "kind": "ortho", azimuth, elevation, zoom, look }, in meters; it trucks sideways so the subject node\'s center lands on `anchor` in every composition. The rest of the room moves with it, so a prop can run off a side in another composition or on a 16:10 screen: lab.validateWallpaper warns when one leaves the canvas at 1920x1080 or 1280x800',
    checkCamera,
    { kind: "perspective", ...defaults(PERSPECTIVE) },
    cameraSchema,
  ),
  anchor: { kind: "pos", axis: "x", default: "focus", help: "the screen x the subject node's center lands on (the camera trucks sideways to put it there)" },
  set: objectParam("the room: desk, wall, floor and window; each piece listed is built, an omitted one is none (omit `set` for a desk and a wall). The window needs a wall, and its clear glass draws nothing, so the layers before the scene3d layer are the view outside: paint the look's sky and sun first and aim them at \"set:window\"", checkSet, DEFAULT_SET, () => ({ type: "object", additionalProperties: false, properties: objectProperties(SET) })),
  light: objectParam("the light: one key light with a shadow, the window's soft fill, hemisphere ambient, an optional lamp, occlusion, poster bands and split-tone warmth", checkLight, defaults(LIGHT), () => ({ type: "object", additionalProperties: false, properties: objectProperties(LIGHT) })),
  nodes: objectParam(`the props, from the registry (${PROP_KINDS.join(", ")}): kind, at, yaw, scale, seed, vary, subject, material, params and roles; at most ${SCENE3D_LIMITS.nodes}`, checkNodes, [], () => ({ type: "array", maxItems: SCENE3D_LIMITS.nodes, items: { oneOf: PROPS.map(nodeSchema) } })),
  art: { kind: "colors", min: 5, max: 5, default: ["accent", "accent-2", "paper", "ground", "sun"], help: "the cover-art palette (sleeves): five roles" },
  opacity: { kind: "number", min: 0, max: 1, default: 1, help: "opacity" },
}

/** The registry as data for an agent: every prop's params, parts (color slots), anchors and triangles at its defaults. */
export function describeProps(count: (def: PropDef) => number) {
  return PROPS.map((def) => ({
    kind: def.kind,
    help: def.help,
    params: Object.fromEntries(Object.entries(def.params).map(([k, d]) => [k, { ...d }])),
    parts: def.parts.map((p) => ({ ...p })),
    anchors: ["(center)", ...def.anchorNames],
    tris: count(def),
    example: def.example,
  }))
}
