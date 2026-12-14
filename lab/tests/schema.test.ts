import { describe, expect, it } from "vitest"
import { activeGaps, validateLab } from "../src/tokens/lab-ext"
import { derivePalette, ptToPx, resolveExtends, resolveLook } from "../src/tokens/resolve"
import { emptyLook, getLeaf, LEAVES, PALETTE_ROLES, setLeaf } from "../src/tokens/schema"
import { exportLook, importLook } from "../src/tokens/toml"
import { validateLook } from "../src/tokens/validate"
import { GAPS } from "../src/fidelity"

describe("schema", () => {
  it("has every palette role as a leaf", () => {
    for (const role of PALETTE_ROLES) expect(LEAVES.some((l) => l.path === `palette.${role}`)).toBe(true)
  })

  it("converts points to bar pixels like resolved.rs", () => {
    expect(ptToPx(10)).toBe(13)
    expect(ptToPx(12)).toBe(16)
    expect(ptToPx(12.5)).toBe(17)
    expect(ptToPx(0)).toBe(1)
    expect(ptToPx(1000)).toBe(256)
  })

  it("derives unset roles by scoot's rules", () => {
    const p = derivePalette({ background: "#000000", foreground: "#ffffff", dim: "#777777", accent: "#ff0000", urgent: "#00ff00", hover: "#0000ff" })
    expect(p.surface).toBe("#000000")
    expect(p.focus).toBe("#ff0000")
    expect(p.border).toBe("#777777")
    expect(p["accent-fg"]).toBe("#000000")
    expect(p.selection).toBe("#ff0000")
    expect(p["selection-text"]).toBe("#000000")
    expect(p.match).toBe("#0000ff")
  })

  it("selection-text follows an explicit accent-fg, match follows accent without hover", () => {
    const p = derivePalette({ background: "#000000", foreground: "#ffffff", dim: "#777777", accent: "#ff0000", urgent: "#00ff00", "accent-fg": "#111111" })
    expect(p["selection-text"]).toBe("#111111")
    expect(p.match).toBe("#ff0000")
  })

  it("gets and sets dotted leaves", () => {
    const look = emptyLook("x")
    setLeaf(look, "palette.accent-fg", "#123456")
    setLeaf(look, "wallpaper.mode", "fit")
    expect(getLeaf(look, "palette.accent-fg")).toBe("#123456")
    expect(look.wallpaper?.mode).toBe("fit")
    setLeaf(look, "palette.accent-fg", undefined)
    expect(look.palette["accent-fg"]).toBeUndefined()
  })

  it("resolves extends with the child winning per leaf", () => {
    const base = emptyLook("base")
    base.palette = { background: "#000000", foreground: "#ffffff", dim: "#777777", accent: "#ff0000", urgent: "#00ff00" }
    base.shape = { radius: 4, "ring-width": 2 }
    const child = emptyLook("child")
    child.extends = "base"
    child.palette = { accent: "#00ffff" }
    const merged = resolveExtends(child, (n) => (n === "base" ? base : undefined))
    expect(merged.palette.accent).toBe("#00ffff")
    expect(merged.palette.background).toBe("#000000")
    expect(merged.shape.radius).toBe(4)
    expect(merged.extends).toBeUndefined()
  })

  describe("a child's wallpaper and what described the parent's picture (resolved.rs Partial::apply)", () => {
    const parent = () => {
      const p = emptyLook("parent")
      p.license = "CC-BY-4.0"
      p.credits = ["Sunset by A. Photographer"]
      p.wallpaper = { image: "parent.jpg", mode: "fill" }
      p.apps = { scootlock: { "text-side": "right", "clock-weight": 300 }, scootbar: { "bar.opacity": 0.9 } }
      return p
    }
    const over = (edit: (child: ReturnType<typeof emptyLook>) => void) => {
      const child = emptyLook("child")
      child.extends = "parent"
      edit(child)
      return resolveExtends(child, (n) => (n === "parent" ? parent() : undefined))
    }

    it("a child that swaps the wallpaper drops the parent's credits, licence and lock text-side", () => {
      const merged = over((c) => {
        c.wallpaper = { image: "mine.png", mode: "fill" }
      })
      expect(merged.wallpaper).toEqual({ image: "mine.png", mode: "fill" })
      expect(merged.credits ?? []).toEqual([])
      expect(merged.license).toBeUndefined()
      expect(merged.apps.scootlock).not.toHaveProperty("text-side")
      // Only the side goes: the rest of the lock's table and other apps stay.
      expect(merged.apps.scootlock?.["clock-weight"]).toBe(300)
      expect(merged.apps.scootbar?.["bar.opacity"]).toBe(0.9)
    })

    it("a child that swaps the wallpaper keeps the credits, licence and text-side it states", () => {
      const merged = over((c) => {
        c.wallpaper = { color: "#123456" }
        c.license = "CC0-1.0"
        c.credits = ["My own photo"]
        c.apps = { scootlock: { "text-side": "center" } }
      })
      expect(merged.license).toBe("CC0-1.0")
      expect(merged.credits).toEqual(["My own photo"])
      expect(merged.apps.scootlock?.["text-side"]).toBe("center")
    })

    it("a child that keeps the parent's wallpaper inherits its credits, licence and text-side", () => {
      const merged = over((c) => {
        c.palette = { accent: "#00ffff" }
        c.apps = { scootlock: { "clock-weight": 400 } }
      })
      expect(merged.wallpaper).toEqual({ image: "parent.jpg", mode: "fill" })
      expect(merged.license).toBe("CC-BY-4.0")
      expect(merged.credits).toEqual(["Sunset by A. Photographer"])
      expect(merged.apps.scootlock?.["text-side"]).toBe("right")
      expect(merged.apps.scootlock?.["clock-weight"]).toBe(400)
    })

    it("a grandchild that swaps the wallpaper drops what the whole chain said about the old picture", () => {
      const mid = emptyLook("mid")
      mid.extends = "parent"
      mid.palette = { accent: "#00ffff" }
      const leaf = emptyLook("leaf")
      leaf.extends = "mid"
      leaf.wallpaper = { image: "leaf.png", mode: "fill" }
      const merged = resolveExtends(leaf, (n) => (n === "mid" ? mid : n === "parent" ? parent() : undefined))
      expect(merged.license).toBeUndefined()
      expect(merged.credits ?? []).toEqual([])
      expect(merged.apps.scootlock).not.toHaveProperty("text-side")
    })
  })

  it("refuses an extends cycle", () => {
    const a = emptyLook("a")
    a.extends = "b"
    const b = emptyLook("b")
    b.extends = "a"
    expect(() => resolveExtends(a, (n) => (n === "a" ? a : b))).toThrow(/extends cycle/)
  })
})

const MINIMAL = `schema = 1
name = "tiny"
title = "Tiny"
description = "Smallest valid look."
polarity = "dark"
license = "MIT"

[palette]
background = "#101010"
foreground = "#f0f0f0"
dim = "#909090"
accent = "#ff8800"
urgent = "#ff3344"

[fonts]
ui = "Inter"
sans = "Inter"
mono = "JetBrains Mono"
size = 10

[shape]
ring-width = 2

[cursor]
theme = "Mocu"
`

describe("toml", () => {
  it("imports a minimal valid look with no errors", () => {
    const { look, errors } = importLook(MINIMAL)
    expect(errors).toEqual([])
    expect(look && validateLook(look)).toEqual([])
  })

  it("refuses unknown fields like deny_unknown_fields", () => {
    const { errors } = importLook(MINIMAL + "\n[bogus]\nx = 1\n")
    expect(errors.some((e) => e.path === "bogus")).toBe(true)
    const r2 = importLook(MINIMAL.replace("[palette]", "[palette]\nglow = \"#ffffff\""))
    expect(r2.errors.some((e) => e.path === "palette.glow")).toBe(true)
  })

  it("reports grammar errors with scoot's paths", () => {
    const bad = MINIMAL.replace('accent = "#ff8800"', 'accent = "orange"').replace("ring-width = 2", "ring-width = 99")
    const { errors } = importLook(bad)
    expect(errors).toContainEqual({ path: "palette.accent", message: "must be exactly #rrggbb" })
    expect(errors).toContainEqual({ path: "shape.ring-width", message: "must be 0 to 64" })
  })

  it("checks app keys against the allowlist", () => {
    const { errors } = importLook(MINIMAL + '\n[apps.scootbar]\n"bar.height" = 40\n"bar.padding" = 10\n')
    expect(errors.some((e) => e.path === "apps.scootbar[bar.height]")).toBe(true)
    expect(errors.some((e) => e.path === "apps.scootbar[bar.padding]")).toBe(false)
  })

  it("flags missing required leaves", () => {
    const { look } = importLook(MINIMAL.replace('urgent = "#ff3344"\n', ""))
    expect(validateLook(look!)).toContainEqual({ path: "palette.urgent", message: "required" })
  })

  it("round-trips through export, lab tokens included as comments", () => {
    const { look } = importLook(MINIMAL)
    look!.lab = { hairline: 0.08, "ring-gradient": ["#33ccff", "#00ff99"], parallax: 0.15 }
    look!.apps.scootbar = { "bar.padding": 10, "workspaces.disc": true }
    const text = exportLook(look!)
    expect(text).toContain('# lab.hairline = 0.08')
    expect(text).toContain('"bar.padding" = 10')
    const again = importLook(text)
    expect(again.errors).toEqual([])
    expect(again.look).toEqual(look)
  })

  it("writes integer leaves as TOML integers", () => {
    const { look } = importLook(MINIMAL)
    look!.shape.radius = 14
    look!.opacity.bar = 0.82
    const text = exportLook(look!)
    expect(text).toMatch(/^radius = 14$/m)
    expect(text).toMatch(/^bar = 0.82$/m)
  })

  it("resolves defaults for an unset look", () => {
    const r = resolveLook(importLook(MINIMAL).look!)
    expect(r.opacity).toEqual({ bar: 1, popups: 1, terminal: 1 })
    expect(r.radius).toBe(0)
    expect(r.ringInactiveWidth).toBe(2)
    expect(r.fonts.px).toBe(13)
    expect(r.fonts.appPx).toBe(16)
    expect(r.iconsTheme).toBe("Adwaita")
    expect(r.cursor.accent).toBe("#ff8800")
  })
})

describe("lab extensions", () => {
  it("maps each set token to its gap id", () => {
    expect(activeGaps({ hairline: 0.08, glass: "none", "bar-edge": "left" }).sort()).toEqual(["bar-vertical", "hairline"])
    expect(activeGaps({ hairline: 0 })).toEqual([])
  })
  it("validates lab token ranges", () => {
    expect(validateLab({ hairline: 0.9 })).toEqual(["lab.hairline: must be 0 to 0.4"])
    expect(validateLab({ "ring-gradient": ["#fff", "#000000"] as [string, string] })).toHaveLength(1)
  })
  it("every lab token points at a known gap id", async () => {
    const { LAB_LEAVES } = await import("../src/tokens/lab-ext")
    const ids = new Set(GAPS.map((g) => g.id))
    for (const leaf of LAB_LEAVES) if (leaf.gap !== undefined) expect(ids.has(leaf.gap)).toBe(true)
    expect(new Set(GAPS.map((g) => g.id)).size).toBe(GAPS.length)
  })
})
