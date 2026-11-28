// The agent bridge's argument checks.
import { beforeAll, describe, expect, it } from "vitest"
import { state } from "../src/state"

// agent.ts publishes itself on `window` and registers WebMCP tools on
// `document`; the node test environment has neither.
let lab: typeof import("../src/agent").lab
beforeAll(async () => {
  const g = globalThis as { window?: unknown; document?: unknown }
  g.window ??= globalThis
  g.document ??= {}
  lab = (await import("../src/agent")).lab
})

describe("agent bridge", () => {
  it("setBarLayout refuses anything but example or all", () => {
    expect(lab.setBarLayout("all")).toEqual({ ok: true })
    expect(state.barLayout).toBe("all")
    expect(lab.setBarLayout("sideways" as "all").ok).toBe(false)
    expect(state.barLayout).toBe("all")
  })

  it("importLook returns errors for malformed files, never throws", () => {
    const r = lab.importLook('schema = 1\nname = "x"\ncredits = "me"\n')
    expect(r.ok).toBe(false)
    expect(r.errors.length).toBeGreaterThan(0)
  })

  it("setBadges, setOutput and toggleSurface refuse bad arguments", () => {
    expect(lab.setBadges("false" as unknown as boolean).ok).toBe(false)
    expect(lab.setBadges(false)).toEqual({ ok: true })
    expect(state.badges).toBe(false)
    lab.setBadges(true)
    expect(lab.setOutput("toString" as "1920x1080").ok).toBe(false)
    expect(lab.setOutput("__proto__" as "1920x1080").ok).toBe(false)
    expect(state.output).toBe("1920x1080")
    expect(lab.toggleSurface("agent", "yes" as unknown as boolean).ok).toBe(false)
    expect(lab.toggleSurface("constructor" as "agent").ok).toBe(false)
  })
})

describe("agent bridge: never throws", () => {
  it("seed and token setters refuse bad input with { ok: false }", () => {
    for (const r of [
      lab.generateFromSeeds({ base: "zz", accent: "#ff0000" }),
      lab.generateFromSeeds({ base: "#101010", accent: "#ff0000", contrast: Number.NaN }),
      lab.generateFromSeeds(null as never),
      lab.setTokens(null as never),
      lab.setTokens([] as never),
      lab.importLook(42 as never),
    ])
      expect(r.ok).toBe(false)
  })

  it("scene refuses workspace indexes that are not whole numbers in range", () => {
    const before = state.activeWorkspace
    for (const bad of [1.5, true, "1", -1, 99, Number.NaN])
      expect(lab.scene("workspace", bad as never).ok, String(bad)).toBe(false)
    expect(state.activeWorkspace).toBe(before)
    expect(lab.scene("workspace", 1).ok).toBe(true)
    expect(state.activeWorkspace).toBe(1)
    expect(lab.scene("sideways" as never).ok).toBe(false)
    lab.scene("workspace", 0)
  })

  it("composeWallpaper validates, applies and reports subjects", () => {
    expect(lab.composeWallpaper({ version: 1, layers: [{ type: "volcano" }] }).ok).toBe(false)
    expect(lab.composeWallpaper("not json" as never).ok).toBe(false)
    const r = lab.composeWallpaper({ version: 1, seed: 7, layers: [{ type: "sky" }, { type: "sun" }, { type: "ridges" }] })
    expect(r.ok).toBe(true)
    if (r.ok) {
      expect(r.file).toMatch(/^wallpaper-[0-9a-f]{8}\.webp$/)
      expect(state.look.wallpaper?.image).toBe(r.file)
      expect(state.look.lab?.["wallpaper-scene"]?.layers).toHaveLength(3)
    }
  })

  it("generateLook builds a named look from seeds and a spec; refuses bad names", () => {
    expect(lab.generateLook({ seeds: { base: "#101418", accent: "#7aa2f7" }, name: "Bad Name" }).ok).toBe(false)
    expect(lab.generateLook({ seeds: { base: "#101418", accent: "#7aa2f7" }, name: "hearth" }).ok).toBe(false)
    expect(lab.generateLook({ seeds: { base: "#101418", accent: "#7aa2f7" }, name: "ok-name", wallpaperSpec: { version: 1, layers: [] } }).ok).toBe(false)
    const r = lab.generateLook({ seeds: { base: "#101418", accent: "#7aa2f7", contrast: 70 }, name: "harbor", title: "Harbor" })
    expect(r.ok).toBe(true)
    expect(state.look.name).toBe("harbor")
    expect(state.look.polarity).toBe("dark")
    expect(state.look.lab?.["wallpaper-scene"]).toBeTruthy()
  })

  it("critique returns machine-readable checks (the pixel check needs a browser)", async () => {
    const r = await lab.critique()
    expect(r.ok).toBe(true)
    if (r.ok) {
      expect(r.look).toBe("harbor")
      expect(r.wallpaper.scene).toBe(true)
      expect(r.wallpaper.bar.note).toContain("browser")
      expect(r.wallpaper.subjects.length).toBeGreaterThan(0)
      expect(Object.keys(r.gaps.costs)).toEqual(["free", "cheap", "moderate", "expensive"])
      expect(Array.isArray(r.issues)).toBe(true)
    }
    expect((await lab.critique("c" as never)).ok).toBe(false)
  })

  it("exportLook returns look.toml, the scene JSON and look.nix", () => {
    const r = lab.exportLook()
    expect(r.ok).toBe(true)
    if (r.ok) {
      expect(r.toml).toContain('name = "harbor"')
      expect(JSON.parse(r.scene!).version).toBe(1)
      expect(r.nix).toContain('programs.scoot.look = lib.mkDefault "harbor";')
    }
    lab.applyLook("hearth", "a", { fresh: true })
  })

  it("setNotifications and the wallpaper catalog actions", () => {
    expect(lab.setNotifications(0).ok).toBe(false)
    expect(lab.setNotifications(2).ok).toBe(true)
    expect(state.notifyCount).toBe(2)
    expect(lab.describeCatalog().primitives.length).toBeGreaterThan(20)
    expect(lab.validateWallpaper({ version: 1, layers: [{ type: "sky" }] }).ok).toBe(true)
    expect((lab.wallpaperSchema() as { title: string }).title).toBe("scoot wallpaper scene")
  })
})
