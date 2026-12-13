// critique() scores what the scene draws, in both modes, and lists every
// failure in `issues`; the launcher's selected row stays readable for any
// seeded palette.
import { beforeEach, describe, expect, it } from "vitest"
import { critique, generateLook } from "../src/design"
import { applyPreset, state } from "../src/state"
import { PRESETS } from "../src/tokens/presets"
import { addSceneLook, SCENE_LOOK } from "./scene-look"
import { validateSpec } from "../src/wallpaper/spec"
import { CATALOG } from "../src/wallpaper/catalog"
import { drawnPairs, selectedRow } from "../src/scene/drawn"
import { buildTheme } from "../src/scene/theme"
import { contrastRatio } from "../src/tokens/color"
import { rng } from "../src/wallpaper/svg"

beforeEach(() => {
  state.drafts = {}
  state.fidelity = "aspirational"
  addSceneLook()
  applyPreset(SCENE_LOOK, "a", { fresh: true })
})

const themeA = (mode: "native" | "aspirational") => buildTheme(state.look, state.desktop, state.basePreset, mode)
const row = (mode: "native" | "aspirational") => drawnPairs(themeA(mode)).find((p) => p.name === "launcher: selected row")!

describe("the launcher's selected row", () => {
  it("the e2e case: deep-sea seeds under a foreground wash", () => {
    expect(generateLook({ seeds: { base: "#061821", accent: "#4fe3c1", contrast: 70 }, name: "tidepool" }).ok).toBe(true)
    state.look.lab = { ...(state.look.lab ?? {}), "state-alpha": 0.08 }
    const t = themeA("aspirational")
    const c = t.launch.colors
    // The bug: selection-text (accent-fg, dark) on an 8% wash over a dark panel.
    const wash = selectedRow(c, c.surface, 0.08)
    expect(contrastRatio(c["selection-text"], wash.bg)).toBeLessThan(4.5)
    expect(wash.text).not.toBe(c["selection-text"])
    expect(row("aspirational").ratio).toBeGreaterThanOrEqual(4.5)
    expect(row("native").ratio).toBeGreaterThanOrEqual(4.5)
  })
  it("reaches 4.5:1 for any seeded palette, either mode, any wash", () => {
    const r = rng(7)
    const hex = () => `#${Math.floor(r() * 0xffffff).toString(16).padStart(6, "0")}`
    for (let i = 0; i < 60; i++) {
      const seeds = { base: hex(), accent: hex(), contrast: 30 + Math.round(r() * 70) }
      expect(generateLook({ seeds, name: `seeded-${i}` }).ok).toBe(true)
      state.look.lab = { ...(state.look.lab ?? {}), "state-alpha": Math.round(r() * 40) / 100 }
      for (const m of ["native", "aspirational"] as const) expect(row(m).ratio, `${JSON.stringify(seeds)} ${m}`).toBeGreaterThanOrEqual(4.5)
    }
  })
})

describe("critique", () => {
  it("lists drawn contrast failures, in both modes", async () => {
    // A launcher text color that only fails on the launcher's own fill.
    state.look.apps.scootlaunch = { ...(state.look.apps.scootlaunch ?? {}), "colors.foreground": state.look.palette.surface ?? "#2a2a2a", "colors.surface": state.look.palette.surface ?? "#2a2a2a" }
    const c = await critique()
    if (!c.ok) throw new Error(c.error)
    expect(c.contrast.drawn.native.length).toBeGreaterThan(10)
    expect(c.contrast.drawn.aspirational.find((p) => p.pair === "launcher: rows")!.passWcag).toBe(false)
    expect(c.issues.some((i) => i.startsWith("contrast: launcher: rows"))).toBe(true)
  })
  it("includes APCA failures and covered subjects in issues", async () => {
    // Dim text that passes WCAG 3:1 on the field but not APCA Lc 45.
    state.look.palette.dim = "#6e6a64"
    // A sun under the first window.
    state.look.lab = { ...(state.look.lab ?? {}), "wallpaper-scene": { version: 1, seed: 1, grain: 0, horizon: 0.72, pin: {}, layers: [{ type: "sky", stops: [[0, "sky-top"], [1, "horizon"]] }, { type: "sun", x: 0.1, y: 0.5, r: 80, top: "sun", bottom: "sun-low", halo: 0, haloColor: "glow", haloOpacity: 0, bands: 0, halftone: "none" }] } as never }
    const c = await critique()
    if (!c.ok) throw new Error(c.error)
    expect(c.contrast.apca.length).toBeGreaterThan(0)
    expect(c.issues.some((i) => i.startsWith("apca: "))).toBe(true)
    expect(c.wallpaper.subjects[0]!.visible).toBe(false)
    expect(c.issues.some((i) => i.includes("the sun at") && i.includes("covered by the window"))).toBe(true)
  })
  it("names every catalog subject when a scene has none, bridge and emblem included", async () => {
    state.look.lab = { ...(state.look.lab ?? {}), "wallpaper-scene": { version: 1, seed: 1, layers: [{ type: "sky" }] } as never }
    const c = await critique()
    if (!c.ok) throw new Error(c.error)
    const msg = c.issues.find((i) => i.startsWith("wallpaper: the scene has no focal subject"))!
    // The shader is a subject only with program grooves, named after the list.
    const subjects = CATALOG.filter((p) => p.subject && p.type !== "shader").map((p) => p.type)
    expect(subjects).toEqual(expect.arrayContaining(["sun", "bridge", "emblem", "skyline"]))
    expect(msg).toBe(`wallpaper: the scene has no focal subject (${subjects.join(", ")}, or a shader with program grooves: the record sun)`)
  })
  it("reports each subject on scoot's default layouts: empty, one window, two columns", async () => {
    const sun = (composition?: string) => ({ version: 1, seed: 1, ...(composition ? { composition } : {}), layers: [{ type: "sky" }, { type: "sun", r: 120, halo: 0 }] })
    state.look.lab = { ...(state.look.lab ?? {}), "wallpaper-scene": sun() as never }
    const right = await critique()
    if (!right.ok) throw new Error(right.error)
    expect(right.wallpaper.layouts.map((l) => [l.name, l.windows, l.coversAll])).toEqual([
      ["empty", 0, false],
      ["one-window", 1, false],
      ["two-columns", 2, true],
    ])
    expect(right.wallpaper.layouts.map((l) => l.subjects[0]!.visible)).toEqual([true, true, false])
    expect(right.wallpaper.subjects[0]!.hidden_in).toEqual(["two-columns"])
    // Two default columns fill the output: nothing to fix, so no sentence.
    expect(right.issues.filter((i) => i.includes("default layout"))).toEqual([])

    state.look.lab = { ...(state.look.lab ?? {}), "wallpaper-scene": sun("left") as never }
    const left = await critique()
    if (!left.ok) throw new Error(left.error)
    expect(left.wallpaper.subjects[0]!.x).toBeLessThan(640)
    expect(left.wallpaper.subjects[0]!.hidden_in).toEqual(["one-window", "two-columns"])
    expect(left.wallpaper.layouts[1]!.subjects[0]).toMatchObject({ type: "sun", visible: false, shown: 0, covered_by: "window" })
    expect(left.issues).toContain(`wallpaper: the sun is hidden on one window (a 1/2 column at the left edge) under scoot's default layout (composition "left"); visible on an empty workspace`)
  })
  it("reports each subject's default layouts per shape the scene bakes at, and names a shape that hides it once", async () => {
    // Low on the canvas, left of center: below the window's bottom edge at
    // 16:9, under it on a 9:16 output, whose taller column reaches lower.
    const low = (outputs?: unknown) => ({ version: 1, seed: 1, ...(outputs ? { outputs } : {}), layers: [{ type: "sky" }, { type: "sun", x: 0.3, y: 0.99, r: 20, halo: 0 }] })
    state.look.lab = { ...(state.look.lab ?? {}), "wallpaper-scene": low({ aspects: ["16:9", "21:9", "9:16"] }) as never }
    const c = await critique()
    if (!c.ok) throw new Error(c.error)
    expect(c.wallpaper.aspects.map((a) => [a.aspect, a.size])).toEqual([
      ["16:9", [1920, 1080]],
      ["21:9", [1920, 823]],
      ["9:16", [1920, 3413]],
    ])
    expect(c.wallpaper.aspects.map((a) => a.subjects[0]!.hidden_in.includes("one-window"))).toEqual([false, false, true])
    expect(c.issues.filter((i) => i.startsWith("wallpaper: at "))).toEqual([
      "wallpaper: at 9:16: the sun is hidden on one window (a 1/2 column at the left edge) under scoot's default layout, though 16:9 shows it",
    ])
    // Without outputs: 16:9 alone, and no per-shape issue.
    state.look.lab = { ...(state.look.lab ?? {}), "wallpaper-scene": low() as never }
    const plain = await critique()
    if (!plain.ok) throw new Error(plain.error)
    expect(plain.wallpaper.aspects.map((a) => a.aspect)).toEqual(["16:9"])
    expect(plain.issues.filter((i) => i.startsWith("wallpaper: at "))).toEqual([])
  })
  it("reports the shipped looks honestly: every subject shows on an empty workspace, right-composed ones with a window open", async () => {
    for (const p of PRESETS.filter((x) => x.look.lab?.["wallpaper-scene"])) {
      state.drafts = {}
      applyPreset(p.name, "a", { fresh: true })
      const c = await critique()
      if (!c.ok) throw new Error(c.error)
      const side = validateSpec(p.look.lab!["wallpaper-scene"]).spec!.composition ?? "right"
      const [empty, one] = c.wallpaper.layouts
      for (const s of empty!.subjects) expect(s.visible, `${p.name} ${s.type}`).toBe(true)
      if (!c.wallpaper.subjects.length) continue
      // Every subject hidden by a layout that leaves wallpaper is named in a sentence.
      const hidden = c.wallpaper.subjects.filter((s) => s.hidden_in.includes("one-window"))
      for (const s of hidden) expect(c.issues.some((i) => i.includes("default layout") && i.includes(s.type) && i.includes(`composition "${side}"`)), `${p.name} ${s.type}`).toBe(true)
      if (side === "right") expect(one!.subjects.some((s) => s.visible), p.name).toBe(true)
      if (side === "left") expect(hidden.length, p.name).toBeGreaterThan(0)
    }
  })
  it("costs follow the fidelity mode", async () => {
    state.look.lab = { ...(state.look.lab ?? {}), glass: "live" }
    state.fidelity = "native"
    const n = await critique()
    if (!n.ok) throw new Error(n.error)
    expect(n.mode).toBe("native")
    expect(Object.values(n.gaps.costs).reduce((a, b) => a + b, 0)).toBe(0)
    expect(Object.values(n.gaps.setCosts).reduce((a, b) => a + b, 0)).toBeGreaterThan(0)
    state.fidelity = "aspirational"
    const a = await critique()
    if (!a.ok) throw new Error(a.error)
    expect(Object.values(a.gaps.costs).reduce((x, y) => x + y, 0)).toBeGreaterThan(0)
  })
})
