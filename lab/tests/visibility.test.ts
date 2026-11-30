// The layouts scoot's default config gives a workspace, and how much of a
// focal subject a layout leaves showing (scene/visibility.ts).
import { describe, expect, it } from "vitest"
import { coverOf, defaultLayouts, openShare, subjectShown } from "../src/scene/visibility"
import { defaultDesktop } from "../src/tokens/desktop"

const out = { w: 1920, h: 1080 }
const bar = { edge: "top" as const, exclusive: 28 }

describe("default layouts", () => {
  it("are scoot-core's defaults: gap 12, new columns at 1/2", () => {
    // crates/scoot-core/src/config.rs Config::default.
    expect(defaultDesktop().layout).toEqual({ gap: 12, columnWidths: [1 / 3, 1 / 2, 2 / 3], defaultColumn: 1 })
  })
  it("lays one and two default columns from the left edge, full height, under the bar", () => {
    const [empty, one, two] = defaultLayouts(out, bar, defaultDesktop().layout)
    expect(empty).toMatchObject({ name: "empty", windows: [], fills: false })
    // usable 1896 wide at x 12; round((1896 + 12) * 0.5) - 12 = 942.
    expect(one!.windows).toEqual([{ x: 12, y: 40, w: 942, h: 1028 }])
    expect(one!.fills).toBe(false)
    expect(two!.windows).toEqual([
      { x: 12, y: 40, w: 942, h: 1028 },
      { x: 966, y: 40, w: 942, h: 1028 },
    ])
    expect(two!.fills).toBe(true)
    expect(one!.label).toContain("1/2 column")
  })
  it("follows a bottom bar, no bar, a 1/3 default and a zero gap", () => {
    const bottom = defaultLayouts(out, { edge: "bottom", exclusive: 30 }, defaultDesktop().layout)[1]!.windows[0]!
    expect(bottom.y).toBe(12)
    expect(bottom.y + bottom.h).toBe(1080 - 30 - 12)
    const narrow = defaultLayouts(out, null, { gap: 0, columnWidths: [1 / 3, 1 / 2], defaultColumn: 0 })
    expect(narrow[2]!.windows.map((r) => [r.x, r.w])).toEqual([[0, 640], [640, 640]])
    expect(narrow[2]!.fills).toBe(false)
    expect(narrow[1]!.label).toContain("1/3 column")
    // An out-of-range default column falls back to the first width.
    expect(defaultLayouts(out, null, { gap: 12, columnWidths: [1 / 3], defaultColumn: 7 })[1]!.windows[0]!.w).toBe(Math.round((1896 + 12) / 3) - 12)
  })
})

describe("what a layout leaves showing", () => {
  const [empty, one, two] = defaultLayouts(out, bar, defaultDesktop().layout).map((l) => coverOf(out, 40, l.windows))
  it("covers the bar band, windows and off-screen points", () => {
    expect(empty!(500, 20)).toBe("bar")
    expect(empty!(500, 500)).toBeNull()
    expect(empty!(-1, 500)).toBe("off-screen")
    expect(empty!(1920, 500)).toBe("off-screen")
    expect(one!(500, 500)).toBe("window")
    expect(one!(960, 500)).toBeNull()
    expect(coverOf(out, 0, [], [{ name: "notifications", rect: { x: 0, y: 0, w: 10, h: 10 } }])(5, 5)).toBe("notifications")
  })
  it("reports a subject cut in half by a window edge by how much shows", () => {
    // A sun of radius 195 centered on the one-window column's right edge.
    const cut = subjectShown({ x: 954, y: 500, half: 195 }, one!)
    expect(cut.shown).toBeGreaterThan(0.3)
    expect(cut.shown).toBeLessThan(0.7)
    expect(subjectShown({ x: 1600, y: 500, half: 195 }, one!)).toEqual({ shown: 1, visible: true, covered_by: null })
    expect(subjectShown({ x: 320, y: 500, half: 195 }, one!)).toEqual({ shown: 0, visible: false, covered_by: "window" })
    // Its center showing (in the gap between two columns) is not enough
    // when the rest of it is covered.
    expect(two!(960, 500)).toBeNull()
    expect(subjectShown({ x: 960, y: 500, half: 400 }, two!)).toEqual({ shown: 0.11, visible: false, covered_by: "window" })
  })
  it("judges a subject the output edge crops on its on-screen part only", () => {
    // A sun centered on the right edge: its left half is on screen and open.
    expect(subjectShown({ x: 1919, y: 500, half: 200 }, empty!)).toEqual({ shown: 1, visible: true, covered_by: null })
    // Cropped by the left edge and covered by the first window where it is on screen.
    // (x 0 is the 12 px gap left of the column: 1 of the 5 on-screen samples.)
    expect(subjectShown({ x: 0, y: 500, half: 200 }, one!)).toEqual({ shown: 0.2, visible: false, covered_by: "window" })
    // Entirely off the output.
    expect(subjectShown({ x: 3000, y: 500, half: 100 }, empty!)).toEqual({ shown: 0, visible: false, covered_by: "off-screen" })
  })
  it("never counts a subject whose center is off the output, whatever edge shows", () => {
    // Left: centers at -150 and -190 with 50 px and a 10 px sliver on screen, all uncovered.
    expect(subjectShown({ x: -150, y: 500, half: 200 }, empty!)).toEqual({ shown: 1, visible: false, covered_by: "off-screen" })
    expect(subjectShown({ x: -190, y: 500, half: 200 }, empty!)).toEqual({ shown: 1, visible: false, covered_by: "off-screen" })
    // Right: the same past the right edge.
    expect(subjectShown({ x: 1920 + 150, y: 500, half: 200 }, empty!)).toEqual({ shown: 1, visible: false, covered_by: "off-screen" })
    expect(subjectShown({ x: 1920 + 190, y: 500, half: 200 }, empty!)).toEqual({ shown: 1, visible: false, covered_by: "off-screen" })
    // Below the output, though its x is on it.
    expect(subjectShown({ x: 960, y: 1200, half: 200 }, empty!)).toEqual({ shown: 0, visible: false, covered_by: "off-screen" })
  })
  it("treats a zero, negative or non-finite half-width as the center point", () => {
    for (const half of [0, -5, Number.NaN, Infinity]) {
      expect(subjectShown({ x: 1600, y: 500, half }, one!).shown).toBe(1)
      expect(subjectShown({ x: 300, y: 500, half }, one!).shown).toBe(0)
    }
  })
  it("measures the open share: most of an empty workspace, half with one window, only gaps with two", () => {
    expect(openShare(out, empty!)).toBeGreaterThan(0.9)
    expect(openShare(out, one!)).toBeGreaterThan(0.45)
    expect(openShare(out, one!)).toBeLessThan(0.55)
    expect(openShare(out, two!)).toBeLessThan(0.1)
  })
})
