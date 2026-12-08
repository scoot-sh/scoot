import { describe, expect, it } from "vitest"
import { GAP_BY_ID } from "../src/fidelity"
import { contrastRatio, hexToOklch } from "../src/tokens/color"
import { activeGaps, gapOf, innerRadius, LAB_LEAF_BY_KEY, leafTouches, validateLab } from "../src/tokens/lab-ext"
import { accentFromGradient, sampleGradient, type Stop } from "../src/tokens/wallpaper"

describe("value-dependent gaps", () => {
  it("glass picks backdrop-blur when live and wallpaper-preblur when baked", () => {
    expect(activeGaps({ glass: "live" })).toEqual(["backdrop-blur"])
    expect(activeGaps({ glass: "baked" })).toEqual(["wallpaper-preblur"])
    expect(activeGaps({ glass: "none" })).toEqual([])
  })

  it("bar-shape and workspace-style are native now: no gap, no leaf", () => {
    expect(activeGaps({ ["bar-shape" as never]: "islands" })).toEqual([])
    expect(validateLab({ ["workspace-style" as never]: "underline" })).not.toEqual([])
  })

  it("notify-direction is a native presentation switch: no gap", () => {
    expect(activeGaps({ "notify-direction": "tether" })).toEqual([])
    expect(activeGaps({ "notify-direction": "deck" })).toEqual([])
    expect(gapOf(LAB_LEAF_BY_KEY.get("notify-direction")!, "tether")).toBe(null)
  })

  it("corners and concentric switch on their gaps", () => {
    expect(activeGaps({ corners: "continuous", concentric: true }).sort()).toEqual(["concentric-radii", "continuous-corners"])
    expect(activeGaps({ corners: "circular", concentric: false })).toEqual([])
  })

  it("every gap a leaf can switch on is a known gap", () => {
    for (const leaf of LAB_LEAF_BY_KEY.values()) {
      if (leaf.gap !== undefined) expect(GAP_BY_ID.has(leaf.gap), leaf.key).toBe(true)
      for (const id of Object.values(leaf.gapByValue ?? {})) expect(GAP_BY_ID.has(id), `${leaf.key}=${id}`).toBe(true)
    }
  })

  it("gapOf and leafTouches agree", () => {
    const glass = LAB_LEAF_BY_KEY.get("glass")!
    expect(gapOf(glass, "baked")).toBe("wallpaper-preblur")
    expect(gapOf(glass, "live")).toBe("backdrop-blur")
    expect(leafTouches(glass, "wallpaper-preblur")).toBe(true)
    expect(leafTouches(glass, "hairline")).toBe(false)
  })

  it("validates the new enum values and refuses unknown ones", () => {
    expect(validateLab({ glass: "baked", corners: "continuous", concentric: true })).toEqual([])
    expect(validateLab({ corners: "squircle" as never })).toEqual(["lab.corners: must be one of circular, continuous"])
  })
})

describe("innerRadius", () => {
  it("is the outer radius minus the inset", () => {
    expect(innerRadius(20, 12)).toBe(8)
  })
  it("never goes below the floor or zero", () => {
    expect(innerRadius(8, 12)).toBe(0)
    expect(innerRadius(8, 12, Infinity, 4)).toBe(4)
  })
  it("is clamped to half the inner shape's smaller side", () => {
    expect(innerRadius(40, 4, 20)).toBe(10)
  })
})

describe("gradient accents", () => {
  const stops: Stop[] = [
    [0, "#cbb4fd"],
    [0.5, "#fd8c5f"],
    [1, "#d9ae5a"],
  ]

  it("samples the stops exactly at their offsets and clamps outside", () => {
    expect(sampleGradient(stops, 0)).toBe("#cbb4fd")
    expect(sampleGradient(stops, 0.5)).toBe("#fd8c5f")
    expect(sampleGradient(stops, 1)).toBe("#d9ae5a")
    expect(sampleGradient(stops, -1)).toBe("#cbb4fd")
    expect(sampleGradient(stops, 2)).toBe("#d9ae5a")
  })

  it("accepts unsorted stops", () => {
    expect(sampleGradient([...stops].reverse(), 0.5)).toBe("#fd8c5f")
  })

  it("picks the most chromatic color of the gradient", () => {
    const a = accentFromGradient(stops, "#141615")
    expect(a).toBe("#fd8c5f")
    for (let i = 0; i <= 20; i++) expect(hexToOklch(sampleGradient(stops, i / 20)).c).toBeLessThanOrEqual(hexToOklch(a).c + 1e-6)
  })

  it("pushes the pick to the contrast floor on a field it would not reach", () => {
    const a = accentFromGradient(stops, "#f4f2ee", 3)
    expect(contrastRatio(a, "#f4f2ee")).toBeGreaterThanOrEqual(3)
    expect(Math.abs(hexToOklch(a).h - hexToOklch("#fd8c5f").h)).toBeLessThan(8)
  })

  it("refuses an empty gradient", () => {
    expect(() => sampleGradient([], 0.5)).toThrow()
  })
})

describe("round-2 lab tokens", () => {
  it("window-glass switches on its gap only when baked; its alpha is a modifier", () => {
    expect(activeGaps({ "window-glass": "baked" })).toEqual(["window-glass"])
    expect(activeGaps({ "window-glass": "none", "window-glass-alpha": 0.8 })).toEqual([])
    expect(validateLab({ "window-glass-alpha": 0.1 })).toEqual(["lab.window-glass-alpha: must be 0.3 to 1"])
  })
  it("wallpaper-scene takes a valid scene spec and switches on procedural-wallpaper", () => {
    const spec = { version: 1, seed: 1, grain: 0, horizon: 0.7, pin: {}, layers: [{ type: "sky" }] }
    expect(validateLab({ "wallpaper-scene": spec as never })).toEqual([])
    expect(activeGaps({ "wallpaper-scene": spec as never })).toEqual(["procedural-wallpaper"])
    expect(validateLab({ "wallpaper-scene": { version: 1, layers: [] } as never })[0]).toContain("not a valid scene spec")
  })
})
