import { describe, expect, it } from "vitest"
import { contrastRatio } from "../src/tokens/color"
import { scootPairs } from "../src/tokens/contrast"
import { resolveLook } from "../src/tokens/resolve"
import { generateFromSeeds } from "../src/tokens/seeds"
import { validateLook } from "../src/tokens/validate"
import { clampRadius, clampRing, columnWidth, distribute, scrollIntoView, staircaseClip, usableArea } from "../src/scene/layout"
import { bounced, spring, SPRING_TABLE } from "../src/scene/motion"

describe("seed generator", () => {
  const cases = [
    { base: "#0e0e0e", accent: "#e57f29" },
    { base: "#08090a", accent: "#7170ff" },
    { base: "#fffcf0", accent: "#205ea6" },
    { base: "#2b3648", accent: "#ffa45c" },
    { base: "#f7f7f4", accent: "#f54e00" },
    { base: "#020618", accent: "#00dc82" },
  ]
  for (const seed of cases)
    for (const contrast of [30, 65, 100])
      it(`${seed.base}/${seed.accent} @${contrast} passes every refusing pair`, () => {
        const { look } = generateFromSeeds({ ...seed, contrast })
        expect(validateLook(look)).toEqual([])
        for (const pair of scootPairs(resolveLook(look), look).filter((p) => p.refuses)) expect(pair.passWcag, `${pair.name} ${pair.ratio}`).toBe(true)
      })

  it("polarity follows the base", () => {
    expect(generateFromSeeds({ base: "#fffcf0", accent: "#205ea6", contrast: 60 }).look.polarity).toBe("light")
    expect(generateFromSeeds({ base: "#101010", accent: "#205ea6", contrast: 60 }).look.polarity).toBe("dark")
  })

  it("more contrast means more foreground contrast", () => {
    const lo = generateFromSeeds({ base: "#1a1b26", accent: "#7aa2f7", contrast: 30 }).look.palette
    const hi = generateFromSeeds({ base: "#1a1b26", accent: "#7aa2f7", contrast: 100 }).look.palette
    expect(contrastRatio(hi.foreground!, hi.background!)).toBeGreaterThan(contrastRatio(lo.foreground!, lo.background!))
  })

  it("surfaces step away from the base", () => {
    const { surfaces } = generateFromSeeds({ base: "#101010", accent: "#e57f29", contrast: 60 })
    expect(contrastRatio(surfaces[2], "#101010")).toBeGreaterThan(contrastRatio(surfaces[0], "#101010"))
  })
})

describe("layout (scoot-core math)", () => {
  it("two half columns fill a 1920 output with gap 20 like the preview", () => {
    const area = usableArea({ w: 1920, h: 1080 }, 20, { edge: "top", exclusive: 48 })
    expect(area).toEqual({ x: 20, y: 68, w: 1880, h: 992 })
    expect(columnWidth(area.w, 20, 0.5)).toBe(930)
    // thirds round: (1880+20)/3 = 633.3 → 633 − 20 = 613
    expect(columnWidth(1880, 20, 1 / 3)).toBe(613)
  })
  it("distributes heights with remainders first", () => {
    expect(distribute(101, 2, 10)).toEqual([46, 45])
    expect(distribute(100, 1, 10)).toEqual([100])
    expect(distribute(100, 0, 10)).toEqual([])
  })
  it("scrolls the minimum to show the focused column, clamped", () => {
    const widths = [930, 930, 1247]
    expect(scrollIntoView(0, widths, 20, 0, 1880)).toBe(0)
    expect(scrollIntoView(0, widths, 20, 2, 1880)).toBe(1900 + 1247 - 1880)
    expect(scrollIntoView(5000, widths, 20, 0, 1880)).toBe(0)
    expect(scrollIntoView(0, [], 20, 0, 1880)).toBe(0)
  })
  it("clamps ring to half the gap and radius to half the side", () => {
    expect(clampRing(3, 4)).toBe(2)
    expect(clampRing(2, 20)).toBe(2)
    expect(clampRadius(14, 20, 400)).toBe(10)
  })
  it("staircase clip is none for radius ≤ 1", () => {
    expect(staircaseClip(100, 100, 1)).toBe("none")
    expect(staircaseClip(100, 100, 6).startsWith("polygon(")).toBe(true)
  })
})

describe("motion", () => {
  it("uses the 65-entry baked spring with pinned ends", () => {
    expect(SPRING_TABLE).toHaveLength(65)
    expect(spring(0)).toBe(0)
    expect(spring(1)).toBe(1)
    expect(Math.max(...SPRING_TABLE)).toBeCloseTo(1.094775, 6)
  })
  it("bounce 0 is ease-out, 1 is the spring", () => {
    expect(bounced(0.5, 0)).toBeCloseTo(1 - 0.5 ** 3, 6)
    expect(bounced(0.5, 1)).toBeCloseTo(spring(0.5), 6)
  })
})
