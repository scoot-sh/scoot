// The look picker's twin: its numbers are scootlaunch's own (read from
// blood/scootlaunch/looks), its layout is a 1080p pane's, its inks hold 4.5:1 for every shipped look, and its model
// moves as the program's does.
import { describe, expect, it } from "vitest"
import { constant, drawn, native } from "./native"
import { contrastRatio, mix } from "../src/tokens/color"
import { PRESETS } from "../src/tokens/presets"
import { resolveLook } from "../src/tokens/resolve"
import { worstOverAnyWallpaper } from "../src/tokens/wallpaper-contrast"
import * as G from "../src/scene/picker/geometry"
import { FIELD_MIX, HAIRLINE_ALPHA, LIFT_ALPHA, SEL_MIX, pickerInks } from "../src/scene/picker/inks"
import { allLooks, clampIndex, filtered, matches, wallpapersFor } from "../src/scene/picker/model"

const place = "scootlaunch/looks/place.blood"
const paint = "scootlaunch/looks/paint.blood"
const inksOf = "scootlaunch/looks/inks.blood"

describe("picker geometry", () => {
  it("pins every constant to place.blood and paint.blood", () => {
    for (const [mine, theirs] of [["HEAD_H", "HEAD"], ["HEAD_GAP", "UNDER_HEAD"], ["COL_PAD", "INSET"], ["COL_MIN", "LEAST"], ["COL_MAX", "MOST"], ["NAME_H", "NAME"], ["LINE_H", "LINE"], ["DESC_LINES", "WORD_LINES"], ["ROW_H", "ROW"], ["ROW_GAP", "ROW_GAP"], ["ROWS", "ROWS"], ["MINI_W", "MINI_W"], ["MINI_H", "MINI_H"]] as const)
      expect(G[mine], mine).toBe(constant(place, theirs))
    for (const [mine, theirs] of [["TITLE_PX", "TITLE"], ["NAME_PX", "NAMES"], ["BODY_PX", "BODY"], ["KBD_PX", "KEYS"]] as const) expect(G[mine], mine).toBe(constant(paint, theirs))
    expect(native(place)).toContain("pub const GAP: i64 = scootui.draw.measure.GAP\npub const PAD: i64 = scootui.draw.measure.PAD\n")
    expect(G.COL_GAP).toBe(constant("scootui/draw/measure.blood", "GAP"))
    expect(G.COL_PERMILLE).toBe(drawn(place, "std.num.clamp(width * # / 1000, LEAST, MOST)"))
    expect(G.FIELD_X).toBe(drawn(place, "Rect { x: PAD + #, y: PAD + 1"))
    expect(G.FIELD_W).toBe(drawn(place, "w: std.num.min(#, std.num.max(p.width - 2 * PAD - "))
    expect(G.FIELD_H).toBe(drawn(place, "0)), h: # }"))
    expect(G.COUNT_X).toBe(drawn(paint, "left + p.px(PAD + #), mid"))
  })
  it("pins the chips and hints to paint.blood", () => {
    const chip = "let (mid, pad, gap, high) = (p.head_mid(), p.px(6), p.px(4), p.px(18))"
    expect(G.CHIP_PAD).toBe(drawn(paint, chip.replace("6", "#")))
    expect(G.CHIP_GAP).toBe(drawn(paint, chip.replace("4", "#")))
    expect(G.CHIP_H).toBe(drawn(paint, chip.replace("18", "#")))
    expect(G.CHIP_RADIUS).toBe(drawn(paint, "w, h: high }, p.px(#)), scootui.draw.layer.solid(p.inks.field))"))
    expect(G.CHIP_LABEL_GAP).toBe(drawn(paint, "std.bytes.of_str(h.says), body) + p.px(#) - gap"))
    expect(G.CHIP_LABEL_GAP).toBe(drawn(paint, "body, x + p.px(#) - gap, mid"))
    expect(G.HINT_GAP).toBe(drawn(paint, "end -= width + p.px(#)"))
    const source = native(paint)
    for (const [keys, label] of G.HINTS) expect(source).toContain(`Hint { keys: ["${keys[0]}", "${keys[1] ?? ""}"], says: "${label}" }`)
    for (const text of ["Type to filter", "Own wallpaper", "Current"]) expect(source).toContain(`"${text}"`)
  })
  it("lays out a 1080p pane with the native numbers", () => {
    const g = G.geometry({ paneWidth: 1896, aspect: [16, 9], maxHeight: 2000, shown: 8, focus: 0, wallpapers: 8, wall: 0 })
    expect(g.colW).toBe(255)
    expect([g.thumbW, g.thumbH]).toEqual([243, 137])
    expect(g.rows).toBe(3)
    expect(g.colH).toBe(6 + 137 + 8 + 20 + 4 + 32 + 8 + 3 * 36 + 2 * 4 + 6)
    expect(g.height).toBe(2 * 16 + 32 + 12 + g.colH)
    expect(g.stripY).toBe(60)
  })
  it("centers few columns and keeps the focus in view among many", () => {
    for (let focus = 0; focus < 20; focus++) {
      const g = G.geometry({ paneWidth: 1896, aspect: [16, 9], maxHeight: 2000, shown: 20, focus, wallpapers: 20, wall: 0 })
      const x = G.columnX(g, focus)
      expect(x).toBeGreaterThanOrEqual(16)
      expect(x + g.colW).toBeLessThanOrEqual(1896 - 16)
    }
    const short = G.geometry({ paneWidth: 1896, aspect: [16, 9], maxHeight: 300, shown: 8, focus: 0, wallpapers: 8, wall: 0 })
    expect(short.rows).toBe(1)
    const scrolled = G.geometry({ paneWidth: 1896, aspect: [16, 9], maxHeight: 2000, shown: 8, focus: 2, wallpapers: 8, wall: 6 })
    expect(scrolled.firstRow).toBe(5)
  })
})

describe("picker inks", () => {
  it("pins its mixes to inks.blood", () => {
    expect(FIELD_MIX).toBe(drawn(inksOf, "let (field, chosen) = (scootui.draw.geom.mix(surface, words, #), "))
    expect(SEL_MIX).toBe(drawn(inksOf, ", scootui.draw.geom.mix(surface, words, #))"))
    expect(LIFT_ALPHA).toBe(constant(inksOf, "LIFT"))
    expect(HAIRLINE_ALPHA).toBe(constant(inksOf, "HAIR"))
  })
  it("reads at 4.5:1 over any wallpaper, on the field and on the lift, under every shipped look", () => {
    expect(PRESETS.length).toBeGreaterThan(0)
    for (const p of PRESETS) {
      const c = resolveLook(p.look).palette
      const inks = pickerInks(c)
      expect(inks.tint).toBeGreaterThanOrEqual(204)
      for (const ink of [c.foreground, inks.quiet]) {
        const [worst, ground] = worstOverAnyWallpaper(ink, c.surface, inks.tint / 255)
        expect(worst, `${p.name} ${ink}`).toBeGreaterThanOrEqual(4.5)
        expect(contrastRatio(ink, inks.field), `${p.name} on the field`).toBeGreaterThanOrEqual(4.5)
        expect(contrastRatio(ink, mix(ground, c.foreground, LIFT_ALPHA)), `${p.name} on the lift`).toBeGreaterThanOrEqual(4.5)
      }
    }
  })
})

describe("picker tint", () => {
  it("holds the foreground on a focused column's lift", () => {
    const inks = pickerInks({ surface: "#524348", foreground: "#ffffff", dim: "#524348" })
    expect(inks.tint).toBe(205)
    const [, ground] = worstOverAnyWallpaper("#ffffff", "#524348", inks.tint / 255)
    expect(contrastRatio("#ffffff", mix(ground, "#ffffff", LIFT_ALPHA))).toBeGreaterThanOrEqual(4.5)
  })
  it("lets as much of the wallpaper through under the shipped looks as native", () => {
    expect(pickerInks({ surface: "#1c1a22", foreground: "#f1efea", dim: "#948f9c" }).tint).toBe(238)
    expect(pickerInks({ surface: "#fcfafc", foreground: "#241f33", dim: "#6c6577" }).tint).toBe(236)
  })
})

describe("picker model", () => {
  it("lists the shipped looks in the catalog's order: by name", () => {
    const names = allLooks().map((l) => l.name)
    expect(names).toEqual([...names].sort())
    expect(names.length).toBe(PRESETS.filter((p) => p.origin === "shipped").length)
  })
  it("matches a case-blind subsequence of the name or title", () => {
    const l = { name: "misty-ink", title: "Misty Ink" }
    for (const yes of ["", "  ", "mi", "MI", "ink", "m-i"]) expect(matches(l, yes), yes).toBe(true)
    for (const no of ["x", "inkm"]) expect(matches(l, no), no).toBe(false)
    expect(filtered("zzz")).toEqual([])
  })
  it("offers every look's wallpaper, its own first", () => {
    for (const l of allLooks()) {
      const w = wallpapersFor(l)
      expect(w[0]!.from).toBe(l.name)
      expect(new Set(w.map((x) => x.from)).size).toBe(allLooks().length)
    }
    expect(clampIndex(-1, 8)).toBe(0)
    expect(clampIndex(9, 8)).toBe(7)
    expect(clampIndex(3, 0)).toBe(0)
  })
})
