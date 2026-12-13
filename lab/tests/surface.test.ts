import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { CONTROL_RADIUS, FROSTED, GAP, PAD, PAD_COMPACT, RADIUS, ROW_INSET, ROW_RADIUS, STEP, WASH_ALPHA, WASH_REACH_PCT, washAt, washReach } from "../src/tokens/surface"
import { appColor, rowWash } from "../src/tokens/app-color"
import { contrastRatio, mix } from "../src/tokens/color"
import { PRESETS } from "../src/tokens/presets"
import { frostDim, frostWorstFill, launchLook, notifyLook, resolveLook } from "../src/tokens/resolve"

const rust = readFileSync(fileURLToPath(new URL("../../crates/scootui/src/surface.rs", import.meta.url)), "utf8")
const konst = (name: string) => {
  const found = new RegExp(`pub const ${name}: u\\w+ = (\\d+);`).exec(rust)
  if (!found) throw new Error(`no ${name} in scootui surface.rs`)
  return Number(found[1])
}

describe("the shared surface tokens (twin of crates/scootui/src/surface.rs)", () => {
  it("keeps surface.rs's numbers", () => {
    expect(GAP).toBe(konst("GAP"))
    expect(STEP).toBe(konst("STEP"))
    expect(PAD).toBe(konst("PAD"))
    expect(PAD_COMPACT).toBe(konst("PAD_COMPACT"))
    expect(RADIUS).toBe(konst("RADIUS"))
    expect(ROW_RADIUS).toBe(konst("ROW_RADIUS"))
    expect(ROW_INSET).toBe(konst("ROW_INSET"))
    expect(CONTROL_RADIUS).toBe(konst("CONTROL_RADIUS"))
    expect(WASH_ALPHA).toBe(konst("WASH_ALPHA"))
    expect(WASH_REACH_PCT).toBe(konst("WASH_REACH_PCT"))
    const frosted = /pub const FROSTED: Backdrop = Backdrop \{\s*blur: (\d+),\s*tint: (\d+),\s*\}/.exec(rust)
    expect(frosted, "FROSTED in surface.rs").not.toBeNull()
    expect(FROSTED).toEqual({ blur: Number(frosted![1]), tint: Number(frosted![2]) })
  })

  it("fades the wash as surface.rs's tests pin it", () => {
    expect(washAt(0, 400)).toBe(WASH_ALPHA)
    expect(washReach(400)).toBe(232)
    expect(washAt(232, 400)).toBe(0)
    expect(washAt(10_000, 400)).toBe(0)
    expect(washAt(0, 0)).toBe(WASH_ALPHA)
  })
})

describe("the launcher's app colors (twin of scootlaunch look.rs)", () => {
  it("keeps every selected-row ink legible under its wash in every shipped look", () => {
    const shipped = PRESETS.filter((p) => p.origin === "shipped")
    expect(shipped.length).toBeGreaterThanOrEqual(2)
    for (const p of shipped) {
      const l = launchLook(p.look, resolveLook(p.look))
      for (const app of ["foot", "Firefox", "Spotify", "Files", "x"]) {
        const color = appColor(app, l.colors.surface, l.colors.foreground)!
        expect(contrastRatio(color.fill, l.colors.surface), `${p.name} ${app} tile`).toBeGreaterThanOrEqual(3)
        const wash = rowWash(color, l.colors.selection, l.colors["selection-text"], 400, 50)
        if (!wash) continue
        const reach = washReach(400)
        const at = Math.floor((wash.alpha * (reach - 50)) / reach)
        const ink = contrastRatio(l.colors["selection-text"], mix(l.colors.selection, wash.color, at))
        expect(ink, `${p.name} ${app} row ink`).toBeGreaterThanOrEqual(4.5)
      }
    }
  })
})

describe("the frosted backdrop (twin of scootnotify's look and scootui::frost)", () => {
  it("reads each shipped look's backdrop keys as scootnotify does", () => {
    const shipped = PRESETS.filter((p) => p.origin === "shipped")
    const frosted = shipped.filter((p) => p.look.effects.backdrop === "frosted")
    expect(frosted.map((p) => p.name).sort()).toEqual(["afterglow", "linen"])
    // Both shipped looks are frosted: a copy with the backdrop off checks the other branch.
    const plain = structuredClone(shipped[0]!)
    plain.look.effects.backdrop = "none"
    for (const p of [...shipped, plain]) {
      const n = notifyLook(p.look, resolveLook(p.look))
      if (p.look.effects.backdrop === "frosted") {
        expect(n.frost, p.name).toEqual({ tint: p.look.effects["backdrop-tint"], blur: p.look.effects["backdrop-blur"] })
      } else {
        expect(n.frost, p.name).toBeNull()
      }
    }
  })

  it("defaults an unset tint and blur to FROSTED", () => {
    const p = PRESETS.find((x) => x.name === "afterglow")!
    const look = structuredClone(p.look)
    delete look.effects["backdrop-tint"]
    delete look.effects["backdrop-blur"]
    look.effects.backdrop = "frosted"
    const n = notifyLook(look, resolveLook(look))
    expect(n.frost).toEqual({ tint: FROSTED.tint / 255, blur: FROSTED.blur })
  })
})

describe("the frosted quiet ink (twin of scootnotify Look::settle_frost)", () => {
  it("moves dim toward the foreground by the least that reads over the worst wallpaper", () => {
    expect(frostDim({ foreground: "#f1efea", dim: "#8e918d", surface: "#1b1d1c" }, 209)).toBe("#c6c6c1")
    expect(frostDim({ foreground: "#1d2433", dim: "#676b73", surface: "#fffdf8" }, 219)).toBe("#525660")
    expect(frostDim({ foreground: "#ffffff", dim: "#e0e0e0", surface: "#000000" }, 209)).toBe("#e0e0e0")
  })

  it("keeps every frosted shipped look's body inks at 4.5:1 on its worst fill", () => {
    for (const p of PRESETS.filter((x) => x.origin === "shipped")) {
      const n = notifyLook(p.look, resolveLook(p.look))
      if (!n.frost) continue
      const worst = frostWorstFill(n.colors.surface, n.colors.foreground, Math.round(n.frost.tint * 255))
      expect(contrastRatio(n.colors.dim, worst), `${p.name} dim`).toBeGreaterThanOrEqual(4.5)
      expect(contrastRatio(n.colors.foreground, worst), `${p.name} foreground`).toBeGreaterThanOrEqual(4.5)
    }
  })
})
