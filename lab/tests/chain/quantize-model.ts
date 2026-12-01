// A CPU model of the quantize stage's GLSL (src/wallpaper/chain/stages/
// quantize.ts), in float64, from the same uniforms the runner sets: what
// scripts/quantize-check.cjs compares the page's output to, and what the
// vitest suite uses to check the dithers' averages. The GPU computes in
// float32, so a pixel whose fraction lies within float error of its
// threshold may land on the other color; the check allows a small share.

import { BLUE_NOISE_64 } from "../../src/wallpaper/chain/stages/blue-noise-data.ts"
import { decodeBlueNoise } from "../../src/wallpaper/chain/stages/blue-noise.ts"
import type { UniformValue } from "../../src/wallpaper/chain/types.ts"

const BLUE = decodeBlueNoise(BLUE_NOISE_64)

type V3 = [number, number, number]
const toLin = (v: number) => (v >= 0.04045 ? ((v + 0.055) / 1.055) ** 2.4 : v / 12.92)
const dot = (a: readonly number[], b: readonly number[]) => a[0]! * b[0]! + a[1]! * b[1]! + a[2]! * b[2]!

export function toLab(c: V3): V3 {
  const l = Math.cbrt(Math.max(1e-10, dot(c, [0.4122214708, 0.5363325363, 0.0514459929])))
  const m = Math.cbrt(Math.max(1e-10, dot(c, [0.2119034982, 0.6806995451, 0.1073969566])))
  const s = Math.cbrt(Math.max(1e-10, dot(c, [0.0883024619, 0.2817188376, 0.6299787005])))
  const lms: V3 = [l, m, s]
  return [dot(lms, [0.2104542553, 0.793617785, -0.0040720468]), dot(lms, [1.9779984951, -2.428592205, 0.4505937099]), dot(lms, [0.0259040371, 0.7827717662, -0.808675766])]
}

function labToLin(o: V3): V3 {
  const l = (o[0] + 0.3963377774 * o[1] + 0.2158037573 * o[2]) ** 3
  const m = (o[0] - 0.1055613458 * o[1] - 0.0638541728 * o[2]) ** 3
  const s = (o[0] - 0.0894841775 * o[1] - 1.291485548 * o[2]) ** 3
  const lms: V3 = [l, m, s]
  return [dot(lms, [4.0767416621, -3.3077115913, 0.2309699292]), dot(lms, [-1.2684380046, 2.6097574011, -0.3413193965]), dot(lms, [-0.0041960863, -0.7034186147, 1.707614701])]
}

const clamp01 = (v: number) => Math.min(1, Math.max(0, v))
const v3 = (a: UniformValue, i: number): V3 => {
  const x = a as readonly number[]
  return [x[i * 3]!, x[i * 3 + 1]!, x[i * 3 + 2]!]
}

/** The threshold at output pixel (x, y), as the GLSL computes it. */
export function threshold(u: Record<string, UniformValue>, seed: number, x: number, y: number): number {
  const cell = u.cell as number
  const qx = Math.floor(x / cell) + (seed & 63)
  const qy = Math.floor(y / cell) + ((seed >>> 6) & 63)
  const d = u.dither as number
  if (d === 1 || d === 2) {
    const bits = d === 1 ? 2 : 3
    let v = 0
    for (let i = 0; i < bits; i++) v = (v << 2) | ((((qx >> i) & 1) ^ ((qy >> i) & 1)) << 1) | ((qy >> i) & 1)
    return (v + 0.5) / (1 << (2 * bits))
  }
  if (d === 3) {
    // In float32, as the GPU computes it: the outer product magnifies the inner rounding 53 times.
    const f32 = Math.fround
    const f = (v: number) => f32(v - Math.floor(v))
    return f(f32(f32(52.9829189) * f(f32(f32(f32(0.06711056) * qx) + f32(f32(0.00583715) * qy)))))
  }
  return (BLUE[(qy & 63) * 64 + (qx & 63)]! + 0.5) / 4096
}

/**
 * The stage's color for an sRGB pixel `c` (0..1) at output pixel (x, y),
 * with quiet weight `hf`, as sRGB 0..1; also the pixel's linear-light
 * fraction and threshold (for telling a float-error flip from a real
 * mismatch).
 */
export function quantizeModel(u: Record<string, UniformValue>, seed: number, c: V3, x: number, y: number, hf = 1): { out: V3; t: number; thr: number } {
  const cl: V3 = [toLin(clamp01(c[0])), toLin(clamp01(c[1])), toLin(clamp01(c[2]))]
  const ok = toLab(cl)
  const s = (u.spread as number) * hf
  const dither = u.dither as number
  const col = (i: number) => v3(u.col!, i)
  const pick = (t: number, m: number) => {
    if (dither === 0) return { b: t > m, thr: m }
    const thr = m + (threshold(u, seed, x, y) - m) * s
    return { b: t > thr, thr }
  }
  if (u.mode === 1) {
    const n = u.n as number
    const lev = u.lev as readonly number[]
    const dir = lev[n - 1]! >= lev[0]! ? 1 : -1
    let j = 0
    for (let i = 1; i < n - 1; i++) if (dir * (ok[0] - lev[i]!) >= 0) j = i
    const la = lev[j]!
    const lb = lev[j + 1]!
    const lc = ok[0]
    const ya = la ** 3
    const d = lb ** 3 - ya
    const t = clamp01((lc ** 3 - ya) / d)
    const m = clamp01((((la + lb) / 2) ** 3 - ya) / d)
    const p = pick(t, m)
    return { out: col(p.b ? j + 1 : j), t, thr: p.thr }
  }
  const n = u.n as number
  let a = 0
  let b = 1
  const dist = (i: number) => {
    const l = v3(u.lab!, i)
    return (ok[0] - l[0]) ** 2 + (ok[1] - l[1]) ** 2 + (ok[2] - l[2]) ** 2
  }
  let da = dist(0)
  let db = dist(1)
  if (db < da) [a, b, da, db] = [b, a, db, da]
  for (let i = 2; i < n; i++) {
    const dd = dist(i)
    if (dd < da) [b, db, a, da] = [a, da, i, dd]
    else if (dd < db) [b, db] = [i, dd]
  }
  if (dither === 0) return { out: col(a), t: 0, thr: 0 }
  const na = v3(u.lin!, a)
  const nb = v3(u.lin!, b)
  const la = v3(u.lab!, a)
  const lb = v3(u.lab!, b)
  const lab: V3 = [lb[0] - la[0], lb[1] - la[1], lb[2] - la[2]]
  const tok = clamp01(dot([ok[0] - la[0], ok[1] - la[1], ok[2] - la[2]], lab) / Math.max(dot(lab, lab), 1e-12))
  const at = (f: number) => labToLin([la[0] + f * lab[0], la[1] + f * lab[1], la[2] + f * lab[2]])
  const ab: V3 = [nb[0] - na[0], nb[1] - na[1], nb[2] - na[2]]
  const len = Math.max(dot(ab, ab), 1e-12)
  const frac = (q: V3) => clamp01(dot([q[0] - na[0], q[1] - na[1], q[2] - na[2]], ab) / len)
  const t = frac(at(tok))
  const m = frac(at(0.5))
  const p = pick(t, m)
  return { out: col(p.b ? b : a), t, thr: p.thr }
}
