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
  ICON_INSET,
  LIFT,
  MAX_BARS,
  MAX_CARDS,
  PAD,
  RING,
  SHOT_H,
  SHOT_LINE,
  SHOT_RADIUS,
  SHOT_W,
  SHOW_DELAY_MS,
  TITLE_INSET,
  bars,
  cardWash,
  fit,
  fitted,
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
const shots = "scootlaunch/shots.blood"

describe("the window switcher tokens (twin of src/scootlaunch/cards.blood and switcher.blood)", () => {
  it("keeps the switcher's numbers", () => {
    expect(MAX_CARDS).toBe(constant(cards, "MOST"))
    expect(CARD_W).toBe(constant(cards, "WIDTH"))
    expect(CARD_H).toBe(constant(cards, "HEIGHT"))
    expect(SHOT_W).toBe(constant(cards, "SHOT_W"))
    expect(SHOT_H).toBe(constant(cards, "SHOT_H"))
    expect(SHOT_RADIUS).toBe(constant(shots, "SHOT_RADIUS"))
    expect(SHOT_LINE).toBe(drawn(shots, "Ink { color: a.look.foreground, alpha: # }"))
    expect(MAX_BARS).toBe(constant(cards, "BARS"))
    expect(native(cards)).toContain("pub const PAD: i64 = scootui.draw.measure.PAD\npub const GAP: i64 = scootui.draw.measure.STEP\n")
    expect(ICON).toBe(drawn(paint, "let side = px(if seen is .Some(_) { # } else { 56 }, scale120)"))
    expect(ICON_INSET).toBe(drawn(paint, "x: s.x + px(#, scale120), y: s.bottom() - px(4, scale120) - side"))
    expect(TITLE_INSET).toBe(constant(cards, "INSET"))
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
    expect(fitted(1600, 1000)).toEqual({ w: 160, h: 100 })
    expect(fitted(958, 1012)).toEqual({ w: 95, h: 100 })
    expect(fitted(1900, 500)).toEqual({ w: 160, h: 42 })
    expect(fitted(40, 30)).toEqual({ w: 40, h: 30 })
    expect(fitted(9000, 3)).toEqual({ w: 160, h: 1 })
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
