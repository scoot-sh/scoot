// The shared catenary helper (src/wallpaper/places/catenary.ts): a cable
// hanging between two anchors with a given sag, sampled into points.
import { describe, expect, it } from "vitest"
import { catenary, catenaryAt, catenaryPath, MAX_SEGMENTS } from "../src/wallpaper/places/catenary"
import type { Pt } from "../src/wallpaper/svg"

/** Dip of the curve below the anchors' chord at mid-span (SVG y is down, so positive is a sag). */
const dip = (p: Pt[], a: Pt, b: Pt) => catenaryAt(p, (a[0] + b[0]) / 2) - (a[1] + b[1]) / 2

describe("catenary", () => {
  it("starts and ends exactly at the anchors, with segments + 1 points in x order", () => {
    for (const [a, b] of [
      [[0, 0], [1000, 0]],
      [[1000, -300], [0, 0]],
      [[10.25, 33.5], [-480.75, 401]],
    ] as [Pt, Pt][]) {
      const p = catenary(a, b, 120, 24)
      expect(p).toHaveLength(25)
      expect(p[0]).toEqual(a)
      expect(p[24]).toEqual(b)
      const dir = Math.sign(b[0] - a[0])
      for (let i = 1; i < p.length; i++) expect(Math.sign(p[i]![0] - p[i - 1]![0])).toBe(dir)
    }
  })

  it("hangs exactly `sag` below the chord at mid-span, level or tilted, either direction", () => {
    const cases: [Pt, Pt, number][] = [
      [[0, 0], [1000, 0], 100],
      [[0, 0], [1000, -300], 100],
      [[1000, -300], [0, 0], 100],
      [[0, 200], [400, 0], 15],
      [[0, 0], [1000, 0], 2000], // deeper than the span is wide
      [[0, 0], [1000, 0], 0.01], // nearly taut
    ]
    // An even segment count puts a sample exactly at mid-span.
    for (const [a, b, sag] of cases) expect(dip(catenary(a, b, sag, 64), a, b)).toBeCloseTo(sag, 6)
  })

  it("is a catenary, not a parabola: y = a·cosh(x/a) through the samples", () => {
    // Level anchors 1000 apart, a deep sag: solve a from the sag alone, then
    // every sample must sit on a·(cosh(u/a) - 1) above the lowest point.
    const sag = 400
    const p = catenary([0, 0], [1000, 0], sag, 40)
    let lo = 1
    let hi = 1e7
    for (let i = 0; i < 200; i++) {
      const a = (lo + hi) / 2
      if (a * (Math.cosh(500 / a) - 1) > sag) lo = a
      else hi = a
    }
    const a = (lo + hi) / 2
    for (const [x, y] of p) expect(sag - y).toBeCloseTo(a * (Math.cosh((x - 500) / a) - 1), 6)
    // A parabola with the same sag sits measurably elsewhere at the quarter span.
    const parabola = sag * (1 - ((250 - 500) / 500) ** 2)
    expect(Math.abs(catenaryAt(p, 250) - parabola)).toBeGreaterThan(5)
  })

  it("slides the lowest point toward the lower anchor, as a real cable's", () => {
    // SVG y is down: the anchor at y 0 is the lower one.
    const p = catenary([0, -300], [1000, 0], 100, 200)
    const lowest = p.reduce((m, q) => (q[1] > m[1] ? q : m))
    expect(lowest[0]).toBeGreaterThan(500)
    // A shallow sag on a steep chord dips below neither anchor's height at all.
    const steep = catenary([0, -300], [1000, 0], 10, 200)
    expect(Math.max(...steep.map((q) => q[1]))).toBeCloseTo(0, 6)
  })

  it("gives the straight chord for no sag, a vertical span or a non-finite input", () => {
    const line = (p: Pt[], a: Pt, b: Pt) => {
      for (let i = 0; i < p.length; i++) {
        const t = i / (p.length - 1)
        expect(p[i]![0]).toBeCloseTo(a[0] + (b[0] - a[0]) * t, 9)
        expect(p[i]![1]).toBeCloseTo(a[1] + (b[1] - a[1]) * t, 9)
      }
    }
    line(catenary([0, 0], [100, 50], 0, 8), [0, 0], [100, 50])
    line(catenary([0, 0], [100, 50], -5, 8), [0, 0], [100, 50])
    line(catenary([0, 0], [100, 50], NaN, 8), [0, 0], [100, 50])
    line(catenary([0, 0], [100, 50], Infinity, 8), [0, 0], [100, 50])
    line(catenary([7, 0], [7, 50], 30, 8), [7, 0], [7, 50])
    // A non-finite anchor never reaches the shape solver (or a NaN-filled cable).
    const bad = catenary([0, 0], [Infinity, 0], 30, 4)
    expect(bad).toHaveLength(5)
    expect(bad[0]).toEqual([0, 0])
  })

  it("hangs a sag below the solver's flattest cable (span·1.25e-7) as the parabola, still exactly `sag` deep", () => {
    for (const sag of [1e-6, 1e-9, 1e-12]) {
      const a: Pt = [0, 0]
      const b: Pt = [1000, -300]
      const p = catenary(a, b, sag, 64)
      expect(dip(p, a, b)).toBeCloseTo(sag, 12)
      expect(p[0]).toEqual(a)
      expect(p[64]).toEqual(b)
      // Never straight: the dip is there, however small.
      expect(dip(p, a, b)).toBeGreaterThan(0)
    }
    // Just above the floor, the solved catenary meets the same depth.
    expect(dip(catenary([0, 0], [1000, 0], 2e-4, 64), [0, 0], [1000, 0])).toBeCloseTo(2e-4, 9)
  })

  it("clamps the segment count to 1..MAX_SEGMENTS", () => {
    expect(catenary([0, 0], [10, 0], 2, 0)).toHaveLength(2)
    expect(catenary([0, 0], [10, 0], 2, -3)).toHaveLength(2)
    expect(catenary([0, 0], [10, 0], 2, NaN)).toHaveLength(2)
    expect(catenary([0, 0], [10, 0], 2, 1e9)).toHaveLength(MAX_SEGMENTS + 1)
    expect(catenary([0, 0], [10, 0], 2, 2.6)).toHaveLength(4)
  })

  it("stays finite at the extremes: a hair of sag over a huge span, a huge sag over a hair", () => {
    for (const p of [catenary([0, 0], [1e5, 0], 1e-3, 64), catenary([0, 0], [1e-3, 0], 1e4, 64), catenary([0, 0], [1, -1e5], 1, 64)])
      for (const [x, y] of p) {
        expect(Number.isFinite(x)).toBe(true)
        expect(Number.isFinite(y)).toBe(true)
      }
  })
})

describe("catenaryAt and catenaryPath", () => {
  it("interpolates along the samples and holds the anchors' heights outside them", () => {
    const p: Pt[] = [
      [0, 0],
      [10, 10],
      [20, 0],
    ]
    expect(catenaryAt(p, 5)).toBe(5)
    expect(catenaryAt(p, 15)).toBe(5)
    expect(catenaryAt(p, -100)).toBe(0)
    expect(catenaryAt(p, 100)).toBe(0)
    // Points running right to left work the same.
    expect(catenaryAt([...p].reverse(), 5)).toBe(5)
    expect(catenaryAt([], 5)).toBeNaN()
    expect(catenaryAt([[3, 4]], 9)).toBe(4)
  })

  it("writes path data at one decimal", () => {
    expect(catenaryPath([[0, 0], [10.04, 3.26], [20, 0]])).toBe("M0,0L10,3.3L20,0")
    expect(catenaryPath([])).toBe("")
  })
})
