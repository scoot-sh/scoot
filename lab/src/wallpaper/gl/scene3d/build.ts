// Assemble a scene3d job's geometry: the set and every node's prop, placed
// in the world, merged into one set of vertex buffers (one draw for the
// color pass, one for the shadow pass), with colors, surface codes and the
// baked AO as attributes. Pure and DOM-free, so Node can build, time and
// hash it; draw.ts hands the arrays to three.js.

import { bakeAo, placeProxy, type WorldProxy } from "./ao.ts"
import { MeshBuilder, SURF, type PropMesh, type Vec3 } from "./mesh.ts"
import { buildProp, propCounts } from "./props/index.ts"
import { buildSet } from "./set.ts"
import type { Scene3dJob } from "./job.ts"
import { nodeDef, nodeLayout, subjectPoint, toWorld, type ModelNode, type SceneModel } from "./view.ts"

export const MATERIALS = { lit: 0, toon: 1, flat: 2, emissive: 3 } as const

export interface SceneBuffers {
  position: Float32Array
  normal: Float32Array
  uv: Float32Array
  color: Float32Array
  color2: Float32Array
  /** Per vertex: surface code (code * 8 + variant), material, pattern seed, wood grain. */
  info: Float32Array
  ao: Float32Array
  index: Uint32Array
  /** The world proxies the AO was baked from. */
  proxies: WorldProxy[]
}

const rgb = (hex: string): Vec3 => {
  const n = parseInt(hex.slice(1), 16)
  return [((n >> 16) & 255) / 255, ((n >> 8) & 255) / 255, (n & 255) / 255]
}

/** The last few models' counts: one validation asks twice (the raster cost and the caps), the lab on every edit. */
const COUNTS = new Map<string, { verts: number; tris: number; proxies: number }>()

/** Exact vertex and triangle counts of the set and every node (the validator's caps and cost). Memoized on the geometry. */
export function sceneCounts(m: SceneModel): { verts: number; tris: number; proxies: number } {
  // Everything the counts read: the set, every node (the subject's place centers the wall's fine grid).
  const key = JSON.stringify([m.set, m.nodes, m.subject])
  const hit = COUNTS.get(key)
  if (hit) return { ...hit }
  const c = countScene(m)
  if (COUNTS.size >= 16) COUNTS.delete(COUNTS.keys().next().value as string)
  COUNTS.set(key, c)
  return { ...c }
}

function countScene(m: SceneModel): { verts: number; tris: number; proxies: number } {
  const b = new MeshBuilder(true)
  buildSet(m.set, b, setFocusX(m))
  let verts = b.verts
  let tris = b.tris
  let proxies = 0
  for (const n of m.nodes) {
    const def = nodeDef(n)
    const l = nodeLayout(n)
    const c = propCounts(def, n.params, l)
    verts += c.verts
    tris += c.tris
    proxies += def.proxies(n.params, l).length
  }
  return { verts, tris, proxies }
}

const setFocusX = (m: SceneModel) => (m.nodes.length ? subjectPoint(m)[0] : 0)

/** A node's proxies in the world. */
export function worldProxies(m: SceneModel): WorldProxy[] {
  const out: WorldProxy[] = []
  m.nodes.forEach((n, i) => {
    const def = nodeDef(n)
    const turn = (v: Vec3) => toWorld({ ...n, at: [0, 0, 0], scale: 1 }, v)
    for (const p of def.proxies(n.params, nodeLayout(n))) out.push(placeProxy(p, i, (v) => toWorld(n, v), turn, n.scale))
  })
  return out
}

/**
 * Build the job's geometry into merged world-space buffers, AO baked
 * (unless `ao` is false: the G-buffer's ID draw reads only the positions,
 * and its AO stays 0).
 */
export function buildScene(job: Scene3dJob, ao = true): SceneBuffers {
  const m = job.model
  const parts: { mesh: PropMesh; node: ModelNode | null; index: number; colors: Vec3[]; color2: (part: number) => number; glows: (part: number) => boolean; grain: number }[] = []
  const sb = new MeshBuilder()
  buildSet(m.set, sb, setFocusX(m))
  parts.push({ mesh: sb.finish(), node: null, index: -1, colors: job.colors.set.map(rgb), color2: (p) => p, glows: () => false, grain: m.set.desk?.grain ?? 0 })
  m.nodes.forEach((n, i) => {
    const def = nodeDef(n)
    const second = def.second ?? {}
    const names = def.parts.map((p) => p.name)
    const glowing = names.map((name) => def.emissive?.includes(name) ?? false)
    parts.push({
      mesh: buildProp(def, n.params, nodeLayout(n)),
      node: n,
      index: i,
      colors: (job.colors.nodes[i] ?? []).map(rgb),
      color2: (p) => {
        const s = second[names[p] ?? ""]
        return s === undefined ? p : names.indexOf(s)
      },
      glows: (p) => glowing[p] ?? false,
      grain: 0.6,
    })
  })
  let verts = 0
  let tris = 0
  for (const p of parts) {
    verts += p.mesh.parts.length
    tris += p.mesh.indices.length
  }
  const out: SceneBuffers = {
    position: new Float32Array(verts * 3),
    normal: new Float32Array(verts * 3),
    uv: new Float32Array(verts * 2),
    color: new Float32Array(verts * 3),
    color2: new Float32Array(verts * 3),
    info: new Float32Array(verts * 4),
    ao: new Float32Array(verts),
    index: new Uint32Array(tris),
    proxies: worldProxies(m),
  }
  const owner = new Int16Array(verts)
  const support = new Float32Array(verts)
  let v0 = 0
  let i0 = 0
  for (const p of parts) {
    const { mesh, node } = p
    const n = mesh.parts.length
    const mat = node ? MATERIALS[node.material] : MATERIALS.lit
    const a = node ? (node.yaw * Math.PI) / 180 : 0
    const c = Math.cos(a)
    const s = Math.sin(a)
    const k = node ? node.scale : 1
    for (let j = 0; j < n; j++) {
      const v = v0 + j
      const lx = mesh.positions[j * 3]!
      const ly = mesh.positions[j * 3 + 1]!
      const lz = mesh.positions[j * 3 + 2]!
      const nx = mesh.normals[j * 3]!
      const ny = mesh.normals[j * 3 + 1]!
      const nz = mesh.normals[j * 3 + 2]!
      if (node) {
        out.position[v * 3] = node.at[0] + (c * lx + s * lz) * k
        out.position[v * 3 + 1] = node.at[1] + ly * k
        out.position[v * 3 + 2] = node.at[2] + (-s * lx + c * lz) * k
        out.normal[v * 3] = c * nx + s * nz
        out.normal[v * 3 + 1] = ny
        out.normal[v * 3 + 2] = -s * nx + c * nz
      } else {
        out.position[v * 3] = lx
        out.position[v * 3 + 1] = ly
        out.position[v * 3 + 2] = lz
        out.normal[v * 3] = nx
        out.normal[v * 3 + 1] = ny
        out.normal[v * 3 + 2] = nz
      }
      const surf = mesh.surfs[j]!
      const code = surf >> 3
      let u = mesh.uvs[j * 2]!
      let w = mesh.uvs[j * 2 + 1]!
      // A disc's pattern (grooves, label) reads its offset from the axis in
      // world meters: turn it with the node and scale it.
      if (node && (code === SURF.vinyl || code === SURF.label)) {
        const tu = (c * u + s * w) * k
        w = (-s * u + c * w) * k
        u = tu
      }
      out.uv[v * 2] = u
      out.uv[v * 2 + 1] = w
      const part = mesh.parts[j]!
      const col = p.colors[part] ?? [1, 0, 1]
      const col2 = p.colors[p.color2(part)] ?? col
      out.color.set(col, v * 3)
      out.color2.set(col2, v * 3)
      out.info[v * 4] = surf
      out.info[v * 4 + 1] = p.glows(part) ? MATERIALS.emissive : mat
      out.info[v * 4 + 2] = mesh.seeds[j]!
      out.info[v * 4 + 3] = p.grain
      owner[v] = p.index
      support[v] = node ? node.at[1] : NaN
    }
    for (let j = 0; j < mesh.indices.length; j++) out.index[i0 + j] = mesh.indices[j]! + v0
    v0 += n
    i0 += mesh.indices.length
  }
  if (ao) bakeAo(out.position, out.normal, owner, support, out.proxies, out.ao)
  return out
}
