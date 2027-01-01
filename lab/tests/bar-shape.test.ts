import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { constant, drawn, native } from "./native"
import { CHIP_GAP, CHIP_INSET, LADDER, SECTION_GAP, UNDERLINE, badgeHole, badgeMask, chipInset, chromeSpacing, pillSpan, separatorLine } from "../src/scene/bar/shape"
import { BAR_CHROMES, BAR_SHAPES, PILL_SHAPES, desktopFromExamples } from "../src/tokens/desktop"
import { barLook, resolveLook } from "../src/tokens/resolve"
import { PRESETS } from "../src/tokens/presets"
import { importLook } from "../src/tokens/toml"

const read = (path: string) => readFileSync(fileURLToPath(new URL(path, import.meta.url)), "utf8")
const chrome = "scootbar/chrome.blood"
/** The words a look may set `key` of the bar to. */
const names = (key: string) => {
  const found = new RegExp(`keys: "${key}", rule: \\.OneOf \\{ of: "([^"]+)" \\}`).exec(native("scoot-look/apps.blood"))
  if (!found) throw new Error(`no words for ${key}`)
  return found[1]!.split(" ")
}

describe("bar shape and chrome (twin of src/scootbar/chrome.blood)", () => {
  it("keeps scootbar's numbers", () => {
    expect(CHIP_GAP).toBe(constant(chrome, "CHIP_GAP"))
    expect(CHIP_INSET).toBe(constant(chrome, "CHIP_INSET"))
    expect(SECTION_GAP).toBe(constant(chrome, "SECTION_GAP"))
    expect(UNDERLINE).toBe(drawn("scootbar/painter.blood", "place.hi - place.lo, o.device(#))"))
    expect(LADDER.hover).toBe(drawn(chrome, "l.state.hover ?? Tint { color: l.foreground, alpha: # }"))
    expect(LADDER.selected).toBe(drawn(chrome, "l.state.selected ?? Tint { color: l.foreground, alpha: # }"))
    expect(LADDER.hairline).toBe(drawn(chrome, "l.state.hairline ?? Tint { color: l.foreground, alpha: # }"))
  })

  it("keeps the active pill clear of the next number, as src/scootbar/pill_tests.blood has it", () => {
    const row = { digit: 6, space: 6, gap: 1, count: 3, pad: 2, width: 34, wide: true }
    const spans = (r: Parameters<typeof pillSpan>[0]) => [0, 1, 2].map((n) => { const s = pillSpan(r, n); return [s.lo, s.hi] })
    expect(spans({ ...row, tall: 20 })).toEqual([[0, 13], [9, 25], [21, 34]])
    expect(spans({ ...row, tall: 12 })).toEqual([[0, 12], [11, 23], [22, 34]])
    expect(spans({ ...row, pad: 20, width: 70, tall: 12, wide: false })).toEqual([[10, 31], [27, 43], [39, 60]])
  })

  it("names the look allowlist's sets", () => {
    expect([...BAR_SHAPES]).toEqual(names("bar.shape"))
    expect([...BAR_CHROMES]).toEqual(names("bar.chrome"))
    expect([...PILL_SHAPES].sort()).toEqual(names("workspaces.pill-shape").sort())
  })

  it("opens the gaps as scootbar does", () => {
    expect(chromeSpacing(0, 0, "none")).toBe(0)
    expect(chromeSpacing(0, 0, "chips")).toBe(4)
    expect(chromeSpacing(0, 0, "separators")).toBe(1)
    expect(chromeSpacing(2, 3, "separators")).toBe(3)
    expect(separatorLine(0, "separators")).toEqual({ width: 1, hairline: true })
    expect(separatorLine(2, "none")).toEqual({ width: 2, hairline: false })
    expect(chipInset(28, 17)).toBe(4)
    expect(chipInset(20, 17)).toBe(1)
    expect(chipInset(10, 17)).toBe(0)
  })

  it("reads bar.shape and bar.chrome from bar.toml, and the user's file wins over the look", () => {
    const d = desktopFromExamples({ bar: '[bar]\nshape = "islands"\nchrome = "chips"\n[workspaces]\npill-shape = "underline"\n' })
    expect([d.bar.shape, d.bar.chrome, d.bar.ws.pillShape]).toEqual(["islands", "chips", "underline"])
    const bad = desktopFromExamples({ bar: '[bar]\nshape = "round"\n' })
    expect(bad.bar.shape).toBeUndefined()
    const look = structuredClone(PRESETS.find((p) => p.name === "afterglow")!.look)
    look.apps.scootbar = { ...look.apps.scootbar, "bar.shape": "island", "bar.chrome": "separators" }
    const r = resolveLook(look)
    expect(barLook(look, r, d).shape).toBe("islands")
    expect(barLook(look, r, d).chrome).toBe("chips")
    const none = desktopFromExamples({ bar: "" })
    expect(barLook(look, r, none).shape).toBe("island")
    expect(barLook(look, r, none).chrome).toBe("separators")
  })

  it("reads an old lab file's bar-shape and workspace-style as the native keys", () => {
    const base = 'schema = 1\nname = "x"\npolarity = "dark"\n[palette]\nbackground = "#101010"\nforeground = "#f0f0f0"\naccent = "#ff8800"\n'
    const { look } = importLook(base + '# lab.bar-shape = "islands"\n# lab.workspace-style = "underline"\n')
    expect(look?.apps.scootbar).toEqual({ "bar.shape": "islands", "workspaces.pill-shape": "underline" })
    expect(look?.lab?.["bar-shape" as never]).toBeUndefined()
    // The look's own key wins over the old comment.
    const own = importLook(base + '[apps.scootbar]\n"bar.shape" = "span"\n# lab.bar-shape = "island"\n')
    expect(own.look?.apps.scootbar?.["bar.shape"]).toBe("span")
    const native = importLook(base + '# lab.workspace-style = "native"\n')
    expect(native.look?.apps.scootbar).toBeUndefined()
    expect(native.warnings).toEqual([])
  })

  it("warns on a moved lab token, and on a value the old token never took", () => {
    const base = 'schema = 1\nname = "x"\npolarity = "dark"\n[palette]\nbackground = "#101010"\nforeground = "#f0f0f0"\naccent = "#ff8800"\n'
    const moved = importLook(base + '# lab.bar-shape = "islands"\n')
    expect(moved.errors).toEqual([])
    expect(moved.warnings).toHaveLength(1)
    expect(moved.warnings[0]!.path).toBe("lab.bar-shape")
    expect(moved.warnings[0]!.message).toContain('now a native key: [apps.scootbar] "bar.shape" = "islands"')
    expect(moved.warnings[0]!.message).toContain("re-export to apply it in scoot")
    for (const bad of ['# lab.bar-shape = "round"', "# lab.bar-shape = nope", '# lab.workspace-style = "dots"', "# lab.workspace-style = 3"]) {
      const r = importLook(base + bad + "\n")
      expect(r.look?.apps.scootbar, bad).toBeUndefined()
      expect(r.warnings, bad).toHaveLength(1)
      expect(r.warnings[0]!.message, bad).toMatch(/^not a value it takes, comment ignored/)
    }
  })

  it("cuts the bell badge out of the icon instead of ringing it in the bar's color", () => {
    // scootbar puts back what was under the badge, never the look's background.
    const painter = native("scootbar/painter.blood")
    expect(painter).toContain("scootkit.depth.sample(p.tile, ")
    expect(painter).toContain("scootkit.depth.put_back(mut p.tile, card, p.under)")
    expect(read("../src/scene/bar/Bar.vue")).not.toMatch(/box-shadow:[^;]*var\(--bar-bg\)/)
    for (const label of ["3", "12"]) {
      const hole = badgeHole(14, 14, label)
      const em = 0.72 * 14
      expect(hole.ring).toBe(Math.max(1, (1.02 * em) / 8))
      // The hole holds the whole badge pill and its ring.
      expect(hole.ry).toBeCloseTo((1.02 * em) / 2 + hole.ring)
      expect(hole.cx - hole.rx).toBeCloseTo(0.52 * 14 - hole.ring)
      expect(badgeMask(hole)).toMatch(/^radial-gradient\(ellipse [\d.]+px [\d.]+px at [\d.]+px -?[\d.]+px, transparent 99%, #000 100%\)$/)
    }
  })
})
