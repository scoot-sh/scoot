import { describe, expect, it } from "vitest"
import { scootPairs } from "../src/tokens/contrast"
import { PRESETS } from "../src/tokens/presets"
import { barLook, compositorLook, launchLook, notifyLook, resolveLook } from "../src/tokens/resolve"
import { exportLook, importLook } from "../src/tokens/toml"
import { validateLook } from "../src/tokens/validate"

describe("shipped looks as presets", () => {
  it("loads all five, default first", () => {
    expect(PRESETS.map((p) => p.name)).toEqual(["ginger-night", "moonrise", "music-desk", "radial-burst", "vinyl-sunset"])
  })

  it.each(PRESETS.map((p) => [p.name, p] as const))("%s validates and round-trips", (_, p) => {
    expect(validateLook(p.look)).toEqual([])
    const again = importLook(exportLook(p.look))
    expect(again.errors).toEqual([])
    expect(again.look).toEqual(p.look)
    expect(p.assets["wallpaper.png"]).toBeTruthy()
  })

  it.each(PRESETS.map((p) => [p.name, p] as const))("%s passes scoot's refusing contrast pairs", (_, p) => {
    for (const pair of scootPairs(resolveLook(p.look)).filter((x) => x.refuses)) expect(pair.passWcag, pair.name).toBe(true)
  })

  it("resolves ginger-night like the shipped renderer and example desktop", () => {
    const p = PRESETS[0]!
    const r = resolveLook(p.look)
    const c = compositorLook(p.look, r)
    expect(c).toMatchObject({ activeColor: "#FF9A30", inactiveColor: "#4E2913", cornerRadius: 14, ringWidth: 2 })
    const bar = barLook(p.look, r, p.desktop)
    expect(bar).toMatchObject({ height: 38, margin: [10, 14, 10, 14], radius: 14, opacity: 0.82, fontSize: 13, padding: 10, spacing: 8, separator: 1, shadow: "soft" })
    expect(bar.ws).toMatchObject({ pillShape: "circle", pillInset: 7, itemGap: 3, disc: true, inactiveColor: "#8F7A63" })
    expect(p.desktop.layout.gap).toBe(20)
    expect(p.desktop.terminalAlpha).toBe(0.8)
    expect(bar.right).toEqual(["load", "cpu", "network", "volume", "battery", "terminal", "browser", "power"])
    expect(bar.icons["clock.icon"]).toBe("\u{F0150}")
    expect(notifyLook(p.look, r).mark).toBe("stripe")
  })

  it("resolves radial-burst's app overrides", () => {
    const p = PRESETS.find((x) => x.name === "radial-burst")!
    const r = resolveLook(p.look)
    expect(r.palette.hover).toBe("#31a9e5")
    expect(r.fonts.px).toBe(17)
    expect(launchLook(p.look, r)).toMatchObject({ motion: "spring", motionMs: 220, bounce: 0.6, shadow: "glow" })
    expect(notifyLook(p.look, r)).toMatchObject({ enter: "scale", mark: "badge", shape: "pill", appAccent: true, titleWeight: 800, titleSpacing: 1, motionMs: 380 })
    expect(p.desktop.layout.columnWidths).toHaveLength(4)
    // The example bar.toml asks for radius 16; the user file wins over the look's clamp to 14.
    expect(barLook(p.look, r, p.desktop).radius).toBe(16)
  })

  it("music-desk's bar is flush and square with rounded popups", () => {
    const p = PRESETS.find((x) => x.name === "music-desk")!
    const bar = barLook(p.look, resolveLook(p.look), p.desktop)
    expect(bar).toMatchObject({ margin: [0, 0, 0, 0], radius: 0, popupRadius: 14, height: 40, opacity: 0.7 })
  })
})
