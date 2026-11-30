// The terrain3d layer's geometry, pure and deterministic: a seeded
// heightfield (gradient-noise fbm blended with ridged noise), flattened into
// plains near the camera and carved into a valley that runs toward a point
// on the screen, sampled on a grid that is dense near the camera and sparse
// far away (about even in screen space). draw.ts hands the arrays to
// three.js; nothing here touches the DOM.
//
// Deterministic for a job: the noise is a seeded permutation table, and
// the shaping (pow, exp, tan) runs in the page that draws it, so one
// browser build always makes the same mesh.

import { rng } from "../svg.ts"
import type { TerrainJob } from "./jobs.ts"

/** A seeded 2D gradient noise in about -1..1. */
export function gradientNoise(seed: number): (x: number, y: number) => number {
  const r = rng(seed)
  const perm = new Uint8Array(512)
  const p = Array.from({ length: 256 }, (_, i) => i)
  for (let i = 255; i > 0; i--) {
    const j = Math.floor(r() * (i + 1))
    const t = p[i]!
    p[i] = p[j]!
    p[j] = t
  }
  for (let i = 0; i < 512; i++) perm[i] = p[i & 255]!
  const gx = new Float64Array(256)
  const gy = new Float64Array(256)
  for (let i = 0; i < 256; i++) {
    const a = (i / 256) * Math.PI * 2
    gx[i] = Math.cos(a)
    gy[i] = Math.sin(a)
  }
  // Called a few million times per terrain: no closures or allocation inside.
  return (x, y) => {
    const fx = Math.floor(x)
    const fy = Math.floor(y)
    const X = fx & 255
    const Y = fy & 255
    const xf = x - fx
    const yf = y - fy
    const u = xf * xf * xf * (xf * (xf * 6 - 15) + 10)
    const v = yf * yf * yf * (yf * (yf * 6 - 15) + 10)
    const p0 = perm[X]!
    const p1 = perm[X + 1]!
    const h00 = perm[p0 + Y]!
    const h10 = perm[p1 + Y]!
    const h01 = perm[p0 + Y + 1]!
    const h11 = perm[p1 + Y + 1]!
    const g00 = gx[h00]! * xf + gy[h00]! * yf
    const g10 = gx[h10]! * (xf - 1) + gy[h10]! * yf
    const g01 = gx[h01]! * xf + gy[h01]! * (yf - 1)
    const g11 = gx[h11]! * (xf - 1) + gy[h11]! * (yf - 1)
    const a = g00 + u * (g10 - g00)
    const b = g01 + u * (g11 - g01)
    return 1.41 * (a + v * (b - a))
  }
}

/** The camera's pitch (radians, up positive) that puts the flat ground's vanishing line at `horizonFrac` of the height (0 top). */
export function pitchFor(horizonFrac: number, fovDeg: number): number {
  const t = Math.tan(((fovDeg * Math.PI) / 180) / 2)
  // Keep the horizon on the canvas, a little inside each edge.
  const y = Math.min(0.98, Math.max(0.02, horizonFrac))
  return Math.atan((2 * y - 1) * t)
}

/** Half the horizontal field of view, in radians, for an aspect ratio. */
export const halfHfov = (fovDeg: number, aspect: number) => Math.atan(Math.tan(((fovDeg * Math.PI) / 180) / 2) * aspect)

export interface TerrainMesh {
  /** x, y (height), z per vertex; the camera sits at (0, height, 0) looking down -z. */
  positions: Float32Array
  indices: Uint32Array
  /** The highest height, for the color ramp. */
  top: number
}

/** The mesh a job draws: (detail + 1)^2 vertices, 2 detail^2 triangles. */
export function terrainMesh(job: TerrainJob): TerrainMesh {
  const n = job.detail
  const aspect = job.w / job.h
  const half = halfHfov(job.fov, aspect)
  const noise = gradientNoise(job.seed + 4243)
  const ridge = gradientNoise(job.seed + 9901)
  const valleyNdc = (job.valleyAt / job.W) * 2 - 1
  const octaves = job.octaves
  const fbm = (x: number, z: number, f: (x: number, y: number) => number, ridged: boolean) => {
    let s = 0
    let a = 0.5
    let norm = 0
    let px = x
    let pz = z
    for (let i = 0; i < octaves; i++) {
      const v = f(px, pz)
      s += a * (ridged ? (1 - Math.abs(v)) ** 2 : v * 0.5 + 0.5)
      norm += a
      // Rotate and double: the octaves never line up on the grid.
      const nx = 1.6 * px + 1.2 * pz + 13.1
      const nz = -1.2 * px + 1.6 * pz + 7.7
      px = nx
      pz = nz
      a *= 0.5
    }
    return s / norm
  }
  const near = 0.2
  const positions = new Float32Array((n + 1) * (n + 1) * 3)
  let top = 0
  let k = 0
  for (let r = 0; r <= n; r++) {
    const t = r / n
    const dist = near + (job.depth - near) * t * t
    const z = -dist
    const halfW = (dist + 2) * Math.tan(half) * 1.25 + 2
    const vx = valleyNdc * dist * Math.tan(half)
    const vw = 0.22 * dist * Math.tan(half) + job.scale * 0.35
    const rise = 1 - job.plains * (1 - smoothstep(0, job.depth * 0.55, dist))
    for (let c = 0; c <= n; c++) {
      const x = -halfW + (2 * halfW * c) / n
      const sx = x / job.scale
      const sz = z / job.scale
      const base = fbm(sx, sz, noise, false)
      const sharp = job.ridged > 0 ? fbm(sx * 0.9 + 31.7, sz * 0.9 + 11.3, ridge, true) : 0
      const m = base + (sharp - base) * job.ridged
      const carve = 1 - job.valley * Math.exp(-(((x - vx) / vw) ** 2))
      const h = job.amp * Math.max(0, m) ** 1.6 * rise * carve
      positions[k++] = x
      positions[k++] = h
      positions[k++] = z
      if (h > top) top = h
    }
  }
  const indices = new Uint32Array(n * n * 6)
  let i = 0
  for (let r = 0; r < n; r++)
    for (let c = 0; c < n; c++) {
      const a = r * (n + 1) + c
      const b = a + n + 1
      // Counter-clockwise seen from above: front faces, normals up.
      indices[i++] = a
      indices[i++] = a + 1
      indices[i++] = b
      indices[i++] = a + 1
      indices[i++] = b + 1
      indices[i++] = b
    }
  return { positions, indices, top }
}

function smoothstep(a: number, b: number, x: number): number {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)))
  return t * t * (3 - 2 * t)
}
