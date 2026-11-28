import { describe, expect, it } from "vitest"
import { apca, contrastRatio, gradientStops, hexToOklch, isHex, luminance, mix, oklchToHex } from "../src/tokens/color"

describe("color", () => {
  it("accepts exactly #rrggbb, either case", () => {
    expect(isHex("#0E0E0E")).toBe(true)
    expect(isHex("#abcdef")).toBe(true)
    expect(isHex("#abc")).toBe(false)
    expect(isHex("#abcdef80")).toBe(false)
    expect(isHex("red")).toBe(false)
  })

  it("WCAG ratio is 21 for black on white and 1 for equal colors", () => {
    expect(contrastRatio("#000000", "#ffffff")).toBeCloseTo(21, 5)
    expect(contrastRatio("#777777", "#777777")).toBe(1)
    expect(luminance("#ffffff")).toBeCloseTo(1, 6)
  })

  it("APCA matches the reference extremes", () => {
    expect(apca("#000000", "#ffffff")).toBeCloseTo(106.04, 1)
    expect(apca("#ffffff", "#000000")).toBeCloseTo(-107.88, 1)
    expect(apca("#888888", "#888888")).toBe(0)
  })

  it("mix uses scootui's integer rounding", () => {
    // (0x10·229 + 255·26 + 127) / 255 = 40.87 → 40 (0x28)
    expect(mix("#101010", "#ffffff", 26)).toBe("#282828")
    expect(mix("#123456", "#ffffff", 0)).toBe("#123456")
    expect(mix("#123456", "#000000", 255)).toBe("#000000")
  })

  it("gradient fill lightens dark surfaces and darkens light ones", () => {
    const [top, bottom] = gradientStops("#0e0e0e")
    expect(top).toBe(mix("#0e0e0e", "#ffffff", 26))
    expect(bottom).toBe("#0e0e0e")
    const [t2, b2] = gradientStops("#fcfbfb")
    expect(t2).toBe("#fcfbfb")
    expect(b2).toBe(mix("#fcfbfb", "#000000", 20))
  })

  it("OKLCH round-trips sRGB colors", () => {
    for (const hex of ["#e57f29", "#2b3648", "#fcfbfb", "#31a9e5", "#000000", "#ffffff"]) {
      expect(oklchToHex(hexToOklch(hex))).toBe(hex)
    }
  })

  it("gamut-maps out-of-range chroma instead of clipping hue", () => {
    const hex = oklchToHex({ l: 0.7, c: 0.5, h: 150 })
    expect(isHex(hex)).toBe(true)
    expect(Math.abs(hexToOklch(hex).h - 150)).toBeLessThan(3)
  })
})
