// The scene's layout presets: wallpaper-forward (the look-review desktop:
// one half-width column and a floating terminal, about half the output
// left to the wallpaper) and classic (the earlier hero), and the floating
// layer they rely on.
import { afterEach, beforeAll, describe, expect, it } from "vitest"
import { LAYOUT_PRESETS, OUTPUTS, initialWorkspaces, resetScene, setLayoutPreset, state, type OutputKey, type WorkspaceModel } from "../src/state"
import { buildTheme } from "../src/scene/theme"
import { placeWindows } from "../src/scene/strip"
import { columnWidth, usableArea, type Rect } from "../src/scene/layout"
import { windowRects } from "../src/design"
import { switcherCards } from "../src/tokens/switcher"

let lab: typeof import("../src/agent").lab
const tools = new Map<string, { execute: (i: Record<string, unknown>) => unknown }>()
beforeAll(async () => {
  const g = globalThis as unknown as { window?: unknown; document?: Record<string, unknown> }
  g.window ??= globalThis
  g.document ??= {}
  g.document.modelContext = { registerTool: async (t: { name: string; execute: (i: Record<string, unknown>) => unknown }) => void tools.set(t.name, t) }
  lab = (await import("../src/agent")).lab
})
afterEach(() => {
  state.output = "1920x1080"
  setLayoutPreset("wallpaper-forward")
})

const theme = () => buildTheme(state.look, state.desktop, state.basePreset, "native")
const shape = (wss: WorkspaceModel[]) =>
  wss.map((ws) => ({
    focused: ws.focused,
    columns: ws.columns.map((c) => ({ width: c.width, focused: c.focused, windows: c.windows.map((w) => [w.kind, w.title, w.app]) })),
    floating: (ws.floating ?? []).map((f) => [f.window.kind, f.window.title, f.window.app, f.w, f.h, f.cx, f.cy]),
  }))

/** The share of `area` no rect covers, sampled on a 4 px grid. */
function uncovered(area: Rect, rects: Rect[]): number {
  let free = 0
  let all = 0
  for (let y = area.y + 2; y < area.y + area.h; y += 4)
    for (let x = area.x + 2; x < area.x + area.w; x += 4) {
      all++
      if (!rects.some((r) => x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h)) free++
    }
  return free / all
}

function areaOf(): Rect {
  const t = theme()
  const bar = state.surfaces.bar ? { edge: t.bar.edge, exclusive: t.bar.height + (t.bar.edge === "top" ? t.bar.margin[0] : t.bar.margin[2]) } : null
  return usableArea(OUTPUTS[state.output], t.desktop.layout.gap, bar)
}

describe("layout presets", () => {
  it("name wallpaper-forward, classic and settings, and the lab opens on wallpaper-forward", () => {
    expect([...LAYOUT_PRESETS]).toEqual(["wallpaper-forward", "classic", "settings"])
    resetScene()
    expect(state.layoutPreset).toBe("wallpaper-forward")
    expect(shape(state.workspaces)).toEqual(shape(initialWorkspaces("wallpaper-forward")))
    expect(state.activeWorkspace).toBe(0)
  })

  it("settings opens the settings window afloat over the default's column", () => {
    const ws = initialWorkspaces("settings")[0]!
    expect(ws.columns[0]!.windows.map((w) => w.kind)).toEqual(["browser", "music"])
    expect(ws.floating?.map((f) => [f.window.kind, f.w, f.h])).toEqual([["settings", 900, 680]])
  })

  it("wallpaper-forward's first workspace is one half-width column (browser over music) and a floating terminal", () => {
    const ws = initialWorkspaces("wallpaper-forward")[0]!
    expect(ws.columns).toHaveLength(1)
    const col = ws.columns[0]!
    expect(state.desktop.layout.columnWidths[col.width]).toBeCloseTo(0.5)
    expect(col.windows.map((w) => w.kind)).toEqual(["browser", "music"])
    expect(ws.floating?.map((f) => f.window.kind)).toEqual(["fastfetch"])
  })

  // The floating terminal keeps its size in px, as a real one does, so it
  // takes a larger share of a small output.
  const AT_LEAST: Record<OutputKey, number> = { "1920x1080": 0.4, "2560x1080": 0.4, "1280x800": 0.33 }
  for (const out of Object.keys(OUTPUTS) as OutputKey[])
    it(`wallpaper-forward leaves about half the usable area to the wallpaper at ${out}`, () => {
      state.output = out
      setLayoutPreset("wallpaper-forward")
      const share = uncovered(areaOf(), windowRects(theme()))
      expect(share).toBeGreaterThanOrEqual(AT_LEAST[out])
      expect(share).toBeLessThanOrEqual(0.6)
    })

  it("classic is the earlier hero desktop, which covers about two thirds", () => {
    setLayoutPreset("classic")
    const ws = state.workspaces[0]!
    expect(ws.columns.map((c) => c.windows.map((w) => w.kind))).toEqual([["fastfetch", "music"], ["browser"]])
    expect(ws.floating ?? []).toEqual([])
    expect(uncovered(areaOf(), windowRects(theme()))).toBeLessThan(0.4)
  })

  it("workspaces 2 to 4 are the same in both presets", () => {
    expect(shape(initialWorkspaces("classic").slice(1))).toEqual(shape(initialWorkspaces("wallpaper-forward").slice(1)))
    expect(initialWorkspaces("classic")).toHaveLength(4)
    expect(initialWorkspaces("wallpaper-forward")).toHaveLength(4)
  })

  it("an unknown preset is refused and leaves the scene as it was", () => {
    setLayoutPreset("classic")
    state.activeWorkspace = 2
    const before = shape(state.workspaces)
    for (const bad of ["", "Wallpaper-Forward", "dense", 3, null, undefined, {}]) expect(setLayoutPreset(bad), String(bad)).toBe(false)
    expect(state.layoutPreset).toBe("classic")
    expect(state.activeWorkspace).toBe(2)
    expect(shape(state.workspaces)).toEqual(before)
  })

  it("selecting a preset starts its first workspace", () => {
    state.activeWorkspace = 3
    expect(setLayoutPreset("classic")).toBe(true)
    expect(state.activeWorkspace).toBe(0)
    expect(state.layoutPreset).toBe("classic")
  })
})

describe("the agent bridge and WebMCP select a preset", () => {
  it("lab.setLayoutPreset applies a preset and refuses anything else", () => {
    expect(lab.setLayoutPreset("classic")).toEqual({ ok: true, preset: "classic" })
    expect(state.layoutPreset).toBe("classic")
    const r = lab.setLayoutPreset("nope")
    expect(r.ok).toBe(false)
    expect(state.layoutPreset).toBe("classic")
  })
  it("lab_set_layout_preset is a tool", async () => {
    const tool = tools.get("lab_set_layout_preset")
    expect(tool).toBeDefined()
    await tool!.execute({ preset: "wallpaper-forward" })
    expect(state.layoutPreset).toBe("wallpaper-forward")
  })
  it("the scene snapshot names the preset", () => {
    setLayoutPreset("classic")
    expect((lab.snapshot() as unknown as { layoutPreset: string }).layoutPreset).toBe("classic")
  })
})

describe("the floating layer", () => {
  it("never changes the strip: columns place the same with and without it", () => {
    const ws = initialWorkspaces("wallpaper-forward")[0]!
    const bare: WorkspaceModel = { ...ws, floating: [] }
    const t = theme()
    const area = areaOf()
    const widths = ws.columns.map((c) => columnWidth(area.w, t.desktop.layout.gap, t.desktop.layout.columnWidths[c.width]!))
    const tiled = placeWindows(ws, area, widths, t.desktop.layout.gap).filter((w) => !w.floating)
    expect(tiled).toEqual(placeWindows(bare, area, widths, t.desktop.layout.gap))
  })

  it("draws above the strip, unfocused, inside the usable area at every output", () => {
    for (const out of Object.keys(OUTPUTS) as OutputKey[]) {
      state.output = out
      const ws = initialWorkspaces("wallpaper-forward")[0]!
      const area = areaOf()
      const t = theme()
      const widths = ws.columns.map((c) => columnWidth(area.w, t.desktop.layout.gap, t.desktop.layout.columnWidths[c.width]!))
      const placed = placeWindows(ws, area, widths, t.desktop.layout.gap)
      const last = placed[placed.length - 1]!
      expect(last.floating, out).toBe(true)
      expect(last.focused).toBe(false)
      expect(last.rect.x).toBeGreaterThanOrEqual(area.x)
      expect(last.rect.y).toBeGreaterThanOrEqual(area.y)
      expect(last.rect.x + last.rect.w).toBeLessThanOrEqual(area.x + area.w)
      expect(last.rect.y + last.rect.h).toBeLessThanOrEqual(area.y + area.h)
    }
  })

  it("keeps a floating window larger than the area inside it", () => {
    const ws: WorkspaceModel = { focused: 0, view: 0, columns: [], floating: [{ window: { id: "f", kind: "terminal", title: "foot", app: "foot" }, w: 5000, h: 5000, cx: 0.9, cy: 0.9 }] }
    const area = { x: 10, y: 50, w: 800, h: 600 }
    const [f] = placeWindows(ws, area, [], 10)
    expect(f!.rect).toEqual(area)
  })

  it("is in the critique's window rects, and the focused window stays the strip's", () => {
    setLayoutPreset("wallpaper-forward")
    const rects = windowRects(theme())
    expect(rects).toHaveLength(3)
    const col = state.workspaces[0]!.columns[0]!
    expect(col.windows[col.focused]!.kind).toBe("browser")
  })

  it("is in the switcher, after its workspace's strip, with no column", () => {
    const wss = initialWorkspaces("wallpaper-forward")
    const cards = switcherCards(wss, 0)
    expect(cards.slice(0, 3).map((c) => [c.app, c.column, c.floating])).toEqual([
      ["firefox", 0, false],
      ["music", 0, false],
      ["foot", null, true],
    ])
    expect(cards).toHaveLength(wss.reduce((n, ws) => n + ws.columns.reduce((m, c) => m + c.windows.length, 0) + (ws.floating?.length ?? 0), 0))
  })
})
