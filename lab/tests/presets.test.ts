import { describe, expect, it } from "vitest"
import { scootPairs } from "../src/tokens/contrast"
import { FLAGSHIPS, PRESETS, presetByName } from "../src/tokens/presets"
import { followGap } from "../src/tokens/desktop"
import { validateSpec } from "../src/wallpaper/spec"
import { GAP_BY_ID } from "../src/fidelity"
import { activeGaps, validateLab } from "../src/tokens/lab-ext"
import { barLook, compositorLook, launchLook, notifyLook, resolveLook } from "../src/tokens/resolve"
import { exportLook, importLook } from "../src/tokens/toml"
import { validateLook } from "../src/tokens/validate"

describe("shipped looks as presets", () => {
  it("loads the eight shipped looks, flagships first (afterglow, the default, leads), and no lab proposals", () => {
    const shipped = PRESETS.filter((p) => p.origin === "shipped").map((p) => p.name)
    expect(shipped).toEqual([...FLAGSHIPS, "graphite", "matte-ink"])
    expect(shipped[0]).toBe("afterglow")
    expect(PRESETS.filter((p) => p.origin === "lab")).toEqual([])
  })

  it.each(PRESETS.map((p) => [p.name, p] as const))("%s validates and round-trips", (_, p) => {
    expect(validateLook(p.look)).toEqual([])
    const again = importLook(exportLook(p.look))
    expect(again.errors).toEqual([])
    expect(again.look).toEqual(p.look)
    // The wallpaper the look names is bundled, except an add-on look's,
    // whose photo is not free (tests/addon-looks.test.ts).
    if (p.origin !== "addon") expect(p.assets[p.look.wallpaper!.image!]).toBeTruthy()
  })

  it.each(PRESETS.map((p) => [p.name, p] as const))("%s passes scoot's refusing contrast pairs", (_, p) => {
    for (const pair of scootPairs(resolveLook(p.look), p.look).filter((x) => x.refuses)) expect(pair.passWcag, pair.name).toBe(true)
  })

  it("resolves hearth like the shipped renderer and its example desktop", () => {
    const p = presetByName("hearth")!
    const r = resolveLook(p.look)
    const c = compositorLook(p.look, r)
    // The calmed ring (ring-chroma 0.7) and the edge (ring-edge 0.14), as render_scoot writes them.
    expect(c).toMatchObject({ activeColor: "#c7856b", inactiveColor: "#ece8e124", cornerRadius: 14, ringWidth: 2, ringInactiveWidth: 1 })
    const bar = barLook(p.look, r, p.desktop)
    expect(bar).toMatchObject({ height: 36, margin: [12, 12, 12, 12], radius: 18, opacity: 1, padding: 14, spacing: 2, shadow: "soft" })
    expect(bar.ws).toMatchObject({ pillShape: "pill", pillInset: 8, itemGap: 4, inactiveColor: "#7d776f" })
    expect(p.desktop.layout.gap).toBe(12)
    expect(p.desktop.terminalAlpha).toBe(0.9)
    expect(bar.right).toEqual(["network", "volume", "battery", "clock"])
    expect(launchLook(p.look, r)).toMatchObject({ motion: "spring", motionMs: 240, shadow: "deep" })
    expect(notifyLook(p.look, r)).toMatchObject({ enter: "slide", motionMs: 240 })
  })

  it("linen's terminal is the light flagship's paper", () => {
    const p = presetByName("linen")!
    expect(p.look.polarity).toBe("light")
    expect(p.desktop.terminalAlpha).toBe(0.9)
  })
})

describe("the shipped looks' scenes and desktops", () => {
  const lab = PRESETS.filter((p) => p.origin === "shipped")

  it("lists the six flagships first, then the two alternates", () => {
    expect(lab.slice(0, FLAGSHIPS.length).map((p) => p.name)).toEqual(FLAGSHIPS)
    expect(lab.map((p) => p.name).sort()).toEqual(["afterglow", "frostline", "graphite", "hearth", "linen", "matte-ink", "nocturne", "sumi"])
  })

  // afterglow and linen wear credited photos instead (tested above).
  it.each(lab.filter((p) => !["afterglow", "linen"].includes(p.name)).map((p) => [p.name, p] as const))("%s: carries a valid wallpaper scene spec and its rendered WebP", (_, p) => {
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

  it("flagships sit on the one gap: the bar's inset and the card stack follow it", () => {
    for (const name of FLAGSHIPS) {
      const p = presetByName(name)!
      expect(p.desktop.layout.gap, name).toBe(12)
      expect(p.desktop.bar.marginGap, name).toBe(true)
      expect(p.desktop.notify.marginGap, name).toBe(true)
      const resolved = followGap({ ...p.desktop, layout: { ...p.desktop.layout, gap: 20 } })
      expect(resolved.bar.margin, name).toEqual([20, 20, 20, 20])
      expect(resolved.notify.marginPx, name).toBe(20)
      expect(followGap({ ...p.desktop, layout: { ...p.desktop.layout, gap: 0 } }).bar.margin, name).toEqual([0, 0, 0, 0])
      expect(p.desktop.notify.borderPx, name).toBe(1)
    }
  })

  it("reads launch.toml and notify.toml into the desktop", () => {
    const h = presetByName("hearth")!
    expect(h.desktop.launcher).toEqual({ widthEm: 34, rows: 8 })
    expect(h.desktop.notify).toEqual({ widthPx: 400, borderPx: 1, marginPx: 12, marginGap: true })
  })

  it("afterglow and linen wear their credited picture, not a scene: every landscape aspect bundled, no scene to redraw", () => {
    for (const name of ["afterglow", "linen"]) {
      const p = presetByName(name)!
      expect(p.look.lab?.["wallpaper-scene"], name).toBeUndefined()
      expect(p.look.wallpaper?.aspects, name).toBe("16:9,16:10,21:9,9:16")
      expect(Object.keys(p.assets).sort(), name).toEqual(["wallpaper.16x10.webp", "wallpaper.21x9.webp", "wallpaper.webp"])
      expect(p.look.license, name).toMatch(/^MIT AND /)
      expect(p.look.credits?.[0], name).toMatch(/^Wallpaper: .+ https:\/\//)
    }
  })
})

describe("example desktop files read as the real bar reads them", () => {
  it("takes bar.margin only in scootbar's grammar", async () => {
    const { parseMargin } = await import("../src/tokens/desktop")
    expect(parseMargin(0)).toEqual([0, 0, 0, 0])
    expect(parseMargin("8")).toEqual([8, 8, 8, 8])
    expect(parseMargin("8,16")).toEqual([8, 16, 8, 16])
    expect(parseMargin("8,16,0,16")).toEqual([8, 16, 0, 16])
    // scootbar refuses these, so the lab does too.
    for (const bad of ["8 16 0 16", "8, 16", "", "8,16,0,16,1", "-1", "1025", 1.5, -2])
      expect(() => parseMargin(bad), String(bad)).toThrow()
  })

  it("loads every shipped example desktop without a report", async () => {
    const { PRESET_ERRORS } = await import("../src/tokens/presets")
    expect(PRESET_ERRORS).toEqual([])
  })
})
