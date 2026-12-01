// The terrain3d layer's geometry, pure and deterministic: a seeded
// heightfield (gradient-noise fbm blended with ridged noise), flattened into
// plains near the camera and carved into a valley that runs toward a point
// on the screen, sampled on a grid that is dense near the camera and sparse
// far away (about even in screen space). draw.ts hands the arrays to
// three.js; nothing here touches the DOM.
//
// A shape other than mountains (shapes.ts: dunes, mesas, snowfield) swaps
// the height at each vertex; the grid, plains and valley stay the same.
//
// A golden or blue hour also bakes the key light's cast shadow per vertex
// (horizonShadow): a march over the height grid toward the sun.
//
// Deterministic for a job: the noise is a seeded permutation table, and
// the shaping (pow, exp, tan) runs in the page that draws it, so one
// browser build always makes the same mesh.

import { rng } from "../svg.ts"
import type { TerrainJob } from "./jobs.ts"
import { shapeHeight, type Row } from "./shapes.ts"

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
  /** The highest height as stored (float32), for the color ramp and the shadow march's bound. */
  top: number
  /** Per vertex, how much of the key light reaches it (0 shadowed .. 1 lit); null for day, or with shadows 0. */
  shadow: Float32Array | null
}

/** The distance of the grid's first row from the camera. */
const NEAR = 0.2
/** Half the width of the grid's row at a distance (a little wider than the view, so its edges never show). */
const rowHalfWidth = (dist: number, tanHalf: number) => (dist + 2) * tanHalf * 1.25 + 2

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
  // The mountains' field at (sx, sz), in feature-size units: mesas terrace it.
  const land = (sx: number, sz: number) => {
    const base = fbm(sx, sz, noise, false)
    const sharp = job.ridged > 0 ? fbm(sx * 0.9 + 31.7, sz * 0.9 + 11.3, ridge, true) : 0
    return base + (sharp - base) * job.ridged
  }
  const shaped = job.shape ? shapeHeight(job.shape, job, land, gradientNoise) : null
  const row: Row = { dist: 0, spacing: 0, rise: 0, carve: 0 }
  const near = NEAR
  const tanHalf = Math.tan(half)
  const positions = new Float32Array((n + 1) * (n + 1) * 3)
  let top = 0
  let k = 0
  for (let r = 0; r <= n; r++) {
    const t = r / n
    const dist = near + (job.depth - near) * t * t
    const z = -dist
    const halfW = rowHalfWidth(dist, tanHalf)
    const vx = valleyNdc * dist * tanHalf
    const vw = 0.22 * dist * tanHalf + job.scale * 0.35
    const rise = 1 - job.plains * (1 - smoothstep(0, job.depth * 0.55, dist))
    if (shaped) {
      row.dist = dist
      // The larger of the step to the next row and to the next column.
      row.spacing = Math.max(((job.depth - near) * (2 * t + 1 / n)) / n, (2 * halfW) / n)
      row.rise = rise
    }
    for (let c = 0; c <= n; c++) {
      const x = -halfW + (2 * halfW * c) / n
      const carve = 1 - job.valley * Math.exp(-(((x - vx) / vw) ** 2))
      let h: number
      if (shaped) {
        row.carve = carve
        h = shaped(x, z, row)
      } else {
        // Mountains: the original land, the same arithmetic as before shapes existed.
        h = job.amp * Math.max(0, land(x / job.scale, z / job.scale)) ** 1.6 * rise * carve
      }
      positions[k++] = x
      positions[k++] = h
      positions[k++] = z
      // The stored (float32) height: the one the shadow march samples.
      if (positions[k - 2]! > top) top = positions[k - 2]!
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
  const shadow = job.light && job.light.shadows > 0 ? horizonShadow(positions, job, top) : null
  return { positions, indices, top, shadow }
}

/** Steps of the shadow march: a constant bound, whatever the job. */
export const SHADOW_STEPS = 32
/** Shadow softness: a ray this many times its distance clear of the land is fully lit (8: about 7 degrees of penumbra). */
const SHADOW_SOFT = 8

/**
 * How much of the key light reaches each vertex: a march from the vertex
 * toward the sun's azimuth over the height grid (bilinear between the grid's
 * rows and columns), keeping the smallest clearance of the ray rising at the
 * sun's elevation above the land, as a soft 0..1. Steps grow with the square
 * of their index (fine near the vertex, where the self-shadow edge is) and
 * reach as far as the highest peak could cast a shadow, at most the land's
 * depth. A ray stops early once it leaves the grid, or once even the
 * highest peak could not bring it closer to the land than it has been.
 * That second exit gives what marching on would, up to a double's last-bit
 * rounding in the bilinear blend (tests compare the two bit for bit).
 *
 * The sun's direction is the layer's own azimuth and elevation (the same
 * light the shader uses): a shared sun placement would set those two.
 */
export function horizonShadow(positions: Float32Array, job: TerrainJob, top: number): Float32Array {
  const n = job.detail
  const count = (n + 1) * (n + 1)
  const out = new Float32Array(count).fill(1)
  const el = (job.elevation * Math.PI) / 180
  const tanEl = Math.tan(el)
  // A sun overhead casts nothing; flat land casts nothing.
  if (!(top > 0) || job.elevation >= 89.9 || n < 1) return out
  const maxDist = Math.min(job.depth, top / Math.max(tanEl, 0.02))
  const az = (job.azimuth * Math.PI) / 180
  const dx = Math.sin(az)
  const dz = -Math.cos(az)
  const tanHalf = Math.tan(halfHfov(job.fov, job.w / job.h))
  const span = job.depth - NEAR
  const stride = n + 1
  for (let v = 0; v < count; v++) {
    const x = positions[v * 3]!
    const h = positions[v * 3 + 1]!
    const z = positions[v * 3 + 2]!
    let res = 1
    for (let i = 0; i < SHADOW_STEPS; i++) {
      const q = (i + 1) / SHADOW_STEPS
      const s = maxDist * q * q
      // Even the highest peak this far out, or any farther, leaves the ray
      // clearer than it already is: (h - top) / s only grows with s.
      if ((SHADOW_SOFT * (h - top)) / s + SHADOW_SOFT * tanEl >= res) break
      const dist = -(z + dz * s)
      if (dist < NEAR || dist > job.depth) break
      const rf = Math.sqrt((dist - NEAR) / span) * n
      const halfW = rowHalfWidth(dist, tanHalf)
      const cf = ((x + dx * s + halfW) / (2 * halfW)) * n
      if (!(cf >= 0 && cf <= n)) break
      const r0 = Math.min(Math.floor(rf), n - 1)
      const c0 = Math.min(Math.floor(cf), n - 1)
      const fr = rf - r0
      const fc = cf - c0
      const a = (r0 * stride + c0) * 3 + 1
      const b = a + stride * 3
      const h0 = positions[a]! + (positions[a + 3]! - positions[a]!) * fc
      const h1 = positions[b]! + (positions[b + 3]! - positions[b]!) * fc
      const land = h0 + (h1 - h0) * fr
      const clear = (SHADOW_SOFT * (h + s * tanEl - land)) / s
      if (clear < res) {
        res = clear
        if (res <= 0) break
      }
    }
    const t = res > 0 ? res : 0
    out[v] = t * t * (3 - 2 * t)
  }
  return out
}

function smoothstep(a: number, b: number, x: number): number {
  const t = Math.min(1, Math.max(0, (x - a) / (b - a)))
  return t * t * (3 - 2 * t)
}
