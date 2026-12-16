// The judging desktop (the wallpaper-forward preset's first workspace)
// follows the wallpaper's subject: mirrored, the column on the right and
// the terminal on its left, when the subject sits in the left third; and
// its floating terminal sits beside the column, never over it, shrinking
// on outputs narrower than about 1600 px.
import { afterEach, beforeAll, describe, expect, it } from "vitest"
import { OUTPUTS, initialWorkspaces, setLayoutPreset, state, type OutputKey } from "../src/state"
import { buildTheme, type Theme } from "../src/scene/theme"
import { placeWindows } from "../src/scene/strip"
import { usableArea, type Rect } from "../src/scene/layout"
import { windowRects } from "../src/design"
import type { Look } from "../src/tokens/schema"

let lab: typeof import("../src/agent").lab
beforeAll(async () => {
  const g = globalThis as unknown as { window?: unknown; document?: Record<string, unknown> }
  g.window ??= globalThis
  g.document ??= {}
  g.document.modelContext = { registerTool: async () => {} }
  lab = (await import("../src/agent")).lab
})

const startLook = JSON.parse(JSON.stringify(state.look)) as Look
afterEach(() => {
  state.output = "1920x1080"
  state.photo = null
  state.look = JSON.parse(JSON.stringify(startLook)) as Look
  setLayoutPreset("wallpaper-forward")
})

const OUTS = Object.keys(OUTPUTS) as OutputKey[]
const spec = (composition: string | undefined, layers: unknown[] = [{ type: "sun", x: "focus", y: 0.4, r: 60 }]) => ({
  version: 1,
  seed: 1,
  ...(composition ? { composition } : {}),
  layers,
})

/** The current look with its subject set: a scene composition, a lock text-side (the subject's opposite), or neither. */
function lookWith(o: { composition?: string; textSide?: string; scene?: boolean }): Look {
  const look = JSON.parse(JSON.stringify(state.look)) as Look & { apps: Record<string, Record<string, unknown>>; lab?: Record<string, unknown> }
  look.apps ??= {}
  const lock = { ...(look.apps.scootlock ?? {}) }
  delete lock["text-side"]
  if (o.textSide) lock["text-side"] = o.textSide
  look.apps.scootlock = lock
  const lab: Record<string, unknown> = { ...(look.lab ?? {}) }
  delete lab["wallpaper-scene"]
  if (o.composition !== undefined || o.scene) lab["wallpaper-scene"] = spec(o.composition)
  return { ...look, lab } as unknown as Look
}
const themeOf = (look: Look): Theme => buildTheme(look, state.desktop, state.basePreset, "native")
const use = (look: Look): Theme => {
  state.look = look
  return themeOf(look)
}

function areaOf(t: Theme): Rect {
  const bar = state.surfaces.bar ? { edge: t.bar.edge, exclusive: t.bar.height + (t.bar.edge === "top" ? t.bar.margin[0] : t.bar.margin[2]) } : null
  return usableArea(OUTPUTS[state.output], t.desktop.layout.gap, bar)
}

/** The judging workspace's rects: [browser, music, terminal]. */
function judging(t: Theme) {
  setLayoutPreset("wallpaper-forward")
  const [browser, music, terminal] = windowRects(t)
  return { browser: browser!, music: music!, terminal: terminal!, area: areaOf(t), gap: t.desktop.layout.gap }
}
const overlaps = (a: Rect, b: Rect) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h

describe("the judging desktop follows the wallpaper's subject", () => {
  const LEFT = [
    ["a scene composed left", { composition: "left" }],
    ["a look whose lock text sits right (its subject left)", { textSide: "right" }],
  ] as const
  for (const [name, o] of LEFT)
    for (const out of OUTS)
      it(`is mirrored for ${name} at ${out}: the column flush right, the terminal one gap left of it`, () => {
        state.output = out
        const { browser, music, terminal, area, gap } = judging(use(lookWith(o)))
        expect(browser.x + browser.w).toBe(area.x + area.w)
        expect(music.x).toBe(browser.x)
        expect(terminal.x + terminal.w).toBe(browser.x - gap)
      })

  const NOT_LEFT = [
    ["a scene composed right", { composition: "right" }],
    ["a scene with no composition (right)", { scene: true }],
    ["a scene composed center", { composition: "center" }],
    ["a look whose lock text sits left (its subject right)", { textSide: "left" }],
    ["a plain picture (no scene, no text-side)", {}],
  ] as const
  for (const [name, o] of NOT_LEFT)
    it(`keeps the column on the left for ${name}, the terminal one gap right of it`, () => {
      const { browser, terminal, area, gap } = judging(use(lookWith(o)))
      expect(browser.x).toBe(area.x)
      expect(terminal.x).toBe(browser.x + browser.w + gap)
    })

  it("keeps the column on the left under a dropped-in photo, whose subject is unknown", () => {
    const t = use(lookWith({ composition: "left" }))
    state.photo = { url: "data:,", name: "photo.jpg" }
    const { browser, area } = judging(t)
    expect(browser.x).toBe(area.x)
  })

  it("a look's text-side wins over its scene's composition, as the lock screen reads them", () => {
    const { browser, area } = judging(use(lookWith({ composition: "left", textSide: "left" })))
    expect(browser.x).toBe(area.x)
  })

  it("never mirrors the classic preset or workspaces 2 to 4", () => {
    const left = themeOf(lookWith({ composition: "left" }))
    const right = themeOf(lookWith({ composition: "right" }))
    for (const out of OUTS) {
      state.output = out
      setLayoutPreset("classic")
      expect(windowRects(left), `classic ${out}`).toEqual(windowRects(right))
      setLayoutPreset("wallpaper-forward")
      for (const ws of [1, 2, 3]) {
        state.activeWorkspace = ws
        expect(windowRects(left), `workspace ${ws + 1} ${out}`).toEqual(windowRects(right))
      }
      state.activeWorkspace = 0
    }
  })

  it("in compare mode each desktop follows its own look, over the one shared workspace list", () => {
    setLayoutPreset("wallpaper-forward")
    const a = themeOf(lookWith({ composition: "right" }))
    const b = themeOf(lookWith({ composition: "left" }))
    const area = areaOf(a)
    expect(windowRects(a)[0]!.x).toBe(area.x)
    const rb = windowRects(b)[0]!
    expect(rb.x + rb.w).toBe(area.x + area.w)
  })

  it("switching the look re-lays the desktop with no rebuild of the workspaces", () => {
    setLayoutPreset("wallpaper-forward")
    const before = JSON.stringify(state.workspaces)
    const area = areaOf(themeOf(state.look))
    const left = windowRects(use(lookWith({ composition: "left" })))[0]!
    expect(left.x + left.w).toBe(area.x + area.w)
    expect(windowRects(use(lookWith({ composition: "right" })))[0]!.x).toBe(area.x)
    expect(JSON.stringify(state.workspaces)).toBe(before)
  })
})

describe("the judging desktop's floating terminal fits every output", () => {
  for (const side of ["left", "right"] as const)
    for (const out of OUTS)
      it(`never covers the column, and stays inside the usable area, at ${out} (subject ${side})`, () => {
        state.output = out
        const { browser, music, terminal, area } = judging(use(lookWith({ composition: side })))
        expect(overlaps(terminal, browser)).toBe(false)
        expect(overlaps(terminal, music)).toBe(false)
        expect(terminal.x).toBeGreaterThanOrEqual(area.x)
        expect(terminal.y).toBeGreaterThanOrEqual(area.y)
        expect(terminal.x + terminal.w).toBeLessThanOrEqual(area.x + area.w)
        expect(terminal.y + terminal.h).toBeLessThanOrEqual(area.y + area.h)
      })

  it("keeps 560x340 at 1920x1080 and on the ultrawide", () => {
    for (const out of ["1920x1080", "2560x1080"] as const) {
      state.output = out
      const { terminal } = judging(use(lookWith({})))
      expect([terminal.w, terminal.h], out).toEqual([560, 340])
    }
  })

  it("shrinks in proportion on a 1280x800 output", () => {
    state.output = "1280x800"
    const { terminal } = judging(use(lookWith({})))
    expect(terminal.w).toBeLessThan(500)
    expect(terminal.w).toBeGreaterThan(400)
    expect(terminal.w / terminal.h).toBeCloseTo(560 / 340, 1)
  })
})

describe("the critique sees the subjects the judging desktop leaves showing", () => {
  // A sun high in its composition's third (the old sumi's and hearth's
  // suns), and a building on the ground under it (the old sumi's pagoda,
  // frostline's and linen's buildings), the terminal's height. The low one
  // is checked from 1920 up: on a 1280x800 output the shrunk terminal
  // still reaches into the near half of the subject's third.
  const sun = { type: "sun", x: "focus", y: 0.33, r: 60 }
  const building = { type: "building", kind: "pagoda", x: "focus", on: "land", size: 1 }
  const shows = async (out: OutputKey, composition: string, layers: unknown[]) => {
    state.output = out
    state.look = lookWith({})
    ;(state.look.lab as Record<string, unknown>)["wallpaper-scene"] = spec(composition, [{ type: "sky" }, { type: "ridges", count: 2 }, ...layers])
    setLayoutPreset("wallpaper-forward")
    const c = (await lab.critique("a")) as { ok: boolean; wallpaper: { subjects: { type: string; visible: boolean; shown: number }[] } }
    expect(c.ok).toBe(true)
    expect(c.wallpaper.subjects.length).toBe(layers.length)
    for (const s of c.wallpaper.subjects) expect(s.visible, `${s.type} shown ${s.shown}`).toBe(true)
  }
  for (const composition of ["left", "right"] as const) {
    for (const out of OUTS) it(`shows a sun composed ${composition} at ${out}`, () => shows(out, composition, [sun]))
    for (const out of ["1920x1080", "2560x1080"] as const) it(`shows a building on the ground composed ${composition} at ${out}`, () => shows(out, composition, [building]))
  }

  it("shows a low subject in the right third at 1280x800 (the old hearth sun and linen building)", async () => {
    state.output = "1280x800"
    state.look = lookWith({})
    ;(state.look.lab as Record<string, unknown>)["wallpaper-scene"] = spec("right", [{ type: "sky" }, { type: "sun", x: "focus", y: 0.59, r: 60 }])
    setLayoutPreset("wallpaper-forward")
    const c = (await lab.critique("a")) as { wallpaper: { subjects: { shown: number }[] } }
    expect(c.wallpaper.subjects.map((s) => s.shown)).toEqual([1])
  })
})

describe("the floating layer's edges", () => {
  const win = { id: "f", kind: "terminal" as const, title: "foot", app: "foot" }
  const area = { x: 10, y: 50, w: 800, h: 600 }

  it("a window held beside the strip, on a workspace with no columns, keeps its own point", () => {
    const ws = { focused: 0, view: 0, columns: [], floating: [{ window: win, w: 200, h: 100, cx: 0.5, cy: 0.5, beside: true }] }
    expect(placeWindows(ws, area, [], 10)[0]!.rect).toEqual({ x: 310, y: 300, w: 200, h: 100 })
  })

  it("a window held beside a strip that leaves it too little room is held inside the area", () => {
    const ws = {
      focused: 0,
      view: 0,
      columns: [{ width: 0, focused: 0, windows: [{ ...win, id: "c" }] }],
      floating: [{ window: win, w: 300, h: 100, cx: 0.5, cy: 0.5, beside: true }],
    }
    for (const subject of ["left", "right"] as const) {
      const f = placeWindows(ws, area, [700], 10, subject).find((p) => p.floating)!.rect
      expect(f.x, subject).toBeGreaterThanOrEqual(area.x)
      expect(f.x + f.w, subject).toBeLessThanOrEqual(area.x + area.w)
    }
  })

  it("the judging workspace, placed by hand, mirrors only when told its subject is on the left", () => {
    const ws = initialWorkspaces("wallpaper-forward")[0]!
    const left = placeWindows(ws, area, [395], 10, "left")
    const none = placeWindows(ws, area, [395], 10)
    expect(left[0]!.rect.x + left[0]!.rect.w).toBe(area.x + area.w)
    expect(none[0]!.rect.x).toBe(area.x)
  })
})

describe("lab == native", () => {
  it("the approximations list names the mirrored judging desktop as lab-only", async () => {
    const { LAB_APPROXIMATIONS } = await import("../src/fidelity")
    const a = LAB_APPROXIMATIONS.find((x) => x.id === "judging-desktop-mirror")
    expect(a?.what).toMatch(/strip always starts at the output's left edge/)
  })
})
