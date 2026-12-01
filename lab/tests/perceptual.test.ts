// CIEDE2000 against the published test data, sRGB to CIELAB against known
// values, and the perceptual gates a cross-toolchain re-bake must pass.
import { describe, expect, it } from "vitest"
import { ciede2000, rgbToLab } from "../src/wallpaper/deltae"

type Lab = [number, number, number]
const deltaE2000 = (p: Lab, q: Lab) => ciede2000(p[0], p[1], p[2], q[0], q[1], q[2])
const srgbToLab = (r: number, g: number, b: number): Lab => {
  const out: Lab = [0, 0, 0]
  rgbToLab(r, g, b, out)
  return out
}
import { bandStats, comparePerceptual, PERCEPTUAL_GATES } from "../src/wallpaper/perceptual"

// Sharma, Wu and Dalal (2005), Table 1: the 34 pairs and their ΔE00 to four decimals.
const SHARMA: [Lab, Lab, number][] = [
  [[50.0, 2.6772, -79.7751], [50.0, 0.0, -82.7485], 2.0425],
  [[50.0, 3.1571, -77.2803], [50.0, 0.0, -82.7485], 2.8615],
  [[50.0, 2.8361, -74.02], [50.0, 0.0, -82.7485], 3.4412],
  [[50.0, -1.3802, -84.2814], [50.0, 0.0, -82.7485], 1.0],
  [[50.0, -1.1848, -84.8006], [50.0, 0.0, -82.7485], 1.0],
  [[50.0, -0.9009, -85.5211], [50.0, 0.0, -82.7485], 1.0],
  [[50.0, 0.0, 0.0], [50.0, -1.0, 2.0], 2.3669],
  [[50.0, -1.0, 2.0], [50.0, 0.0, 0.0], 2.3669],
  [[50.0, 2.49, -0.001], [50.0, -2.49, 0.0009], 7.1792],
  [[50.0, 2.49, -0.001], [50.0, -2.49, 0.001], 7.1792],
  [[50.0, 2.49, -0.001], [50.0, -2.49, 0.0011], 7.2195],
  [[50.0, 2.49, -0.001], [50.0, -2.49, 0.0012], 7.2195],
  [[50.0, -0.001, 2.49], [50.0, 0.0009, -2.49], 4.8045],
  [[50.0, -0.001, 2.49], [50.0, 0.001, -2.49], 4.8045],
  [[50.0, -0.001, 2.49], [50.0, 0.0011, -2.49], 4.7461],
  [[50.0, 2.5, 0.0], [50.0, 0.0, -2.5], 4.3065],
  [[50.0, 2.5, 0.0], [73.0, 25.0, -18.0], 27.1492],
  [[50.0, 2.5, 0.0], [61.0, -5.0, 29.0], 22.8977],
  [[50.0, 2.5, 0.0], [56.0, -27.0, -3.0], 31.903],
  [[50.0, 2.5, 0.0], [58.0, 24.0, 15.0], 19.4535],
  [[50.0, 2.5, 0.0], [50.0, 3.1736, 0.5854], 1.0],
  [[50.0, 2.5, 0.0], [50.0, 3.2972, 0.0], 1.0],
  [[50.0, 2.5, 0.0], [50.0, 1.8634, 0.5757], 1.0],
  [[50.0, 2.5, 0.0], [50.0, 3.2592, 0.335], 1.0],
  [[60.2574, -34.0099, 36.2677], [60.4626, -34.1751, 39.4387], 1.2644],
  [[63.0109, -31.0961, -5.8663], [62.8187, -29.7946, -4.0864], 1.263],
  [[61.2901, 3.7196, -5.3901], [61.4292, 2.248, -4.962], 1.8731],
  [[35.0831, -44.1164, 3.7933], [35.0232, -40.0716, 1.5901], 1.8645],
  [[22.7233, 20.0904, -46.694], [23.0331, 14.973, -42.5619], 2.0373],
  [[36.4612, 47.858, 18.3852], [36.2715, 50.5065, 21.2231], 1.4146],
  [[90.8027, -2.0831, 1.441], [91.1528, -1.6435, 0.0447], 1.4441],
  [[90.9257, -0.5406, -0.9208], [88.6381, -0.8985, -0.7239], 1.5381],
  [[6.7747, -0.2908, -2.4247], [5.8714, -0.0985, -2.2286], 0.6377],
  [[2.0776, 0.0795, -1.135], [0.9033, -0.0636, -0.5514], 0.9082],
]

describe("CIEDE2000", () => {
  it("matches Sharma et al.'s 34 test pairs to four decimals, both ways round", () => {
    for (const [a, b, want] of SHARMA) {
      expect(deltaE2000(a, b), `${a} vs ${b}`).toBeCloseTo(want, 4)
      expect(deltaE2000(b, a), `${b} vs ${a}`).toBeCloseTo(want, 4)
    }
  })
  it("is zero for a color and itself, including gray and black", () => {
    for (const c of [[0, 0, 0], [50, 0, 0], [100, 0, 0], [53.24, 80.09, 67.2]] as Lab[]) expect(deltaE2000(c, c)).toBe(0)
  })
})

describe("sRGB to CIELAB (D65)", () => {
  it("puts white at L 100, black at 0, and the primaries where the references do", () => {
    const close = (got: Lab, want: Lab) => got.forEach((v, i) => expect(v).toBeCloseTo(want[i]!, 1))
    close(srgbToLab(255, 255, 255), [100, 0, 0])
    close(srgbToLab(0, 0, 0), [0, 0, 0])
    close(srgbToLab(255, 0, 0), [53.24, 80.09, 67.2])
    close(srgbToLab(0, 255, 0), [87.73, -86.18, 83.18])
    close(srgbToLab(0, 0, 255), [32.3, 79.19, -107.86])
    close(srgbToLab(128, 128, 128), [53.59, 0, 0])
  })
  it("tells one 8-bit step of a dark gray from the next by under 1 ΔE00", () => {
    for (let v = 0; v < 255; v++) expect(deltaE2000(srgbToLab(v, v, v), srgbToLab(v + 1, v + 1, v + 1))).toBeLessThan(1)
  })
})

/** A w x h opaque RGBA image filled by `px`. */
function image(w: number, h: number, px: (x: number, y: number) => [number, number, number]): Uint8ClampedArray {
  const d = new Uint8ClampedArray(w * h * 4)
  for (let y = 0; y < h; y++)
    for (let x = 0; x < w; x++) {
      const [r, g, b] = px(x, y)
      d.set([r, g, b, 255], (y * w + x) * 4)
    }
  return d
}

describe("the perceptual gates", () => {
  const w = 200
  const h = 100
  const sky = (x: number, y: number): [number, number, number] => [20 + y, 30 + (x >> 2), 60 + y]
  const base = image(w, h, sky)

  it("pass a render against itself, with nothing differing", () => {
    const r = comparePerceptual(base, base.slice(), w, h, 10)
    expect(r).toMatchObject({ pass: true, differing: 0, maxDeltaE: 0, overOne: 0, failures: [] })
  })
  it("pass a one-step dither change across a few pixels (what another encoder build does)", () => {
    const b = base.slice()
    for (let i = 0; i < 40; i++) b[i * 4 * 37 + 1] = b[i * 4 * 37 + 1]! + 1
    const r = comparePerceptual(base, b, w, h, 10)
    expect(r.pass, r.failures.join("; ")).toBe(true)
    expect(r.differing).toBe(40)
    expect(r.maxDeltaE).toBeLessThan(1)
  })
  it("fail one pixel far off (max ΔE), though its share is tiny", () => {
    const b = base.slice()
    b.set([255, 0, 0], (50 * w + 150) * 4)
    const r = comparePerceptual(base, b, w, h, 10)
    expect(r.pass).toBe(false)
    expect(r.failures.some((f) => f.startsWith("max ΔE00"))).toBe(true)
  })
  it("fail a small shift over too many pixels (share over 1 ΔE00)", () => {
    // A shift of up to 1.9 ΔE00 (under the max) over 1% of the pixels, ten times the cap.
    const b = base.slice()
    let moved = 0
    for (let i = 0; i < w * h && moved < (w * h) / 100; i += 7, moved++) b[i * 4 + 2] = b[i * 4 + 2]! + 3
    const r = comparePerceptual(base, b, w, h, 10)
    expect(r.maxDeltaE).toBeLessThanOrEqual(PERCEPTUAL_GATES.maxDeltaE)
    expect(r.overOneShare).toBeGreaterThan(PERCEPTUAL_GATES.overOneShare)
    expect(r.pass).toBe(false)
  })
  it("fail a busier bar band even when every pixel is close", () => {
    // A flat band, then the same band alternating +-2 levels: each pixel within 2 ΔE00, the band's stdev up.
    const flat = image(w, h, (x, y) => (y < 10 ? [90, 110, 140] : sky(x, y)))
    const b = flat.slice()
    for (let i = 0; i < w * 10; i++) for (let c = 0; c < 3; c++) b[i * 4 + c] = b[i * 4 + c]! + (i % 2 ? 2 : -2)
    const r = comparePerceptual(flat, b, w, h, 10)
    expect(r.maxDeltaE).toBeLessThanOrEqual(PERCEPTUAL_GATES.maxDeltaE)
    expect(r.bar.dStdev).toBeGreaterThan(PERCEPTUAL_GATES.barStdev)
    expect(r.failures.some((f) => f.includes("stdev"))).toBe(true)
  })
  it("fail images of another size without comparing, and an empty one", () => {
    expect(comparePerceptual(base, base.subarray(0, w * 4 * 50), w, h, 10).failures[0]).toMatch(/not both 200x100/)
    expect(comparePerceptual(new Uint8Array(0), new Uint8Array(0), 0, 0, 0).pass).toBe(false)
  })
})

describe("bandStats", () => {
  it("measures a flat band as zero spread at its color's luminance", () => {
    const d = image(4, 4, () => [255, 255, 255])
    const s = bandStats(d, 4, 2)
    expect(s.mean).toBeCloseTo(1, 12)
    expect(s.stdev).toBeCloseTo(0, 6)
    expect([s.r, s.g, s.b]).toEqual([255, 255, 255])
  })
  it("reads only the band's rows, clamps a band past the image, and is zeros for no rows", () => {
    const d = image(2, 4, (_x, y) => (y < 2 ? [0, 0, 0] : [255, 255, 255]))
    expect(bandStats(d, 2, 2).mean).toBe(0)
    expect(bandStats(d, 2, 99).mean).toBeCloseTo(0.5, 9)
    expect(bandStats(d, 2, 0)).toEqual({ mean: 0, stdev: 0, r: 0, g: 0, b: 0 })
  })
})
