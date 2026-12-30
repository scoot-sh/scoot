// The lab's store and controls: presets that fail to load, drafts kept per
// look, restored storage, the empty-workspace terminal, token paths, the
// keyboard and extends resolution.
import { beforeEach, describe, expect, it } from "vitest"
import { getToken, setToken } from "../src/edit"
import { handleKey, KEYMAP } from "../src/keyboard"
import {
  applyPreset,
  isModified,
  openTerminal,
  resetScene,
  restoreDesktop,
  restoreLook,
  restoreState,
  revertLook,
  state,
} from "../src/state"
import { defaultDesktop } from "../src/tokens/desktop"
import { buildPresets, mergePresets, PRESETS, type PresetError } from "../src/tokens/presets"
import { resolveExtends } from "../src/tokens/resolve"
import { emptyLook } from "../src/tokens/schema"
import { distribute, columnWidth, scrollIntoView } from "../src/scene/layout"
import { MINIMAL } from "./fixtures"

const key = (code: string, mods: Partial<KeyboardEvent> = {}) =>
  ({ key: code === "Escape" ? "Escape" : "", code, altKey: true, shiftKey: false, ctrlKey: false, metaKey: false, target: null, ...mods }) as KeyboardEvent

beforeEach(() => {
  state.drafts = {}
  applyPreset(PRESETS[0]!.name, "a", { fresh: true })
  revertLook()
  resetScene()
  state.surfaces.lock = false
})

describe("presets", () => {
  it("a look that fails to load is reported and skipped, never thrown", () => {
    const errors: PresetError[] = []
    const presets = buildPresets(
      {
        "../../../looks/good/look.toml": MINIMAL,
        "../../../looks/bad/look.toml": MINIMAL.replace('title = "Tiny"', 'title = "a = b"'),
        "../../../looks/broken/look.toml": "[palette",
      },
      errors,
    )
    expect(presets.map((p) => p.name)).toEqual(["tiny"])
    expect(errors.map((e) => e.dir).sort()).toEqual(["bad", "broken"])
  })

  it("a lab look that shadows a shipped one is reported and skipped", () => {
    const errors: PresetError[] = []
    const shipped = buildPresets({ "../../../looks/tiny/look.toml": MINIMAL }, errors)
    const lab = buildPresets({ "../looks/tiny/look.toml": MINIMAL.replace('title = "Tiny"', 'title = "Tiny lab"') }, errors, "lab")
    const merged = mergePresets(shipped, lab, errors)
    expect(merged.map((p) => `${p.origin}:${p.look.title}`)).toEqual(["shipped:Tiny"])
    expect(errors).toHaveLength(1)
    expect(errors[0]!.errors[0]!.message).toMatch(/shadows a shipped look/)
  })

  it("an add-on look lists after the shipped ones, and one that shadows a shipped look is reported and skipped", () => {
    const errors: PresetError[] = []
    const shipped = buildPresets({ "../../../looks/tiny/look.toml": MINIMAL }, errors)
    const addon = buildPresets(
      {
        "../../../addons/looks/tiny/look.toml": MINIMAL.replace('title = "Tiny"', 'title = "Tiny add-on"'),
        "../../../addons/looks/wee/look.toml": MINIMAL.replace('name = "tiny"', 'name = "wee"').replace('title = "Tiny"', 'title = "Wee"'),
      },
      errors,
      "addon",
    )
    const lab = buildPresets({ "../looks/wee/look.toml": MINIMAL.replace('name = "tiny"', 'name = "wee"').replace('title = "Tiny"', 'title = "Wee lab"') }, errors, "lab")
    const merged = mergePresets(shipped, lab, errors, addon)
    expect(merged.map((p) => `${p.origin}:${p.look.title}`)).toEqual(["shipped:Tiny", "addon:Wee"])
    expect(errors.map((e) => e.errors[0]!.message)).toEqual([expect.stringMatching(/add-on look tiny shadows a shipped look/), expect.stringMatching(/lab look wee shadows a shipped look or an add-on look/)])
  })
})

describe("drafts (next look keeps edits)", () => {
  it("Alt+Shift+T sets the edited look aside and brings it back", () => {
    const first = state.basePreset
    expect(setToken("palette.accent", "#123456")).toBeNull()
    expect(isModified()).toBe(true)
    for (let i = 0; i < PRESETS.length; i++) handleKey(key("KeyT", { shiftKey: true }))
    expect(state.basePreset).toBe(first)
    expect(state.look.palette.accent).toBe("#123456")
  })

  it("fresh loads the shipped look and revert drops the draft", () => {
    const first = state.basePreset
    setToken("palette.accent", "#123456")
    applyPreset(PRESETS[1]!.name)
    expect(state.drafts[first]?.look.palette.accent).toBe("#123456")
    applyPreset(first, "a", { fresh: true })
    expect(state.look.palette.accent).toBe(PRESETS[0]!.look.palette.accent)
    setToken("palette.accent", "#654321")
    expect(revertLook()).toBe(true)
    expect(isModified()).toBe(false)
    expect(state.drafts[first]).toBeUndefined()
  })
})

describe("storage", () => {
  it("restores a valid look and refuses stale or malformed ones", () => {
    expect(restoreLook(PRESETS[1]!.look)?.name).toBe(PRESETS[1]!.name)
    expect(restoreLook({ schema: 1, name: "x" })).toBeNull()
    expect(restoreLook({ schema: 2 })).toBeNull()
    expect(restoreLook("nope")).toBeNull()
    expect(restoreLook({ ...PRESETS[0]!.look, palette: { accent: 3 } })).toBeNull()
    expect(restoreDesktop(defaultDesktop())).not.toBeNull()
    expect(restoreDesktop({ ...defaultDesktop(), layout: { gap: "big" } })).toBeNull()
    expect(restoreDesktop(null)).toBeNull()
  })

  it("a bad saved state falls back to the default look", () => {
    const before = JSON.stringify(state.look)
    restoreState("{not json")
    restoreState(JSON.stringify({ look: { schema: 1, fonts: null }, desktop: { bar: 1 }, fidelity: "x", drafts: { nope: 1 } }))
    restoreState(JSON.stringify(null))
    expect(JSON.stringify(state.look)).toBe(before)
    expect(state.drafts).toEqual({})
  })
})

describe("scene", () => {
  it("opening a terminal on an empty workspace focuses it", () => {
    state.workspaces[0]!.columns = []
    state.workspaces[0]!.focused = 0
    openTerminal()
    expect(state.workspaces[0]!.columns).toHaveLength(1)
    expect(state.workspaces[0]!.focused).toBe(0)
    openTerminal()
    expect(state.workspaces[0]!.focused).toBe(1)
  })

  it("Alt+Shift+L moves the column right; Alt+Escape locks", () => {
    // Workspace 2 (files, chat, editor) has several columns in every layout preset.
    state.activeWorkspace = 1
    const ws = state.workspaces[1]!
    ws.focused = 0
    const id = ws.columns[0]!.windows[0]!.id
    handleKey(key("KeyL", { shiftKey: true }))
    expect(ws.focused).toBe(1)
    expect(ws.columns[1]!.windows[0]!.id).toBe(id)
    expect(state.surfaces.lock).toBe(false)
    handleKey(key("Escape"))
    expect(state.surfaces.lock).toBe(true)
    handleKey(key("Escape", { altKey: false }))
    expect(state.surfaces.lock).toBe(false)
    expect(KEYMAP.find(([, what]) => what === "lock")?.[0]).toBe("⌘ Esc")
  })
})

describe("token paths", () => {
  it("desktop paths are allowlisted with types and ranges", () => {
    expect(setToken("desktop.layout.gap", 16)).toBeNull()
    expect(state.desktop.layout.gap).toBe(16)
    expect(setToken("desktop.layout.gap", "8")).toBeNull()
    expect(state.desktop.layout.gap).toBe(8)
    expect(setToken("desktop.layout.gap", -1)).toMatch(/must be 0 to 200/)
    expect(setToken("desktop.layout.gap", 1.5)).toMatch(/whole number/)
    expect(setToken("desktop.bar.edge", "left")).toMatch(/one of/)
    expect(setToken("desktop.bar.left", ["clock"])).toMatch(/not a desktop setting/)
    expect(setToken("desktop.layout", {})).toMatch(/not a desktop setting/)
    expect(setToken("desktop.layout.gap", null)).toMatch(/cannot be unset/)
    expect(setToken("desktop.terminalAlpha", null)).toBeNull()
    expect(state.desktop.terminalAlpha).toBeNull()
  })

  it("refuses __proto__, constructor and prototype everywhere", () => {
    for (const path of [
      "__proto__.polluted",
      "desktop.__proto__.polluted",
      "desktop.constructor.prototype.polluted",
      "apps.__proto__.x",
      "apps.constructor.x",
      "lab.constructor",
      "palette.constructor",
    ]) {
      expect(setToken(path, 1), path).not.toBeNull()
      expect(getToken(path), path).toBeUndefined()
    }
    expect(({} as Record<string, unknown>).polluted).toBeUndefined()
  })

  it("app keys take the override keys and scoot-look's ranges", () => {
    expect(setToken("apps.scoot.wallpaper.output.DP-1.color", "#112233")).toBeNull()
    expect(getToken("apps.scoot.wallpaper.output.DP-1.color")).toBe("#112233")
    expect(setToken("apps.scootbar.workspaces.item-gap", 0)).toBeNull()
    expect(setToken("apps.scootbar.bar.radius", 600)).not.toBeNull()
    expect(setToken("apps.scootbar.clock.icon", "a!")).not.toBeNull()
  })
})

describe("layout (scoot-core)", () => {
  it("a column wider than the viewport aligns its start", () => {
    expect(scrollIntoView(0, [930, 2400, 930], 20, 1, 1880)).toBe(950)
    expect(scrollIntoView(2000, [930, 2400, 930], 20, 1, 1880)).toBe(950)
  })
  it("honors minimum sizes", () => {
    expect(columnWidth(1880, 20, 1 / 3, 800)).toBe(800)
    expect(distribute(101, 2, 10, [70, 0])).toEqual([70, 21])
    // Both minimums capped at 39 so the other keeps 1, then overflowing, as layout.rs does.
    expect(distribute(50, 2, 10, [100, 100])).toEqual([39, 39])
    expect(distribute(5, 3, 10, [])).toEqual([1, 1, 1])
  })
})

describe("extends (resolved.rs apply)", () => {
  const base = () => {
    const b = emptyLook("base")
    b.palette = { background: "#000000", foreground: "#ffffff", dim: "#777777", accent: "#ff0000", urgent: "#00ff00" }
    b.wallpaper = { image: "wp.png", mode: "fit" }
    b.credits = ["base author"]
    b.fonts = { ui: "Inter", files: { ui: "fonts/a.ttf" } }
    b.apps = { scootbar: { "bar.padding": 4, "bar.spacing": 2 } }
    return b
  }
  it("a child's [wallpaper] replaces the whole section", () => {
    const child = emptyLook("child")
    child.extends = "base"
    child.wallpaper = { color: "#112233" }
    const merged = resolveExtends(child, (n) => (n === "base" ? base() : undefined))
    expect(merged.wallpaper).toEqual({ color: "#112233" })
  })
  it("an empty credits list keeps the base's; tables merge per key", () => {
    const child = emptyLook("child")
    child.extends = "base"
    child.credits = []
    child.fonts = { sans: "Noto Sans", files: { mono: "fonts/m.ttf" } }
    child.apps = { scootbar: { "bar.padding": 9 } }
    const merged = resolveExtends(child, (n) => (n === "base" ? base() : undefined))
    expect(merged.credits).toEqual(["base author"])
    expect(merged.fonts).toEqual({ ui: "Inter", sans: "Noto Sans", files: { ui: "fonts/a.ttf", mono: "fonts/m.ttf" } })
    expect(merged.apps.scootbar).toEqual({ "bar.padding": 9, "bar.spacing": 2 })
    expect(merged.wallpaper).toEqual({ image: "wp.png", mode: "fit" })
    expect(merged.name).toBe("child")
  })
})

describe("storage round trip", () => {
  it("restores look, preset, desktop, fidelity and drafts saved by the lab", () => {
    const other = PRESETS[1]!
    const saved = JSON.stringify({
      look: { ...other.look, palette: { ...other.look.palette, accent: "#abcdef" } },
      basePreset: other.name,
      desktop: other.desktop,
      fidelity: "native",
      drafts: { [PRESETS[0]!.name]: { look: PRESETS[0]!.look, desktop: PRESETS[0]!.desktop }, ["__proto__"]: { look: 1 } },
    })
    restoreState(saved)
    expect(state.basePreset).toBe(other.name)
    expect(state.look.palette.accent).toBe("#abcdef")
    expect(state.fidelity).toBe("native")
    expect(Object.keys(state.drafts)).toEqual([PRESETS[0]!.name])
    state.fidelity = "aspirational"
  })

  it("a saved state naming a removed look keeps the current preset and drops its draft", () => {
    // hearth was deleted with the other looks built on agent-generated
    // wallpapers; a browser that saved it before restores without it.
    const base = state.basePreset
    restoreState(
      JSON.stringify({
        look: PRESETS[0]!.look,
        basePreset: "hearth",
        desktop: PRESETS[0]!.desktop,
        drafts: { hearth: { look: PRESETS[0]!.look, desktop: PRESETS[0]!.desktop } },
      }),
    )
    expect(PRESETS.map((p) => p.name)).not.toContain("hearth")
    expect(state.basePreset).toBe(base)
    expect(state.drafts).not.toHaveProperty("hearth")
  })

  it("a desktop whose module list holds numbers is refused", () => {
    expect(restoreDesktop({ ...defaultDesktop(), bar: { ...defaultDesktop().bar, left: [1] } })).toBeNull()
  })
})

describe("review fixes", () => {
  it("restoreDesktop checks each leaf's range, not only its type", () => {
    const d = defaultDesktop()
    expect(restoreDesktop({ ...d, layout: { ...d.layout, gap: 9999 } })).toBeNull()
    expect(restoreDesktop({ ...d, notify: { ...d.notify, borderPx: 99 } })).toBeNull()
    expect(restoreDesktop({ ...d, animation: { ...d.animation, easing: "bouncy" } })).toBeNull()
    expect(restoreDesktop({ ...d, terminalAlpha: 0.9 })).not.toBeNull()
  })

  it("the launcher is Mod+d only: Mod+Space is scoot's toggle-floating-focus", () => {
    expect(KEYMAP.some(([k]) => k.includes("Space"))).toBe(false)
    expect(KEYMAP.some(([k, v]) => k === "⌘ d" && v === "launcher")).toBe(true)
    state.surfaces.launcher = false
    handleKey(key("Space"))
    expect(state.surfaces.launcher).toBe(false)
    handleKey(key("KeyD"))
    expect(state.surfaces.launcher).toBe(true)
    state.surfaces.launcher = false
  })
})
