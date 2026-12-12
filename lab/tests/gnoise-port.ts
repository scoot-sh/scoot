// The prelude's gradient noise and the fbm the clouds and mist programs sum,
// ported to JS (uint math as GLSL does it): clouds' coverage threshold and
// mist's wisp rest on its measured deviation.
export const pcg = (v: number) => {
  const s = (Math.imul(v >>> 0, 747796405) + 2891336453) >>> 0
  const w = Math.imul(((s >>> ((s >>> 28) + 4)) ^ s) >>> 0, 277803737) >>> 0
  return ((w >>> 22) ^ w) >>> 0
}
export const hash2 = (x: number, y: number, seed: number) => pcg((Math.imul(x >>> 0, 1597334677) ^ Math.imul(y >>> 0, 3812015801) ^ seed) >>> 0)
export function gnoise(px: number, py: number, seed: number): number {
  const ix = Math.floor(px)
  const iy = Math.floor(py)
  const fx = px - ix
  const fy = py - iy
  const fade = (f: number) => f * f * f * (f * (f * 6 - 15) + 10)
  const corner = (x: number, y: number, a: number, b: number) => {
    const h = hash2(x, y, seed)
    return ((h & 65535) * (2 / 65535) - 1) * a + ((h >>> 16) * (2 / 65535) - 1) * b
  }
  const mix = (a: number, b: number, t: number) => a + (b - a) * t
  const ux = fade(fx)
  return 1.2 * mix(mix(corner(ix, iy, fx, fy), corner(ix + 1, iy, fx - 1, fy), ux), mix(corner(ix, iy + 1, fx, fy - 1), corner(ix + 1, iy + 1, fx - 1, fy - 1), ux), fade(fy))
}
/** The fbm at a point, normalized, and sqrt(sum a^2) / sum a for its octaves. */
export function fbmField(x: number, y: number, octaves: number, seed: number): [number, number] {
  let n = 0
  let total = 0
  let all2 = 0
  let a = 0.5
  for (let i = 0; i < octaves; i++) {
    n += a * gnoise(x, y, seed)
    total += a
    all2 += a * a
    const nx = 0.8 * x - 0.6 * y
    const ny = 0.6 * x + 0.8 * y
    x = 2 * nx + 13.1
    y = 2 * ny + 7.7
    a *= 0.5
  }
  return [n / total, Math.sqrt(all2) / total]
}
