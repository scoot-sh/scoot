import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { CHIP_GAP, CHIP_INSET, LADDER, SECTION_GAP, UNDERLINE, badgeHole, badgeMask, chipInset, chromeSpacing, separatorLine } from "../src/scene/bar/shape"
import { BAR_CHROMES, BAR_SHAPES, PILL_SHAPES, desktopFromExamples } from "../src/tokens/desktop"
import { barLook, resolveLook } from "../src/tokens/resolve"
import { PRESETS } from "../src/tokens/presets"
import { importLook } from "../src/tokens/toml"

const read = (path: string) => readFileSync(fileURLToPath(new URL(path, import.meta.url)), "utf8")
const shapeRs = read("../../crates/scootbar/src/render/shape.rs")
const pillRs = read("../../crates/scootbar/src/modules/workspaces/pill.rs")
const themeRs = read("../../crates/scootui/src/theme.rs")
const allowRs = read("../../crates/scoot-look/src/allowlist.rs")
const konst = (src: string, name: string) => {
  const found = new RegExp(`pub const ${name}: u\\w+ = (\\d+);`).exec(src)
  if (!found) throw new Error(`no ${name}`)
  return Number(found[1])
}
const names = (name: string) => {
  const found = new RegExp(`pub const ${name}: &\\[&str\\] = &\\[([^\\]]*)\\];`).exec(allowRs)
  if (!found) throw new Error(`no ${name}`)
  return [...found[1]!.matchAll(/"([^"]+)"/g)].map((m) => m[1])
}

describe("bar shape and chrome (twin of crates/scootbar/src/render/shape.rs)", () => {
  it("keeps scootbar's numbers", () => {
    expect(CHIP_GAP).toBe(konst(shapeRs, "CHIP_GAP"))
    expect(CHIP_INSET).toBe(konst(shapeRs, "CHIP_INSET"))
    expect(SECTION_GAP).toBe(konst(shapeRs, "SECTION_GAP"))
    expect(UNDERLINE).toBe(konst(pillRs, "UNDERLINE"))
    expect(LADDER.hover).toBe(konst(themeRs, "HOVER"))
    expect(LADDER.selected).toBe(konst(themeRs, "SELECTED"))
    expect(LADDER.hairline).toBe(konst(themeRs, "HAIRLINE"))
  })

  it("names the look allowlist's sets", () => {
    expect([...BAR_SHAPES]).toEqual(names("BAR_SHAPES"))
    expect([...BAR_CHROMES]).toEqual(names("BAR_CHROMES"))
    expect([...PILL_SHAPES].sort()).toEqual(names("PILL_SHAPES").sort())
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
    // scootbar fills the ring from what is under the badge (bell.rs fill_pill_from), never theme.background.
    const bell = read("../../crates/scootbar/src/modules/bell.rs")
    expect(bell).toContain("fill_pill_from")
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
