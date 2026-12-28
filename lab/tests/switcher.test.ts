import { describe, expect, it } from "vitest"
import { constant, drawn, native } from "./native"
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

const cards = "scootlaunch/cards.blood"
const paint = "scootlaunch/switcher.blood"

describe("the window switcher tokens (twin of blood/scootlaunch/cards.blood and switcher.blood)", () => {
  it("keeps the switcher's numbers", () => {
    expect(MAX_CARDS).toBe(constant(cards, "MOST"))
    expect(CARD_W).toBe(constant(cards, "SIDE"))
    expect(CARD_H).toBe(constant(cards, "SIDE"))
    expect(MAX_BARS).toBe(constant(cards, "BARS"))
    expect(native(cards)).toContain("pub const PAD: i64 = scootui.draw.measure.PAD\npub const GAP: i64 = scootui.draw.measure.STEP\n")
    expect(ICON).toBe(drawn(paint, "let side = px(#, scale120)"))
    expect(ICON_TOP).toBe(drawn(paint, "y: at.y + px(#, scale120), w: side"))
    expect(TITLE_INSET).toBe(drawn(paint, "let inset = px(#, scale120)"))
    const bar = "let (w, h, between, gap) = (px(8, scale120), px(4, scale120), px(3, scale120), "
    expect(BAR_W).toBe(drawn(paint, bar.replace("8", "#")))
    expect(BAR_H).toBe(drawn(paint, bar.replace("4", "#")))
    expect(BAR_GAP).toBe(drawn(paint, bar.replace("3", "#")))
    expect(RING).toBe(drawn(paint, "a.band.stroke(shape, px(#, scale120), "))
    expect(LIFT).toBe(drawn(paint, "lifted.selection = scootui.draw.geom.mix(a.look.surface, a.look.foreground, #)"))
    expect(SHOW_DELAY_MS).toBe(constant("scoot/switcher.blood", "SHOW_NS") / 1e6)
    expect(PAD).toBe(16)
    expect(GAP).toBe(8)
  })

  it("lays out and scrolls as the switcher does", () => {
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
