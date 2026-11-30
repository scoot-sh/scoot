import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { CONTROL_RADIUS, FROSTED, GAP, PAD, PAD_COMPACT, RADIUS, ROW_INSET, ROW_RADIUS, STEP, WASH_ALPHA, WASH_REACH_PCT, washAt, washReach } from "../src/tokens/surface"
import { appColor, rowWash } from "../src/tokens/app-color"
import { contrastRatio, mix } from "../src/tokens/color"
import { PRESETS } from "../src/tokens/presets"
import { launchLook, resolveLook } from "../src/tokens/resolve"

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
    expect(shipped.length).toBeGreaterThanOrEqual(8)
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
