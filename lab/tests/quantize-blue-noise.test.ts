// The blue-noise rank map quantize dithers with: the committed data file is
// exactly what the generator makes (scripts/blue-noise.mjs writes it), the
// map is a permutation, and it is blue: thresholded at any density, its
// low frequencies carry far less power than white noise's.
import { readFileSync } from "node:fs"
import { resolve } from "node:path"
import { describe, expect, it } from "vitest"
import { BLUE_NOISE_64 } from "../src/wallpaper/chain/stages/blue-noise-data"
import { BLUE_SIZE, decodeBlueNoise, encodeBlueNoise, generateBlueNoise } from "../src/wallpaper/chain/stages/blue-noise"
import { blueNoiseModule } from "../src/wallpaper/chain/stages/blue-noise-file"

const n = BLUE_SIZE

/** Mean power at integer radial frequencies 1..r of a 64 x 64 field (DFT, mean removed), as a share of its variance. */
function lowPower(v: ArrayLike<number>, r: number): number {
  let mean = 0
  for (let i = 0; i < v.length; i++) mean += v[i]!
  mean /= v.length
  let variance = 0
  for (let i = 0; i < v.length; i++) variance += (v[i]! - mean) ** 2
  variance /= v.length
  let sum = 0
  let count = 0
  for (let fy = -r; fy <= r; fy++)
    for (let fx = -r; fx <= r; fx++) {
      const f = Math.hypot(fx, fy)
      if (f === 0 || f > r) continue
      let re = 0
      let im = 0
      for (let y = 0; y < n; y++)
        for (let x = 0; x < n; x++) {
          const a = (-2 * Math.PI * (fx * x + fy * y)) / n
          const s = v[y * n + x]! - mean
          re += s * Math.cos(a)
          im += s * Math.sin(a)
        }
      sum += (re * re + im * im) / v.length
      count++
    }
  return sum / count / variance
}

describe("the blue-noise map", () => {
  it("is committed exactly as the generator makes it", () => {
    const file = resolve(__dirname, "../src/wallpaper/chain/stages/blue-noise-data.ts")
    expect(readFileSync(file, "utf8")).toBe(blueNoiseModule())
    expect(BLUE_NOISE_64).toBe(encodeBlueNoise(generateBlueNoise()))
  })
  it("is a permutation of 0..4095", () => {
    const r = decodeBlueNoise(BLUE_NOISE_64)
    expect(new Set(r).size).toBe(n * n)
    expect(Math.min(...r)).toBe(0)
    expect(Math.max(...r)).toBe(n * n - 1)
  })
  it("is blue: little low-frequency power at 10%, 50% and 90% on", () => {
    const r = decodeBlueNoise(BLUE_NOISE_64)
    for (const level of [0.1, 0.5, 0.9]) {
      const on = Array.from(r, (x) => (x < level * n * n ? 1 : 0))
      // White noise has a flat spectrum: 1 here. Measured: 0.01 to 0.03.
      expect(lowPower(on, 6), `${level}`).toBeLessThan(0.1)
    }
  })
  it("refuses malformed data", () => {
    expect(() => decodeBlueNoise("abc")).toThrow(/12288 hex digits/)
    expect(() => decodeBlueNoise("g".repeat(12288))).toThrow(/hex digits/)
  })
})
