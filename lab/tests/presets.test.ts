import { describe, expect, it } from "vitest"
import { scootPairs } from "../src/tokens/contrast"
import { FLAGSHIPS, PRESETS, presetByName } from "../src/tokens/presets"
import { validateSpec } from "../src/wallpaper/spec"
import { GAP_BY_ID } from "../src/fidelity"
import { activeGaps, validateLab } from "../src/tokens/lab-ext"
import { accentFromGradient, type Stop } from "../src/tokens/wallpaper"
import afterglow from "../src/looks/afterglow/gradient.json"
import { barLook, compositorLook, launchLook, notifyLook, resolveLook } from "../src/tokens/resolve"
import { exportLook, importLook } from "../src/tokens/toml"
import { validateLook } from "../src/tokens/validate"

describe("shipped looks as presets", () => {
  it("loads all five shipped looks first, default first, then the lab looks", () => {
    expect(PRESETS.filter((p) => p.origin === "shipped").map((p) => p.name)).toEqual(["ginger-night", "moonrise", "music-desk", "radial-burst", "vinyl-sunset"])
    expect(PRESETS.slice(0, 5).every((p) => p.origin === "shipped")).toBe(true)
    expect(PRESETS.slice(5).every((p) => p.origin === "lab")).toBe(true)
  })

  it.each(PRESETS.map((p) => [p.name, p] as const))("%s validates and round-trips", (_, p) => {
    expect(validateLook(p.look)).toEqual([])
    const again = importLook(exportLook(p.look))
    expect(again.errors).toEqual([])
    expect(again.look).toEqual(p.look)
    // The wallpaper the look names is bundled.
    expect(p.assets[p.look.wallpaper!.image!]).toBeTruthy()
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

describe("lab looks as presets", () => {
  const lab = PRESETS.filter((p) => p.origin === "lab")

  it("lists the six flagships first, then the two alternates", () => {
    expect(lab.slice(0, FLAGSHIPS.length).map((p) => p.name)).toEqual(FLAGSHIPS)
    expect(lab.map((p) => p.name).sort()).toEqual(["afterglow", "frostline", "graphite", "hearth", "linen", "matte-ink", "nocturne", "sumi"])
  })

  it.each(lab.map((p) => [p.name, p] as const))("%s: carries a valid wallpaper scene spec and its rendered WebP", (_, p) => {
    expect(p.look.lab?.["wallpaper-scene"], p.name).toBeTruthy()
    expect(validateSpec(p.look.lab!["wallpaper-scene"]).errors).toEqual([])
    expect(p.look.wallpaper?.image).toBe("wallpaper.webp")
    expect(p.assets["wallpaper.webp"]).toBeTruthy()
  })

  it.each(lab.map((p) => [p.name, p] as const))("%s: lab tokens validate and every gap they name is known", (_, p) => {
    expect(validateLab(p.look.lab ?? {})).toEqual([])
    for (const id of activeGaps(p.look.lab)) expect(GAP_BY_ID.has(id), id).toBe(true)
  })

  it.each(lab.map((p) => [p.name, p] as const))("%s: its own desktop config, with a capsule or flush bar and a real gap", (_, p) => {
    const bar = barLook(p.look, resolveLook(p.look), p.desktop)
    expect(p.desktop.layout.gap).toBeGreaterThanOrEqual(6)
    // A floating bar is a capsule: radius = height/2, never more.
    if (bar.margin[0] > 0) expect(bar.radius).toBeLessThanOrEqual(Math.floor(bar.height / 2))
    // The focus ring fits the gap (the compositor clamps it to gap/2).
    expect(resolveLook(p.look).ringWidth).toBeLessThanOrEqual(Math.floor(p.desktop.layout.gap / 2))
  })

  it("flagships float the bar half a gap from the top and align its sides with the windows", () => {
    for (const name of FLAGSHIPS) {
      const p = presetByName(name)!
      const gap = p.desktop.layout.gap
      expect(p.desktop.bar.margin, name).toEqual([gap / 2, gap, 0, gap])
      expect(p.desktop.notify.borderPx, name).toBe(1)
    }
  })

  it("reads launch.toml and notify.toml into the desktop", () => {
    const h = presetByName("hearth")!
    expect(h.desktop.launcher).toEqual({ widthEm: 34, rows: 8 })
    expect(h.desktop.notify).toEqual({ widthPx: 400, borderPx: 1, marginPx: 16 })
  })

  it("afterglow's accent is the one its wallpaper gradient implies", () => {
    const p = presetByName("afterglow")!
    const accent = accentFromGradient(afterglow.stops as Stop[], p.look.palette.background!)
    expect(p.look.palette.accent?.toLowerCase()).toBe(accent)
    expect(p.look.palette.focus?.toLowerCase()).toBe(accent)
  })
})
