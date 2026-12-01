// The blue-noise threshold map `quantize` dithers with: a 64 x 64
// void-and-cluster rank map (Ulichney, "The void-and-cluster method for
// dither array generation", 1993), our own code. Each cell holds its rank
// 0..4095, a permutation: dithering at threshold (rank + 0.5) / 4096 turns
// on the cells in an order that keeps the on cells evenly spread at every
// density, so the dither has no low-frequency clumps.
//
// The generator is deterministic (an integer hash picks the starting
// pattern, ties go to the lowest index, and the energies are float64 sums
// in one fixed order), so the committed data (blue-noise-data.ts) is
// reproducible: scripts/blue-noise.mjs writes it and
// tests/quantize-blue-noise.test.ts regenerates it and compares.
//
// Pure: Node, the tests and the page all import it.

/** The map's side. */
export const BLUE_SIZE = 64
/** The Gaussian's sigma for the energy (Ulichney's 1.5). */
const SIGMA = 1.5
/** The starting pattern's share of on cells. */
const START = 0.1

/** A 32-bit integer hash (the PCG output step), for the starting pattern. */
function pcg(v: number): number {
  const s = (Math.imul(v >>> 0, 747796405) + 2891336453) >>> 0
  const w = Math.imul(((s >>> ((s >>> 28) + 4)) ^ s) >>> 0, 277803737) >>> 0
  return ((w >>> 22) ^ w) >>> 0
}

/**
 * Generate the rank map: BLUE_SIZE x BLUE_SIZE ranks, row-major, each
 * 0..BLUE_SIZE^2 - 1 exactly once.
 */
export function generateBlueNoise(seed = 1): Uint16Array {
  const n = BLUE_SIZE
  const N = n * n
  // The toroidal Gaussian, by offset (dx, dy), as one n x n table.
  const kernel = new Float64Array(N)
  for (let dy = 0; dy < n; dy++)
    for (let dx = 0; dx < n; dx++) {
      const x = Math.min(dx, n - dx)
      const y = Math.min(dy, n - dy)
      kernel[dy * n + dx] = Math.exp(-(x * x + y * y) / (2 * SIGMA * SIGMA))
    }
  const on = new Uint8Array(N)
  const energy = new Float64Array(N)
  const add = (p: number, sign: number) => {
    const px = p % n
    const py = (p - px) / n
    for (let y = 0; y < n; y++) {
      const ky = ((y - py + n) % n) * n
      const row = y * n
      for (let x = 0; x < n; x++) energy[row + x]! += sign * kernel[ky + ((x - px + n) % n)]!
    }
  }
  const set = (p: number, v: 0 | 1) => {
    on[p] = v
    add(p, v ? 1 : -1)
  }
  /** The on cell with the most energy (the tightest cluster). */
  const cluster = () => {
    let best = -1
    let e = -Infinity
    for (let p = 0; p < N; p++) if (on[p] && energy[p]! > e) (e = energy[p]!), (best = p)
    return best
  }
  /** The off cell with the least energy (the largest void). */
  const voidCell = () => {
    let best = -1
    let e = Infinity
    for (let p = 0; p < N; p++) if (!on[p] && energy[p]! < e) (e = energy[p]!), (best = p)
    return best
  }

  // The starting pattern: START of the cells, picked by a seeded shuffle.
  const order = new Uint16Array(N)
  for (let p = 0; p < N; p++) order[p] = p
  for (let i = N - 1; i > 0; i--) {
    const j = pcg((seed * 0x9e3779b9) ^ i) % (i + 1)
    const t = order[i]!
    order[i] = order[j]!
    order[j] = t
  }
  const ones = Math.round(N * START)
  for (let i = 0; i < ones; i++) set(order[i]!, 1)
  // Spread it evenly: move the tightest cluster into the largest void until that is where it came from.
  for (let guard = 0; guard < N * 4; guard++) {
    const c = cluster()
    set(c, 0)
    const v = voidCell()
    set(v, 1)
    if (v === c) break
  }
  const start = on.slice()
  const startEnergy = energy.slice()
  const rank = new Uint16Array(N)
  // Phase 1: rank the starting pattern's cells by taking out the tightest cluster, last rank first.
  for (let r = ones - 1; r >= 0; r--) {
    const c = cluster()
    set(c, 0)
    rank[c] = r
  }
  // Phases 2 and 3: from the starting pattern, fill the largest void, first rank first.
  on.set(start)
  energy.set(startEnergy)
  for (let r = ones; r < N; r++) {
    const v = voidCell()
    set(v, 1)
    rank[v] = r
  }
  return rank
}

/** The rank map as the committed text: three hex digits per cell, row-major. */
export const encodeBlueNoise = (rank: Uint16Array): string => Array.from(rank, (r) => r.toString(16).padStart(3, "0")).join("")

/** The committed text back to ranks (throws on malformed text, a data-file bug). */
export function decodeBlueNoise(text: string): Uint16Array {
  const N = BLUE_SIZE * BLUE_SIZE
  if (text.length !== N * 3 || !/^[0-9a-f]+$/.test(text)) throw new Error(`blue noise data must be ${N * 3} hex digits`)
  const out = new Uint16Array(N)
  for (let i = 0; i < N; i++) out[i] = parseInt(text.slice(i * 3, i * 3 + 3), 16)
  return out
}
