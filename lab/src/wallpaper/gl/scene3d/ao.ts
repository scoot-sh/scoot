// Per-vertex ambient occlusion, baked in JS from analytic occluders: every
// prop declares a few proxies (boxes, spheres) standing in for its mass,
// and each vertex's occlusion is the form factor those proxies subtend over
// its hemisphere (the share of its ambient light they block), summed and
// clamped. A box's form factor is exact: the faces it shows the vertex,
// each clipped to the vertex's horizon, by the polygon form factor (one
// arc-angle term per edge). A sphere's is exact above the horizon and
// eased to zero as it sinks below. Smooth, deterministic and free of the
// noise a screen-space pass would add.
//
// A node never occludes itself (a proxy encloses its own vertices). Prop
// vertices near the surface they stand on also darken (contact), which the
// proxies cannot give: the desk is not a proxy, since a plane under
// everything would darken every side face alike.

import type { Vec3 } from "./mesh.ts"
import type { Proxy } from "./props/types.ts"

/** A proxy in the world, with the node it belongs to and a reach past which it is skipped. */
export interface WorldProxy {
  owner: number
  kind: "box" | "sphere"
  c: Vec3
  /** Box axes (unit) and half extents; a sphere's radius in half[0]. */
  axes: [Vec3, Vec3, Vec3]
  half: Vec3
  /** The bounding radius. */
  r: number
}

/** A prop's local proxy placed by its node's transform (`toWorld` for points, `turn` for directions). */
export function placeProxy(p: Proxy, owner: number, toWorld: (v: Vec3) => Vec3, turn: (v: Vec3) => Vec3, scale: number): WorldProxy {
  if (p.kind === "sphere") return { owner, kind: "sphere", c: toWorld(p.c), axes: [[1, 0, 0], [0, 1, 0], [0, 0, 1]], half: [p.r * scale, 0, 0], r: p.r * scale }
  const half: Vec3 = [p.half[0] * scale, p.half[1] * scale, p.half[2] * scale]
  return { owner, kind: "box", c: toWorld(p.c), axes: [turn(p.axes[0]), turn(p.axes[1]), turn(p.axes[2])], half, r: Math.hypot(...half) }
}

const TWO_PI = Math.PI * 2
// Scratch for one face's polygon before and after clipping (at most 8 points).
const inP = new Float64Array(24)
const outP = new Float64Array(24)

/** Form factor of a polygon (`n` points in `pts`, relative to the vertex) seen from a vertex with normal `nn`, clipped to its hemisphere. */
function polygonFF(n: number, nx: number, ny: number, nz: number): number {
  // Clip to n . v >= 0 (Sutherland-Hodgman against one plane).
  let m = 0
  for (let i = 0; i < n; i++) {
    const j = (i + 1) % n
    const ax = inP[i * 3]!
    const ay = inP[i * 3 + 1]!
    const az = inP[i * 3 + 2]!
    const bx = inP[j * 3]!
    const by = inP[j * 3 + 1]!
    const bz = inP[j * 3 + 2]!
    const da = ax * nx + ay * ny + az * nz
    const db = bx * nx + by * ny + bz * nz
    if (da >= 0) {
      outP[m * 3] = ax
      outP[m * 3 + 1] = ay
      outP[m * 3 + 2] = az
      m++
    }
    if (da >= 0 !== db >= 0) {
      const t = da / (da - db)
      outP[m * 3] = ax + (bx - ax) * t
      outP[m * 3 + 1] = ay + (by - ay) * t
      outP[m * 3 + 2] = az + (bz - az) * t
      m++
    }
  }
  if (m < 3) return 0
  let sum = 0
  for (let i = 0; i < m; i++) {
    const j = (i + 1) % m
    let ax = outP[i * 3]!
    let ay = outP[i * 3 + 1]!
    let az = outP[i * 3 + 2]!
    let bx = outP[j * 3]!
    let by = outP[j * 3 + 1]!
    let bz = outP[j * 3 + 2]!
    const la = Math.sqrt(ax * ax + ay * ay + az * az)
    const lb = Math.sqrt(bx * bx + by * by + bz * bz)
    if (la < 1e-9 || lb < 1e-9) continue
    ax /= la
    ay /= la
    az /= la
    bx /= lb
    by /= lb
    bz /= lb
    const cx = ay * bz - az * by
    const cy = az * bx - ax * bz
    const cz = ax * by - ay * bx
    const lc = Math.sqrt(cx * cx + cy * cy + cz * cz)
    if (lc < 1e-12) continue
    const angle = Math.acos(Math.min(1, Math.max(-1, ax * bx + ay * by + az * bz)))
    sum += (angle * (cx * nx + cy * ny + cz * nz)) / lc
  }
  return Math.abs(sum) / TWO_PI
}

const CORNERS = [-1, -1, 1, -1, 1, 1, -1, 1]
// Scratch for the point and normal in a box's frame, and one corner.
const lp = new Float64Array(3)
const ln = new Float64Array(3)
const q = new Float64Array(3)

/** Form factor of a box proxy from a point with a normal (0 from inside it). Allocation-free: the bake calls it per vertex and proxy. */
export function boxFF(b: WorldProxy, px: number, py: number, pz: number, nx: number, ny: number, nz: number): number {
  const dx = px - b.c[0]
  const dy = py - b.c[1]
  const dz = pz - b.c[2]
  const [a0, a1, a2] = b.axes
  lp[0] = dx * a0[0] + dy * a0[1] + dz * a0[2]
  lp[1] = dx * a1[0] + dy * a1[1] + dz * a1[2]
  lp[2] = dx * a2[0] + dy * a2[1] + dz * a2[2]
  ln[0] = nx * a0[0] + ny * a0[1] + nz * a0[2]
  ln[1] = nx * a1[0] + ny * a1[1] + nz * a1[2]
  ln[2] = nx * a2[0] + ny * a2[1] + nz * a2[2]
  const h = b.half
  if (Math.abs(lp[0]!) <= h[0] && Math.abs(lp[1]!) <= h[1] && Math.abs(lp[2]!) <= h[2]) return 0
  let sum = 0
  for (let k = 0; k < 3; k++) {
    for (let s = -1; s <= 1; s += 2) {
      // Only the faces the point is in front of show.
      if (s * lp[k]! <= h[k]!) continue
      const u = (k + 1) % 3
      const v = (k + 2) % 3
      for (let i = 0; i < 4; i++) {
        q[k] = s * h[k]!
        q[u] = CORNERS[i * 2]! * h[u]!
        q[v] = CORNERS[i * 2 + 1]! * h[v]!
        inP[i * 3] = q[0]! - lp[0]!
        inP[i * 3 + 1] = q[1]! - lp[1]!
        inP[i * 3 + 2] = q[2]! - lp[2]!
      }
      sum += polygonFF(4, ln[0]!, ln[1]!, ln[2]!)
    }
  }
  return sum
}

/** Form factor of a sphere proxy: exact while it is wholly above the horizon, eased to zero as it sinks below. */
export function sphereFF(b: WorldProxy, px: number, py: number, pz: number, nx: number, ny: number, nz: number): number {
  const dx = b.c[0] - px
  const dy = b.c[1] - py
  const dz = b.c[2] - pz
  const d = Math.sqrt(dx * dx + dy * dy + dz * dz)
  const r = b.half[0]
  if (d <= r) return 0
  const sa = r / d
  const cos = (dx * nx + dy * ny + dz * nz) / d
  if (cos >= sa) return cos * sa * sa
  if (cos <= -sa) return 0
  const t = (cos + sa) / (2 * sa)
  return sa * sa * sa * t * t * (3 - 2 * t)
}

/**
 * Occlusion per vertex (1 open, toward 0 occluded) from the proxies, into
 * `out`. `owner[i]` is the node a vertex belongs to (-1 for the set): its
 * own proxies are skipped. `support[i]` is the height of what a prop vertex
 * stands on (NaN for none), for the contact term.
 */
export function bakeAo(positions: Float32Array, normals: Float32Array, owner: Int16Array, support: Float32Array, proxies: readonly WorldProxy[], out: Float32Array) {
  const n = owner.length
  for (let i = 0; i < n; i++) {
    const px = positions[i * 3]!
    const py = positions[i * 3 + 1]!
    const pz = positions[i * 3 + 2]!
    const nx = normals[i * 3]!
    const ny = normals[i * 3 + 1]!
    const nz = normals[i * 3 + 2]!
    let occ = 0
    for (let k = 0; k < proxies.length; k++) {
      const b = proxies[k]!
      if (b.owner === owner[i]) continue
      const dx = b.c[0] - px
      const dy = b.c[1] - py
      const dz = b.c[2] - pz
      // Wholly below the vertex's horizon: nothing.
      if (dx * nx + dy * ny + dz * nz < -b.r) continue
      const d = Math.sqrt(dx * dx + dy * dy + dz * dz)
      // Past 4 radii a proxy subtends at most about 6% of the hemisphere; it eases out from 2.5.
      if (d > 4 * b.r) continue
      const ff = b.kind === "box" ? boxFF(b, px, py, pz, nx, ny, nz) : sphereFF(b, px, py, pz, nx, ny, nz)
      occ += d < 2.5 * b.r ? ff : ff * (1 - smooth((d - 2.5 * b.r) / (1.5 * b.r)))
    }
    let open = 1 - Math.min(1, occ)
    const s = support[i]!
    if (s === s) {
      // Contact: within 3 cm of the surface it stands on, down to 0.55.
      const hgt = py - s
      open *= 0.55 + 0.45 * smooth(hgt / 0.03)
    }
    out[i] = open
  }
}

const smooth = (t: number) => {
  const x = Math.min(1, Math.max(0, t))
  return x * x * (3 - 2 * x)
}
