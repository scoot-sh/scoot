// A scene composed over a look replaces its picture, so the look's
// `[apps.scootlock] text-side`, which described the old picture's subject,
// goes with it (as resolved.rs does for a child look that sets
// [wallpaper]): the new scene's composition then decides both the lock
// screen's text side and whether the judging desktop mirrors. A scene that
// replaces the look's own scene with its subject in the same third (an
// edit, a reseed, a variant) keeps the side the look states for it.
import { nextTick } from "vue"
import { beforeAll, beforeEach, describe, expect, it } from "vitest"
import { addSceneLook, SCENE_LOOK } from "./scene-look"
import { OUTPUTS, setLayoutPreset, state } from "../src/state"
import { buildTheme, type Theme } from "../src/scene/theme"
import { usableArea } from "../src/scene/layout"
import { lockSubject, textSide } from "../src/scene/lock/layout"
import type { Look } from "../src/tokens/schema"

// A localStorage the store can save to (node has none).
const saved = new Map<string, string>()
;(globalThis as { localStorage?: unknown }).localStorage = {
  getItem: (k: string) => saved.get(k) ?? null,
  setItem: (k: string, v: string) => void saved.set(k, v),
  removeItem: (k: string) => void saved.delete(k),
}

type Design = typeof import("../src/design")
type StateMod = typeof import("../src/state")
let d: Design
let st: StateMod

beforeAll(async () => {
  st = await import("../src/state")
  d = await import("../src/design")
  addSceneLook()
})

const scene = (composition?: "left" | "center" | "right") => ({
  version: 1,
  seed: 4,
  ...(composition ? { composition } : {}),
  layers: [{ type: "sky" }, { type: "sun", x: "focus", y: 0.45, r: 90 }],
})
const seeds = { base: "#14161c", accent: "#e0a458", contrast: 65 }

const lockOf = (look: Look) => (look.apps as Record<string, Record<string, unknown> | undefined>).scootlock
const sideKey = (look: Look) => lockOf(look)?.["text-side"]
const themeOf = (look: Look): Theme => buildTheme(look, state.desktop, state.basePreset, "native")

/** The side the lock screen's text column takes, read as LockScreen.vue reads the look. */
function lockTextSide(look: Look): "left" | "right" {
  const subject = lockSubject(sideKey(look), look.lab?.["wallpaper-scene"] ?? null, false, true)
  return textSide(subject)
}

/** Whether the judging desktop (wallpaper-forward, workspace 1) is mirrored: its column flush right. */
function judgingMirrored(look: Look): boolean {
  setLayoutPreset("wallpaper-forward")
  state.activeWorkspace = 0
  const t = themeOf(look)
  const bar = state.surfaces.bar ? { edge: t.bar.edge, exclusive: t.bar.height + (t.bar.edge === "top" ? t.bar.margin[0] : t.bar.margin[2]) } : null
  const area = usableArea(OUTPUTS[state.output], t.desktop.layout.gap, bar)
  const column = d.windowRects(t)[0]!
  if (column.x === area.x) return false
  expect(column.x + column.w).toBe(area.x + area.w)
  return true
}

beforeEach(async () => {
  st.state.drafts = {}
  st.state.photo = null
  st.state.output = "1920x1080"
  st.state.compare = null
  st.applyPreset("afterglow", "a", { fresh: true })
  await nextTick()
})

describe("a scene composed over a shipped look", () => {
  for (const preset of ["afterglow", "linen"])
    it(`drops ${preset}'s text-side, which described its photo`, async () => {
      st.applyPreset(preset, "a", { fresh: true })
      expect(sideKey(st.state.look)).toBe("left")
      const r = await d.composeWallpaper(scene("left"))
      expect(r.ok).toBe(true)
      expect(sideKey(st.state.look)).toBeUndefined()
    })

  for (const preset of ["afterglow", "linen"])
    it(`mirrors the judging desktop when composed left over ${preset}`, async () => {
      st.applyPreset(preset, "a", { fresh: true })
      expect(judgingMirrored(st.state.look)).toBe(false)
      expect((await d.composeWallpaper(scene("left"))).ok).toBe(true)
      expect(judgingMirrored(st.state.look)).toBe(true)
    })

  it("moves the lock screen's text to the right when composed left", async () => {
    expect(lockTextSide(st.state.look)).toBe("left")
    expect((await d.composeWallpaper(scene("left"))).ok).toBe(true)
    expect(lockTextSide(st.state.look)).toBe("right")
  })

  for (const c of ["right", undefined] as const)
    it(`keeps the lock text left and the desktop unmirrored when composed ${c ?? "with no composition"}`, async () => {
      expect((await d.composeWallpaper(scene(c))).ok).toBe(true)
      expect(sideKey(st.state.look)).toBeUndefined()
      expect(lockTextSide(st.state.look)).toBe("left")
      expect(judgingMirrored(st.state.look)).toBe(false)
    })

  it("removes a lock table the drop empties", async () => {
    expect(Object.keys(lockOf(st.state.look)!)).toEqual(["text-side"])
    expect((await d.composeWallpaper(scene("left"))).ok).toBe(true)
    expect(lockOf(st.state.look)).toBeUndefined()
  })

  it("keeps the lock table's other keys when it drops the text-side", async () => {
    // No other scootlock key is themable yet; the table may still hold one (a newer schema's).
    ;(st.state.look.apps as Record<string, Record<string, unknown>>).scootlock = { "text-side": "left", "other-key": 1 }
    expect((await d.composeWallpaper(scene("left"))).ok).toBe(true)
    expect(lockOf(st.state.look)).toEqual({ "other-key": 1 })
  })

  it("says which text-side it dropped, and says nothing when it dropped none", async () => {
    const r = (await d.composeWallpaper(scene("left"))) as { ok: true; textSide?: { dropped: string } }
    expect(r.textSide).toEqual({ dropped: "left" })
    const again = (await d.composeWallpaper(scene("right"))) as typeof r
    expect(again.ok).toBe(true)
    expect(again.textSide).toBeUndefined()
  })

  it("a refused compose leaves the text-side as it was", async () => {
    const heavy = { version: 1, layers: [{ type: "halftone", step: 6 }, ...Array.from({ length: 12 }, () => ({ type: "water" }))] }
    expect((await d.composeWallpaper(heavy)).ok).toBe(false)
    expect(sideKey(st.state.look)).toBe("left")
  })

  it("composing into slot B leaves slot A's text-side alone", async () => {
    st.applyPreset("linen", "b", { fresh: true })
    expect(st.state.compare).not.toBeNull()
    expect((await d.composeWallpaper(scene("left"), "b")).ok).toBe(true)
    expect(sideKey(st.state.compare!.look)).toBeUndefined()
    expect(sideKey(st.state.look)).toBe("left")
  })

  it("exports without the stale text-side, beside a scene composed left (what native resolves the side from)", async () => {
    expect((await d.composeWallpaper(scene("left"))).ok).toBe(true)
    const b = d.exportBundle("a") as { ok?: boolean; toml: string; scene: string }
    expect(b.toml).not.toMatch(/text-side/)
    expect(JSON.parse(b.scene).composition).toBe("left")
  })
})

describe("generateLook over a shipped look with a scene", () => {
  it("drops the base's text-side and mirrors for a left scene", () => {
    const r = d.generateLook({ seeds, name: "harbor", from: "afterglow", wallpaperSpec: scene("left") })
    expect(r.ok).toBe(true)
    expect(sideKey(st.state.look)).toBeUndefined()
    expect(lockTextSide(st.state.look)).toBe("right")
    expect(judgingMirrored(st.state.look)).toBe(true)
  })

  it("keeps the base's text-side when there is no scene to replace the picture (a solid color)", () => {
    const r = d.generateLook({ seeds, name: "harbor", from: "afterglow" })
    expect(r.ok).toBe(true)
    expect(sideKey(st.state.look)).toBe("left")
  })
})

describe("editing the scene a look already shows", () => {
  it("keeps the text-side the look states for that scene (Seeds reseed)", async () => {
    st.applyPreset(SCENE_LOOK, "a", { fresh: true })
    st.state.look.apps.scootlock = { "text-side": "center" }
    const r = await d.reseedLook(seeds, "a")
    expect(r.ok).toBe(true)
    expect((r as { wallpaper: { ok: boolean } | null }).wallpaper?.ok).toBe(true)
    expect(sideKey(st.state.look)).toBe("center")
  })

  it("keeps it for generateLook from a scene look drawing that look's own scene", () => {
    const r = d.generateLook({ seeds, name: "harbor", from: SCENE_LOOK })
    expect(r.ok).toBe(true)
    expect(sideKey(st.state.look)).toBe("left")
  })

  it("keeps a side the user set when the scene is edited with its subject in the same third", async () => {
    expect((await d.composeWallpaper(scene("left"))).ok).toBe(true)
    st.state.look.apps.scootlock = { "text-side": "center" }
    const edited = { ...scene("left"), seed: 5, layers: [{ type: "sky" }, { type: "sun", x: "focus", y: 0.4, r: 120 }] }
    const r = (await d.composeWallpaper(edited)) as { ok: true; textSide?: unknown }
    expect(r.ok).toBe(true)
    expect(r.textSide).toBeUndefined()
    expect(sideKey(st.state.look)).toBe("center")
  })

  it("drops it, and says so, when the edit moves the subject to another third", async () => {
    expect((await d.composeWallpaper(scene("left"))).ok).toBe(true)
    st.state.look.apps.scootlock = { "text-side": "center" }
    const r = (await d.composeWallpaper(scene("right"))) as { ok: true; textSide?: unknown }
    expect(r.textSide).toEqual({ dropped: "center" })
    expect(sideKey(st.state.look)).toBeUndefined()
  })

  it("keeps it when one of the scene's own variants is drawn (the same picture at another time)", async () => {
    const g = globalThis as unknown as { window?: unknown; document?: Record<string, unknown> }
    g.window ??= globalThis
    g.document ??= {}
    g.document.modelContext ??= { registerTool: async () => {} }
    const { lab } = await import("../src/agent")
    st.applyPreset(SCENE_LOOK, "a", { fresh: true })
    const r = (await lab.composeWallpaper(st.state.look.lab!["wallpaper-scene"], "a", "night")) as { ok: boolean; textSide?: unknown }
    expect(r.ok).toBe(true)
    expect(r.textSide).toBeUndefined()
    expect(sideKey(st.state.look)).toBe("left")
  })

  it("still drops it when a scene with its subject elsewhere replaces a scene look's own", async () => {
    st.applyPreset(SCENE_LOOK, "a", { fresh: true })
    expect(sideKey(st.state.look)).toBe("left")
    expect((await d.composeWallpaper(scene("left"))).ok).toBe(true)
    expect(sideKey(st.state.look)).toBeUndefined()
  })
})
