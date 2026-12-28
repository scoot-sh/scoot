// The look picker's twin: its numbers are scootlaunch's own (read from
// crates/scootlaunch/src/looks/*.rs), its layout matches the native tests'
// expectations, its inks hold 4.5:1 for every shipped look, and its model
// moves as the native one does.
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { describe, expect, it } from "vitest"
import { contrastRatio, mix } from "../src/tokens/color"
import { PRESETS } from "../src/tokens/presets"
import { resolveLook } from "../src/tokens/resolve"
import { worstOverAnyWallpaper } from "../src/tokens/wallpaper-contrast"
import * as G from "../src/scene/picker/geometry"
import { FIELD_MIX, HAIRLINE_ALPHA, LIFT_ALPHA, SEL_MIX, pickerInks } from "../src/scene/picker/inks"
import { allLooks, clampIndex, filtered, matches, wallpapersFor } from "../src/scene/picker/model"

const crate = join(__dirname, "../../crates/scootlaunch/src/looks")
const rust = (file: string) => readFileSync(join(crate, file), "utf8")
/** `pub const NAME: TYPE = VALUE;` from a Rust file, as a number. */
function rustConst(text: string, name: string): number {
  const m = text.match(new RegExp(`pub const ${name}: \\w+ = ([^;]+);`))
  if (!m) throw new Error(`no ${name}`)
  const v = m[1]!.trim()
  if (v === "GAP") return 12
  return Number(v)
}

describe("picker geometry", () => {
  const geometryRs = rust("geometry.rs")
  it("pins every constant to geometry.rs", () => {
    for (const name of ["HEAD_H", "HEAD_GAP", "COL_PAD", "COL_GAP", "COL_PERMILLE", "COL_MIN", "COL_MAX", "NAME_H", "LINE_H", "DESC_LINES", "ROW_H", "ROW_GAP", "ROWS", "MINI_W", "MINI_H", "FIELD_X", "FIELD_W", "FIELD_H", "COUNT_X", "TITLE_PX", "NAME_PX", "BODY_PX", "KBD_PX"]) {
      expect((G as unknown as Record<string, number>)[name], name).toBe(rustConst(geometryRs, name))
    }
  })
  it("pins the chips and hints to paint.rs", () => {
    const paintRs = rust("paint.rs")
    for (const name of ["CHIP_H", "CHIP_PAD", "CHIP_GAP", "CHIP_LABEL_GAP", "HINT_GAP", "CHIP_RADIUS"]) {
      expect((G as unknown as Record<string, number>)[name], name).toBe(rustConst(paintRs, name))
    }
    for (const [keys, label] of G.HINTS) expect(paintRs).toContain(`(&[${keys.map((k) => `"${k}"`).join(", ")}], "${label}")`)
    for (const text of ["Type to filter", "Own wallpaper", "Current"]) expect(paintRs).toContain(`"${text}"`)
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
  it("pins its mixes to inks.rs", () => {
    const inksRs = rust("inks.rs")
    expect(FIELD_MIX).toBe(rustConst(inksRs, "FIELD_MIX"))
    expect(SEL_MIX).toBe(rustConst(inksRs, "SEL_MIX"))
    expect(LIFT_ALPHA).toBe(rustConst(inksRs, "LIFT_ALPHA"))
    expect(HAIRLINE_ALPHA).toBe(rustConst(inksRs, "HAIRLINE_ALPHA"))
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
