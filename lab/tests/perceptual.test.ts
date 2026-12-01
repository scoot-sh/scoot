// The perceptual gates a cross-toolchain re-bake must pass, and the parts of
// sRGB to CIELAB they lean on that tests/delta-e.test.ts does not pin (the
// green, blue and gray references, and one 8-bit gray step staying under a
// just-noticeable difference). CIEDE2000 itself: tests/delta-e.test.ts.
import { describe, expect, it } from "vitest"
import { ciede2000, rgbToLab } from "../src/tokens/delta-e"

type Lab = [number, number, number]
const deltaE2000 = (p: Lab, q: Lab) => ciede2000(p[0], p[1], p[2], q[0], q[1], q[2])
const srgbToLab = (r: number, g: number, b: number): Lab => {
  const out: Lab = [0, 0, 0]
  rgbToLab(r, g, b, out)
  return out
}
import { bandStats, comparePerceptual, PERCEPTUAL_GATES } from "../src/wallpaper/perceptual"

describe("sRGB to CIELAB (D65)", () => {
  it("puts green, blue and middle gray where the references do", () => {
    const close = (got: Lab, want: Lab) => got.forEach((v, i) => expect(v).toBeCloseTo(want[i]!, 1))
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
