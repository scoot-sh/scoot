import { describe, expect, it } from "vitest"
import { contrastRatio, hexToOklch } from "../src/tokens/color"
import { activeGaps } from "../src/tokens/lab-ext"
import { appAccent, cardColors, deepAccent, fnv1a, HEADER_CARD } from "../src/tokens/notify"
import { minimap } from "../src/scene/layout"

describe("header-first notification card", () => {
  it("hashes app names with 32-bit FNV-1a", () => {
    expect(fnv1a("")).toBe(0x811c9dc5)
    expect(fnv1a("a")).toBe(0xe40c292c)
    expect(fnv1a("foobar")).toBe(0xbf9cf968)
  })

  it("gives each app a stable OKLCH accent at L 0.64, C 0.13", () => {
    const a = appAccent("Firefox")
    expect(appAccent("Firefox")).toBe(a)
    expect(appAccent("foot")).not.toBe(a)
    const o = hexToOklch(a)
    expect(o.l).toBeCloseTo(0.64, 1)
    expect(Math.abs(o.h - (fnv1a("Firefox") % 360))).toBeLessThan(3)
  })

  it("deepens an accent until white text on it reaches 4.5:1", () => {
    for (const app of ["foot", "Firefox", "Screenshot", "Messages"]) expect(contrastRatio("#ffffff", deepAccent(appAccent(app)))).toBeGreaterThanOrEqual(4.5)
  })

  it("resolves its roles as opaque colors over the fill, faint at 3:1 or more", () => {
    for (const [fill, fg, dim] of [
      ["#262524", "#ece8e1", "#9a948b"],
      ["#ffffff", "#1f1d1a", "#6f6a63"],
    ] as const) {
      const c = cardColors(fill, fg, dim)
      expect(contrastRatio(c.faint, fill)).toBeGreaterThanOrEqual(3)
      expect(contrastRatio(c.faint, fill)).toBeLessThan(contrastRatio(dim, fill) + 1e-9)
      expect(contrastRatio(c.hairline, fill)).toBeLessThan(1.3)
      expect(contrastRatio(c.track, fill)).toBeGreaterThan(contrastRatio(c.hairline, fill))
    }
  })

  it("keeps the spec's geometry", () => {
    expect(HEADER_CARD).toMatchObject({ width: 400, radius: 20, padding: 16, header: 20 })
    expect(HEADER_CARD.title).toEqual({ size: 13, line: 20 })
    expect(HEADER_CARD.enter).toMatchObject({ offset: 48, scale: 0.97 })
  })
})

describe("column minimap", () => {
  it("keeps column proportions and marks the focused one", () => {
    const m = minimap([600, 900, 1200], 16, 0, 1888, 1, 60)
    expect(m.cols).toHaveLength(3)
    expect(m.cols[1]!.focused).toBe(true)
    expect(m.cols[2]!.w).toBeGreaterThan(m.cols[1]!.w)
    expect(m.cols[1]!.w).toBeGreaterThan(m.cols[0]!.w)
    expect(m.width).toBeLessThanOrEqual(62)
  })

  it("draws the viewport over the strip, moving with the scroll", () => {
    const a = minimap([900, 900, 900], 16, 0, 1888, 0, 60)
    const b = minimap([900, 900, 900], 16, 932, 1888, 2, 60)
    expect(a.viewport.x).toBe(0)
    expect(b.viewport.x).toBeGreaterThan(0)
    expect(b.viewport.x + b.viewport.w).toBeLessThanOrEqual(b.width)
  })

  it("is empty-safe and gives tiny columns a visible width", () => {
    expect(minimap([], 16, 0, 1888, 0, 60).cols).toEqual([])
    const m = minimap([1, 1800], 16, 0, 1888, 0, 60)
    expect(m.cols[0]!.w).toBeGreaterThanOrEqual(3)
  })
})

describe("signature tokens", () => {
  it("switch on their gaps", () => {
    const ids = activeGaps({ minimap: true, parallax: 0.15, "ring-glow": 0.3, "notify-origin": true, "agent-color": "#7aa7ff", "launcher-style": "spotlight", "notify-card": "header", "color-emoji": true })
    expect(ids.sort()).toEqual(
      ["agent-presence", "color-emoji", "column-minimap", "notify-header-card", "notify-origin", "ring-glow", "spotlight-launcher", "wallpaper-parallax"].sort(),
    )
    expect(activeGaps({ "launcher-style": "native", "notify-card": "native", parallax: 0 })).toEqual([])
  })
})
