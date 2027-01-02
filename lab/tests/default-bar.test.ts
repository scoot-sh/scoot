import { describe, expect, it } from "vitest"
import { parse } from "smol-toml"
import { builtInBar, DEFAULT_BAR_SOURCE } from "../src/tokens/default-bar"
import { presetByName } from "../src/tokens/presets"
import { withBarAppColors } from "./scene-look"
import { barLook, resolveLook } from "../src/tokens/resolve"
import { appColor } from "../src/tokens/app-color"
import { moduleView, type Sample } from "../src/scene/bar/modules"

const sample: Sample = { title: "Field Notes", app: "firefox", clock: "09:41", look: "afterglow", volume: 40, showAll: false, unread: 0, dnd: false, agent: null, activities: [] }

describe("scootbar's built-in default bar (no bar.toml)", () => {
  it("is read from the file the binary embeds: three sections, the activities slot empty", () => {
    const file = parse(DEFAULT_BAR_SOURCE) as Record<string, unknown>
    const bar = builtInBar()
    expect(bar.left).toEqual(["workspaces", "minimap", "window-title"])
    expect(bar.center).toEqual(["activities"])
    expect(bar.right).toEqual(["agent", "network", "volume", "battery", "bluetooth", "media", "brightness", "tray", "notifications", "clock", "power"])
    expect(bar.left).toEqual(file.left)
    expect(bar.right).toEqual(file.right)
    // margin = "gap": the layout gap on every side (the default 12).
    expect(bar.marginGap).toBe(true)
    expect(bar.margin).toEqual([12, 12, 12, 12])
    expect(bar.bluetoothConnectedOnly).toBe(true)
    expect(bar.builtIn).toBe(true)
  })

  it("sits under the look: the look's radius, opacity and colors win, its margins and modules stay", () => {
    const p = presetByName("afterglow")!
    const r = resolveLook(p.look)
    const bar = barLook(p.look, r, { ...p.desktop, bar: builtInBar() })
    const bare = barLook(p.look, r, { ...p.desktop, bar: { ...p.desktop.bar, radius: undefined, opacity: undefined } })
    expect(bar.radius).toBe(bare.radius)
    expect(bar.opacity).toBe(bare.opacity)
    expect(bar.colors).toEqual(bare.colors)
    // margin = "gap", resolved: the layout gap on every side (the default 12).
    expect(bar.margin).toEqual([12, 12, 12, 12])
    expect(bar.right).toContain("notifications")
  })

  it("gives work that goes on room only while it does", () => {
    const bar = builtInBar()
    const p = presetByName("afterglow")!
    const look = barLook(p.look, resolveLook(p.look), { ...p.desktop, bar })
    expect(moduleView("activities", look, sample, false)).toBeNull()
    const work = [{ app: "foot", value: 63, summary: "a build" }, { app: "firefox", value: 5, summary: "a download" }]
    expect(moduleView("activities", look, { ...sample, activities: work }, false)!.text).toBe("foot 63% · firefox 5%")
  })

  it("gives an agent's chip room only while one is at work", () => {
    const bar = builtInBar()
    const p = presetByName("afterglow")!
    const look = barLook(p.look, resolveLook(p.look), { ...p.desktop, bar })
    expect(moduleView("agent", look, sample, false)).toBeNull()
    expect(moduleView("agent", look, { ...sample, agent: "" }, false)!.text).toBe("Agent")
    expect(moduleView("agent", look, { ...sample, agent: "runs the tests" }, false)!.text).toBe("Agent · runs the tests")
  })

  it("draws its own path icons, hides an idle bluetooth and dots the title in its app's color", () => {
    // A look that keeps the app colors in its bar (scootbar's default); afterglow and linen leave them out (below).
    const p = presetByName("afterglow")!
    const look = withBarAppColors(p.look)
    const bar = barLook(look, resolveLook(look), { ...p.desktop, bar: builtInBar() })
    const network = moduleView("network", bar, sample, false)!
    expect(network.icon).toMatch(/^M/)
    expect(moduleView("bluetooth", bar, sample, false)).toBeNull()
    const title = moduleView("window-title", bar, sample, false)!
    expect(title.dot).toBe(appColor("firefox", bar.colors.background, bar.colors.foreground)!.fill)
    // A title icon set: no dot (scootbar draws one or the other).
    const iconBar = { ...bar, icons: { ...bar.icons, "window-title.icon": "x" } }
    expect(moduleView("window-title", iconBar, sample, false)!.dot).toBeUndefined()
  })

  it("leaves the title's dot and the minimap's app colors out of afterglow's and linen's bars, as their looks say", () => {
    for (const name of ["afterglow", "linen"]) {
      const p = presetByName(name)!
      const bar = barLook(p.look, resolveLook(p.look), { ...p.desktop, bar: builtInBar() })
      expect(bar.titleDot, name).toBe(false)
      expect(bar.minimapAppColors, name).toBe(false)
      expect(moduleView("window-title", bar, sample, false)!.dot, name).toBeUndefined()
      // A user's bar.toml that asks for the dot wins over the look, as scootbar's does.
      const mine = barLook(p.look, resolveLook(p.look), { ...p.desktop, bar: { ...builtInBar(), titleDot: true } })
      expect(mine.titleDot, name).toBe(true)
    }
    const p = presetByName("afterglow")!
    const colorful = withBarAppColors(p.look)
    expect(barLook(colorful, resolveLook(colorful), { ...p.desktop, bar: builtInBar() }).minimapAppColors).toBe(true)
  })
})
