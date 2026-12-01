// The scene3d layer's model and camera, pure: where every node stands in
// the world, the camera (perspective or ortho) trucked sideways so the
// subject lands on its anchor, the projection of any point to design px,
// the anchors the layer exports to other layers, the frame checks (no prop
// in the bar band or behind the camera) and the key light's direction.
//
// The validator, the SVG renderer (anchors, the subject's place) and the
// GL renderer (draw.ts: the same view and projection matrices, as
// uniforms) all call these functions on the same model, so a projected
// anchor and the drawn pixel agree.

import type { Params } from "../../catalog.ts"
import { add, cross, dot, norm, scale, sub, type Vec3 } from "./mesh.ts"
import { PROP_BY_KIND, propLayout, type PropDef } from "./props/index.ts"
import type { Bounds } from "./props/types.ts"
import type { DeskSet, SetGeometry, WindowSet } from "./set.ts"
import { nodeIds, SCENE3D_LIMITS } from "./layer.ts"

export type Camera = { kind: "perspective"; fov: number; eye: Vec3; look: Vec3 } | { kind: "ortho"; azimuth: number; elevation: number; zoom: number; look: Vec3 }

export interface ModelNode {
  kind: string
  /** The name its anchors export under. */
  id: string
  /** World position of its origin, meters (the desk's height added). */
  at: Vec3
  /** Degrees. */
  yaw: number
  scale: number
  seed: number
  vary: number
  material: "lit" | "toon" | "flat" | "emissive"
  params: Params
}

/** Everything about the scene that is geometry (no colors): what the validator checks and the renderer draws. */
export interface SceneModel {
  camera: Camera
  set: SetGeometry
  nodes: ModelNode[]
  /** The node the camera's anchor aims at, or -1 (no nodes). */
  subject: number
  key: { from: "window" | "angle"; azimuth: number; elevation: number }
}

const DEG = Math.PI / 180

/** A normalized scene3d layer's model; `layerSeed` seeds nodes without their own seed. */
export function sceneModel(p: Params, layerSeed: number): SceneModel {
  const set = p.set as Record<string, Record<string, unknown> | null>
  const desk = set.desk ? (set.desk as unknown as DeskSet) : null
  const win = set.window as Record<string, unknown> | null
  const geometry: SetGeometry = {
    desk,
    wall: set.wall ? { z: set.wall.z as number } : null,
    floor: !!set.floor,
    window: win ? ({ ...(win as object), mullions: [...(win.mullions as number[])] } as unknown as WindowSet) : null,
  }
  const support = desk ? desk.y : 0
  const raw = p.nodes as Record<string, unknown>[]
  const ids = nodeIds(raw)
  const nodes: ModelNode[] = raw.map((n, i) => {
    const kind = n.kind as string
    const id = ids[i]!
    const at = n.at as Vec3
    return {
      kind,
      id,
      at: [at[0], at[1] + support, at[2]],
      yaw: n.yaw as number,
      scale: n.scale as number,
      seed: typeof n.seed === "number" ? n.seed : (layerSeed + 101 * (i + 1)) >>> 0,
      vary: n.vary as number,
      material: n.material as ModelNode["material"],
      params: n.params as Params,
    }
  })
  const flagged = raw.findIndex((n) => n.subject === true)
  const light = p.light as Record<string, Record<string, unknown>>
  return {
    camera: p.camera as unknown as Camera,
    set: geometry,
    nodes,
    subject: flagged >= 0 ? flagged : nodes.length ? 0 : -1,
    key: { from: light.key!.from as "window" | "angle", azimuth: light.key!.azimuth as number, elevation: light.key!.elevation as number },
  }
}

// --- nodes in the world ---------------------------------------------------------------

export const nodeDef = (n: ModelNode): PropDef => PROP_BY_KIND.get(n.kind)!
export const nodeLayout = (n: ModelNode) => propLayout(nodeDef(n), n.params, n.seed, n.vary)

/** A node's local point in the world: scaled, turned by its yaw, placed. */
export function toWorld(n: ModelNode, p: Vec3): Vec3 {
  const a = n.yaw * DEG
  const c = Math.cos(a)
  const s = Math.sin(a)
  const x = p[0] * n.scale
  const y = p[1] * n.scale
  const z = p[2] * n.scale
  return [n.at[0] + c * x + s * z, n.at[1] + y, n.at[2] - s * x + c * z]
}

/** The eight corners of a node's bounds, in the world. */
export function nodeCorners(n: ModelNode, layout = nodeLayout(n)): Vec3[] {
  const b = nodeDef(n).bounds(n.params, layout)
  const out: Vec3[] = []
  for (const x of [b.min[0], b.max[0]]) for (const y of [b.min[1], b.max[1]]) for (const z of [b.min[2], b.max[2]]) out.push(toWorld(n, [x, y, z]))
  return out
}

/** A node's named points (center included), in the world. */
export function nodeAnchors(n: ModelNode, layout = nodeLayout(n)): Record<string, Vec3> {
  const a = nodeDef(n).anchors(n.params, layout)
  return Object.fromEntries(Object.entries(a).map(([k, v]) => [k, toWorld(n, v)]))
}

/** The world box around every node (null with none). */
export function propsBounds(m: SceneModel): Bounds | null {
  if (!m.nodes.length) return null
  const min: Vec3 = [Infinity, Infinity, Infinity]
  const max: Vec3 = [-Infinity, -Infinity, -Infinity]
  for (const n of m.nodes)
    for (const c of nodeCorners(n))
      for (let k = 0; k < 3; k++) {
        min[k] = Math.min(min[k]!, c[k]!)
        max[k] = Math.max(max[k]!, c[k]!)
      }
  return { min, max }
}

/** Where the camera aims and the key light points: the subject's center, else the desk's, else the look point. */
export function subjectPoint(m: SceneModel): Vec3 {
  if (m.subject >= 0) return nodeAnchors(m.nodes[m.subject]!).center!
  if (m.set.desk) return [m.set.desk.x, m.set.desk.y, m.set.desk.z]
  return [...m.camera.look]
}

/** The window opening's center in the world (null with none). */
export function windowCenter(m: SceneModel): Vec3 | null {
  const w = m.set.window
  return w && m.set.wall ? [w.x, w.y, m.set.wall.z] : null
}

/**
 * Where window light comes from: the center of the pane nearest the
 * opening's center (a mullion crossing the center would otherwise shade the
 * subject exactly). Ties go to the lowest pane (the longer light), then the
 * leftmost.
 */
export function windowSource(m: SceneModel): Vec3 | null {
  const w = m.set.window
  if (!w || !m.set.wall) return null
  const [cols, rows] = [w.mullions[0] + 1, w.mullions[1] + 1]
  let best: Vec3 = [w.x, w.y, m.set.wall.z]
  let bestD = Infinity
  for (let r = 0; r < rows; r++)
    for (let c = 0; c < cols; c++) {
      const x = w.x - w.w / 2 + ((c + 0.5) * w.w) / cols
      const y = w.y - w.h / 2 + ((r + 0.5) * w.h) / rows
      const d = Math.round(Math.hypot(x - w.x, y - w.y) * 1e6)
      if (d < bestD) {
        bestD = d
        best = [x, y, m.set.wall.z]
      }
    }
  return best
}

/**
 * What the key's shadow lookup answers outside its fitted map: in the
 * wall's shade when the light comes from behind a wall (only the window
 * lets it in), lit otherwise.
 */
export const shadowOutside = (m: SceneModel, L: Vec3) => (m.set.wall && L[2] < 0 ? 0 : 1)

/** The unit direction toward the key light. */
export function keyDirection(m: SceneModel): Vec3 {
  const w = windowSource(m)
  if (m.key.from === "window" && w) {
    const d = sub(w, subjectPoint(m))
    // A window below the subject would light it from underneath: keep the light at least a little above.
    const n = norm(d)
    return n[1] < 0.05 ? norm([n[0], 0.05, n[2]]) : n
  }
  const az = m.key.azimuth * DEG
  const el = m.key.elevation * DEG
  return [Math.sin(az) * Math.cos(el), Math.sin(el), -Math.cos(az) * Math.cos(el)]
}

/**
 * Where the light bound to node `id` sits and points, in the world (null:
 * no such node, or one that gives no light).
 */
export function boundLight(m: SceneModel, id: string): { at: Vec3; dir: Vec3 } | null {
  const n = m.nodes.find((x) => x.id === id)
  if (!n) return null
  const def = nodeDef(n)
  if (!def.light) return null
  const l = def.light(n.params, nodeLayout(n))
  return { at: toWorld(n, l.at), dir: norm(toWorld({ ...n, at: [0, 0, 0], scale: 1 }, l.dir)) }
}

/** The ids of a model's nodes that give light. */
export const lightNodes = (m: SceneModel) => m.nodes.filter((n) => nodeDef(n).light).map((n) => n.id)

// --- the camera ----------------------------------------------------------------------

export interface View {
  /** Column-major 4x4: world to camera, and camera to clip. */
  view: Float64Array
  proj: Float64Array
  /** The camera's position (perspective) or a point far back along its view (ortho). */
  eye: Vec3
  /** Unit direction it looks along. */
  dir: Vec3
  ortho: boolean
  near: number
  far: number
}

export const NEAR = 0.02
export const FAR = 60
const ORTHO_BACK = 20

function basis(dir: Vec3): { r: Vec3; u: Vec3 } {
  const up: Vec3 = Math.abs(dir[1]) > 0.999 ? [0, 0, -1] : [0, 1, 0]
  const r = norm(cross(dir, up))
  return { r, u: cross(r, dir) }
}

function lookAt(eye: Vec3, dir: Vec3): Float64Array {
  const { r, u } = basis(dir)
  const m = new Float64Array(16)
  // Rows r, u, -dir; column-major storage.
  m[0] = r[0]
  m[4] = r[1]
  m[8] = r[2]
  m[1] = u[0]
  m[5] = u[1]
  m[9] = u[2]
  m[2] = -dir[0]
  m[6] = -dir[1]
  m[10] = -dir[2]
  m[12] = -dot(r, eye)
  m[13] = -dot(u, eye)
  m[14] = dot(dir, eye)
  m[15] = 1
  return m
}

function perspective(fovDeg: number, aspect: number, near: number, far: number): Float64Array {
  const f = 1 / Math.tan((fovDeg * DEG) / 2)
  const m = new Float64Array(16)
  m[0] = f / aspect
  m[5] = f
  m[10] = (far + near) / (near - far)
  m[11] = -1
  m[14] = (2 * far * near) / (near - far)
  return m
}

function orthographic(halfW: number, halfH: number, near: number, far: number): Float64Array {
  const m = new Float64Array(16)
  m[0] = 1 / halfW
  m[5] = 1 / halfH
  m[10] = -2 / (far - near)
  m[14] = -(far + near) / (far - near)
  m[15] = 1
  return m
}

/** Clip coordinates of a world point. */
export function clip(v: View, p: Vec3): [number, number, number, number] {
  const m = v.view
  const x = m[0]! * p[0] + m[4]! * p[1] + m[8]! * p[2] + m[12]!
  const y = m[1]! * p[0] + m[5]! * p[1] + m[9]! * p[2] + m[13]!
  const z = m[2]! * p[0] + m[6]! * p[1] + m[10]! * p[2] + m[14]!
  const q = v.proj
  return [q[0]! * x + q[4]! * y + q[8]! * z + q[12]!, q[1]! * x + q[5]! * y + q[9]! * z + q[13]!, q[2]! * x + q[6]! * y + q[10]! * z + q[14]!, q[3]! * x + q[7]! * y + q[11]! * z + q[15]!]
}

/**
 * The view for a model at `aspect` (width over height), trucked along the
 * camera's right so the subject's center lands at `anchorNdc` (-1 the left
 * edge, 1 the right; null: no truck). A subject behind a perspective
 * camera is not trucked (the frame check refuses it).
 */
export function solveView(m: SceneModel, aspect: number, anchorNdc: number | null): View {
  const c = m.camera
  let eye: Vec3
  let dir: Vec3
  let halfH = 0
  if (c.kind === "perspective") {
    eye = [...c.eye]
    dir = norm(sub(c.look, c.eye))
  } else {
    const az = c.azimuth * DEG
    const el = c.elevation * DEG
    const back: Vec3 = [Math.sin(az) * Math.cos(el), Math.sin(el), Math.cos(az) * Math.cos(el)]
    dir = scale(back, -1)
    eye = add(c.look, scale(back, ORTHO_BACK))
    halfH = 0.75 / c.zoom
  }
  if (anchorNdc !== null && m.subject >= 0) {
    const { r } = basis(dir)
    const s = sub(subjectPoint(m), eye)
    const xc = dot(r, s)
    const zc = dot(dir, s)
    let shift = 0
    if (c.kind === "perspective") {
      if (zc > NEAR) shift = xc - anchorNdc * zc * Math.tan((c.fov * DEG) / 2) * aspect
    } else shift = xc - anchorNdc * halfH * aspect
    eye = add(eye, scale(r, shift))
  }
  const proj = c.kind === "perspective" ? perspective(c.fov, aspect, NEAR, FAR) : orthographic(halfH * aspect, halfH, 0.1, ORTHO_BACK + FAR)
  return { view: lookAt(eye, dir), proj, eye, dir, ortho: c.kind === "ortho", near: c.kind === "perspective" ? NEAR : 0.1, far: c.kind === "perspective" ? FAR : ORTHO_BACK + FAR }
}

/** A world point in design px (x right, y down), or null when it is behind the camera. */
export function toScreen(v: View, p: Vec3, W: number, H: number): [number, number] | null {
  if (dot(v.dir, sub(p, v.eye)) <= v.near) return null
  const [x, y, , w] = clip(v, p)
  return [((x / w + 1) / 2) * W, ((1 - y / w) / 2) * H]
}

// --- what the layer exports and refuses ----------------------------------------------

/** The window's exported points: its center, and the top-left and bottom-right of the box its opening projects to. */
export const WINDOW_ANCHORS = ["set:window", "set:window.tl", "set:window.br"] as const

/** The anchor names a model exports (prop:<id>, prop:<id>.<name>, set:window, set:window.tl, set:window.br). */
export function anchorNames(m: SceneModel): string[] {
  const out: string[] = []
  for (const n of m.nodes) {
    out.push(`prop:${n.id}`)
    for (const a of nodeDef(n).anchorNames) out.push(`prop:${n.id}.${a}`)
  }
  if (windowCenter(m)) out.push(...WINDOW_ANCHORS)
  return out
}

/** Every exported anchor in design px (a point behind the camera lands at the canvas's center; the validator refuses props behind it). */
export function projectAnchors(m: SceneModel, v: View, W: number, H: number): Record<string, [number, number]> {
  const out: Record<string, [number, number]> = {}
  const put = (name: string, p: Vec3) => {
    out[name] = toScreen(v, p, W, H) ?? [W / 2, H / 2]
  }
  for (const n of m.nodes) {
    const a = nodeAnchors(n)
    put(`prop:${n.id}`, a.center!)
    for (const k of nodeDef(n).anchorNames) put(`prop:${n.id}.${k}`, a[k]!)
  }
  const w = windowCenter(m)
  if (w) {
    put("set:window", w)
    // The opening's screen box: what a layer clipped to the glass (rain) spans. A corner behind the camera counts as the center.
    const win = m.set.window!
    let [x0, y0, x1, y1] = [Infinity, Infinity, -Infinity, -Infinity]
    for (const dx of [-0.5, 0.5])
      for (const dy of [-0.5, 0.5]) {
        const s = toScreen(v, [win.x + dx * win.w, win.y + dy * win.h, w[2]], W, H) ?? out["set:window"]!
        x0 = Math.min(x0, s[0])
        y0 = Math.min(y0, s[1])
        x1 = Math.max(x1, s[0])
        y1 = Math.max(y1, s[1])
      }
    out["set:window.tl"] = [x0, y0]
    out["set:window.br"] = [x1, y1]
  }
  return out
}

/** The subject's center and the half-width of its projected bounds, design px (null: none, or behind the camera). */
export function subjectOnScreen(m: SceneModel, v: View, W: number, H: number): { x: number; y: number; half: number } | null {
  if (m.subject < 0) return null
  const n = m.nodes[m.subject]!
  const c = toScreen(v, nodeAnchors(n).center!, W, H)
  if (!c) return null
  let x0 = Infinity
  let x1 = -Infinity
  for (const p of nodeCorners(n)) {
    const s = toScreen(v, p, W, H)
    if (!s) return null
    x0 = Math.min(x0, s[0])
    x1 = Math.max(x1, s[0])
  }
  return { x: c[0], y: c[1], half: (x1 - x0) / 2 }
}

/** Props whose projected bounds leave the canvas on the left or right (a warning: the subject third can still read, but a prop is cut). */
export function frameWarnings(m: SceneModel, v: View, W: number, H: number): string[] {
  const out: string[] = []
  m.nodes.forEach((n, i) => {
    let x0 = Infinity
    let x1 = -Infinity
    for (const p of nodeCorners(n)) {
      const s = toScreen(v, p, W, H)
      if (!s) return
      x0 = Math.min(x0, s[0])
      x1 = Math.max(x1, s[0])
    }
    const side = x0 < 0 && x1 > W ? "both edges" : x0 < 0 ? "the left edge" : x1 > W ? "the right edge" : null
    if (side) out.push(`nodes[${i}] (${n.id}): runs off ${side} by ${Math.round(Math.max(-x0, x1 - W))} px`)
  })
  return out
}

/** Why a model's framing is refused: a prop behind the camera or reaching into the bar band (the top SCENE3D_LIMITS.band of the canvas). */
export function frameErrors(m: SceneModel, v: View, W: number, H: number): string[] {
  const errors: string[] = []
  const band = SCENE3D_LIMITS.band * H
  m.nodes.forEach((n, i) => {
    let top = Infinity
    for (const p of nodeCorners(n)) {
      const s = toScreen(v, p, W, H)
      if (!s) {
        errors.push(`nodes[${i}] (${n.id}): part of it is behind the camera; move it or the camera`)
        return
      }
      top = Math.min(top, s[1])
    }
    if (top < band) errors.push(`nodes[${i}] (${n.id}): reaches the bar band (its top lands ${Math.round(top)} px down a ${Math.round(H)} px canvas; the top ${Math.round(SCENE3D_LIMITS.band * 100)}% stays plain): lower it, or raise or tilt the camera`)
  })
  return errors
}
