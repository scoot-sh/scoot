// CIELAB and CIEDE2000 against the published reference values.
import { describe, expect, it } from "vitest"
import { ciede2000, deltaE2000, hexToLab } from "../src/tokens/delta-e"

describe("CIELAB", () => {
  it("white is L 100 with no chroma, black is L 0", () => {
    const w = hexToLab("#ffffff")
    expect(w[0]).toBeCloseTo(100, 2)
    expect(Math.abs(w[1])).toBeLessThan(0.01)
    expect(Math.abs(w[2])).toBeLessThan(0.01)
    expect(hexToLab("#000000")[0]).toBeCloseTo(0, 6)
  })
  it("sRGB red lands where the standard puts it", () => {
    const [l, a, b] = hexToLab("#ff0000")
    expect(l).toBeCloseTo(53.24, 1)
    expect(a).toBeCloseTo(80.09, 1)
    expect(b).toBeCloseTo(67.2, 1)
  })
})

describe("CIEDE2000", () => {
  // Sharma, Wu and Dalal (2005), table 1.
  const cases: [number[], number[], number][] = [
    [[50, 2.6772, -79.7751], [50, 0, -82.7485], 2.0425],
    [[50, 3.1571, -77.2803], [50, 0, -82.7485], 2.8615],
    [[50, 0, 0], [50, -1, 2], 2.3669],
    [[50, 2.49, -0.001], [50, -2.49, 0.0009], 7.1792],
    [[50, 2.5, 0], [73, 25, -18], 27.1492],
    [[60.2574, -34.0099, 36.2677], [60.4626, -34.1751, 39.4387], 1.2644],
    [[22.7233, 20.0904, -46.694], [23.0331, 14.973, -42.5619], 2.0373],
    [[2.0776, 0.0795, -1.135], [0.9033, -0.0636, -0.5514], 0.9082],
  ]
  it("matches the reference pairs to 4 decimals", () => {
    for (const [p, q, want] of cases) {
      expect(ciede2000(p[0]!, p[1]!, p[2]!, q[0]!, q[1]!, q[2]!)).toBeCloseTo(want, 4)
      // Symmetric.
      expect(ciede2000(q[0]!, q[1]!, q[2]!, p[0]!, p[1]!, p[2]!)).toBeCloseTo(want, 4)
    }
  })
  it("is 0 for one color and grows with the difference", () => {
    expect(deltaE2000("#336699", "#336699")).toBe(0)
    const near = deltaE2000("#336699", "#34679a")
    const far = deltaE2000("#336699", "#996633")
    expect(near).toBeGreaterThan(0)
    expect(near).toBeLessThan(1)
    expect(far).toBeGreaterThan(30)
  })
})
