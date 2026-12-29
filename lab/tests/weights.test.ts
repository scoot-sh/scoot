import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import { native } from "./native"
import { GAP_BY_ID, LAB_APPROXIMATIONS } from "../src/fidelity"
import { defaultDesktop } from "../src/tokens/desktop"
import { RETIRED_LAB_KEYS } from "../src/tokens/lab-ext"
import { barLook, launchLook, notifyLook, resolveLook } from "../src/tokens/resolve"
import { exportLook, importLook } from "../src/tokens/toml"

// The UI weight is native (fonts.ui-weight in blood/scoot-look/tokens.blood):
// the lab draws the look's weight in every fidelity mode, as scootbar and
// scootlaunch do.

const shipped = (name: string) => readFileSync(fileURLToPath(new URL(`../../looks/${name}/look.toml`, import.meta.url)), "utf8")

const minimal = `schema = 1
name = "t"
[palette]
background = "#101010"
foreground = "#f0f0f0"
dim = "#808080"
accent = "#ff8000"
urgent = "#ff0000"
[fonts]
ui = "Inter"
sans = "Inter"
mono = "JetBrains Mono"
size = 10
[shape]
ring-width = 2
`

describe("font weights", () => {
  it("is no longer a gap, and the lab says where it still differs", () => {
    expect(GAP_BY_ID.has("font-weights")).toBe(false)
    expect(RETIRED_LAB_KEYS.has("ui-weight")).toBe(true)
    expect(LAB_APPROXIMATIONS.some((a) => a.id === "weight-between-faces")).toBe(true)
  })

  it("afterglow and linen ship a medium UI weight that the bar and launcher draw", () => {
    for (const name of ["afterglow", "linen"]) {
      const { look, errors } = importLook(shipped(name))
      expect(errors).toEqual([])
      const r = resolveLook(look!)
      expect(r.fonts.uiWeight).toBe(500)
      expect(barLook(look!, r, defaultDesktop()).fontWeight).toBe(500)
      expect(launchLook(look!, r).fontWeight).toBe(500)
      // The notifier keeps a regular body under its semibold title.
      expect(notifyLook(look!, r).titleWeight).toBe(600)
    }
  })

  it("unset is regular, and per-app keys win over the look's weight", () => {
    const { look } = importLook(minimal)
    const r = resolveLook(look!)
    expect(r.fonts.uiWeight).toBe(400)
    look!.apps.scootbar = { "bar.font-weight": 600 }
    look!.apps.scootlaunch = { "font-weight": 300 }
    expect(barLook(look!, r, defaultDesktop()).fontWeight).toBe(600)
    expect(launchLook(look!, r).fontWeight).toBe(300)
  })

  it("moves an old lab.ui-weight comment into fonts.ui-weight, and round-trips", () => {
    const { look, warnings } = importLook(`${minimal}# lab.ui-weight = 600\n`)
    expect(warnings).toEqual([])
    expect(look!.fonts["ui-weight"]).toBe(600)
    expect(look!.lab?.["ui-weight" as never]).toBeUndefined()
    const again = importLook(exportLook(look!))
    expect(again.errors).toEqual([])
    expect(again.look!.fonts["ui-weight"]).toBe(600)
    // The look's own key wins over a stale comment.
    const own = importLook(minimal.replace("size = 10", "size = 10\nui-weight = 500") + "# lab.ui-weight = 700\n")
    expect(own.look!.fonts["ui-weight"]).toBe(500)
  })

  it("the window switcher draws at the launcher's weight, natively and here", () => {
    const read = (path: string) => readFileSync(fileURLToPath(new URL(path, import.meta.url)), "utf8")
    // Both lines of a card, and the panel's words, are set at the look's font-weight.
    expect(native("scootlaunch/switcher.blood").match(/scootui\.draw\.text\.Run \{ [^}]*weight: a\.look\.weight \}/g)).toHaveLength(2)
    expect(native("scootlaunch/look.blood")).toMatch(/scootui\.draw\.panel\.Skin \{[^}]*weight: l\.weight,/)
    expect(read("../src/scene/Switcher.vue")).toMatch(/fontWeight: String\(l\.fontWeight\)/)
  })

  it("refuses a weight out of range or fractional", () => {
    for (const bad of ["ui-weight = 50", "ui-weight = 950", "ui-weight = 500.5"]) {
      const { look, errors } = importLook(minimal.replace("size = 10", `size = 10\n${bad}`))
      expect(look === null || errors.length > 0, bad).toBe(true)
    }
  })
})
