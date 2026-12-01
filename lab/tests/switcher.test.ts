import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { describe, expect, it } from "vitest"
import {
  BAR_GAP,
  BAR_H,
  BAR_W,
  CARD_H,
  CARD_W,
  GAP,
  ICON,
  ICON_TOP,
  LIFT,
  MAX_BARS,
  MAX_CARDS,
  PAD,
  RING,
  SHOW_DELAY_MS,
  TITLE_INSET,
  bars,
  cardWash,
  fit,
  lifted,
  panelSize,
  windowRange,
} from "../src/tokens/switcher"
import { appColor } from "../src/tokens/app-color"
import { contrastRatio, mix } from "../src/tokens/color"
import { washReach } from "../src/tokens/surface"
import { PRESETS } from "../src/tokens/presets"
import { launchLook, resolveLook } from "../src/tokens/resolve"

const read = (path: string) => readFileSync(fileURLToPath(new URL(path, import.meta.url)), "utf8")
const model = read("../../crates/scootlaunch/src/switcher/model.rs")
const paint = read("../../crates/scootlaunch/src/switcher/paint.rs")
const core = read("../../crates/scoot/src/compositor/switcher.rs")
const konst = (src: string, name: string) => {
  const found = new RegExp(`(?:pub )?const ${name}: \\w+ = (\\d+);`).exec(src)
  if (!found) throw new Error(`no ${name}`)
  return Number(found[1])
}

describe("the window switcher tokens (twin of scootlaunch switcher/model.rs and paint.rs)", () => {
  it("keeps the Rust numbers", () => {
    expect(MAX_CARDS).toBe(konst(model, "MAX_CARDS"))
    expect(CARD_W).toBe(konst(model, "CARD_W"))
    expect(CARD_H).toBe(konst(model, "CARD_H"))
    expect(ICON).toBe(konst(model, "ICON"))
    expect(ICON_TOP).toBe(konst(model, "ICON_TOP"))
    expect(TITLE_INSET).toBe(konst(model, "TITLE_INSET"))
    expect(MAX_BARS).toBe(konst(model, "MAX_BARS"))
    expect(BAR_W).toBe(konst(model, "BAR_W"))
    expect(BAR_H).toBe(konst(model, "BAR_H"))
    expect(BAR_GAP).toBe(konst(model, "BAR_GAP"))
    expect(RING).toBe(konst(model, "RING"))
    expect(LIFT).toBe(konst(paint, "LIFT"))
    expect(/pub const PAD: u32 = scootui::surface::PAD;/.test(model)).toBe(true)
    expect(/pub const GAP: u32 = scootui::surface::STEP;/.test(model)).toBe(true)
    const delay = /SHOW_DELAY: Duration = Duration::from_millis\((\d+)\)/.exec(core)
    expect(Number(delay?.[1])).toBe(SHOW_DELAY_MS)
    expect(PAD).toBe(16)
    expect(GAP).toBe(8)
  })

  it("lays out and scrolls as model.rs's tests pin it", () => {
    expect(fit(0)).toBe(1)
    expect(fit(1920)).toBeGreaterThanOrEqual(MAX_CARDS)
    expect(panelSize(1)).toEqual({ w: 2 * PAD + CARD_W, h: 2 * PAD + CARD_H })
    expect(panelSize(fit(800)).w).toBeLessThanOrEqual(800)
    expect(windowRange(20, 0, 99)).toEqual([0, MAX_CARDS])
    expect(windowRange(20, 10, 99)).toEqual([10 - Math.floor(MAX_CARDS / 2), 10 - Math.floor(MAX_CARDS / 2) + MAX_CARDS])
    expect(windowRange(20, 19, 99)).toEqual([20 - MAX_CARDS, 20])
    expect(windowRange(20, 19, 1)).toEqual([19, 20])
    expect(windowRange(3, 1, 99)).toEqual([0, 3])
    expect(bars(0, 3)).toEqual({ count: 3, lit: 0 })
    expect(bars(null, 4)).toEqual({ count: 4, lit: null })
    expect(bars(null, 0)).toEqual({ count: 1, lit: null })
    expect(bars(39, 40)).toEqual({ count: MAX_BARS, lit: MAX_BARS - 1 })
    expect(bars(20, 40)).toEqual({ count: MAX_BARS, lit: 4 })
    expect(bars(9, 3)).toEqual({ count: 3, lit: 2 })
  })

  it("keeps the selected card's title legible under its wash in every shipped look", () => {
    const shipped = PRESETS.filter((p) => p.origin === "shipped")
    for (const p of shipped) {
      const l = launchLook(p.look, resolveLook(p.look))
      const base = lifted(l.colors.surface, l.colors.foreground)
      expect(contrastRatio(l.colors.foreground, base), `${p.name} lifted card`).toBeGreaterThanOrEqual(4.5)
      for (const app of ["foot", "firefox", "spotify", "org.gnome.Nautilus", "x"]) {
        const wash = cardWash(appColor(app, l.colors.surface, l.colors.foreground), base, l.colors.foreground, CARD_W, TITLE_INSET)
        if (!wash) continue
        const reach = washReach(CARD_W)
        const at = Math.floor((wash.alpha * (reach - TITLE_INSET)) / reach)
        expect(contrastRatio(l.colors.foreground, mix(base, wash.color, at)), `${p.name} ${app}`).toBeGreaterThanOrEqual(4.5)
      }
    }
  })
})
