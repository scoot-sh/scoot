// The live wallpaper paint (scene/wallpaper.ts useWallpaper) never shows a
// styled scene without its chain: a region that resolves empty under the
// current geometry refuses the scene, as a GL layer that cannot draw does,
// so no chainless picture is painted or cached under the chain's key.
import { afterAll, beforeAll, beforeEach, describe, expect, it } from "vitest"
import { computed } from "vue"
import { applyPreset, state } from "../src/state"
import { buildTheme } from "../src/scene/theme"
import { renderFor, useWallpaper } from "../src/scene/wallpaper"
import { validateSpec } from "../src/wallpaper/spec"
import { registerFixtureStages } from "./chain/fixture-stages"

let off: () => void
beforeAll(() => (off = registerFixtureStages()))
afterAll(() => off())

beforeEach(() => {
  state.drafts = {}
  state.output = "1920x1080"
  applyPreset("afterglow", "a", { fresh: true })
})

const scene = (region: object) => validateSpec({ version: 1, seed: 3, grain: 0, horizon: 0.6, layers: [{ type: "sky" }], style: [{ type: "invert", region }] })

function paintOf(region: object) {
  const v = scene(region)
  expect(v.errors).toEqual([])
  state.look.lab = { ...(state.look.lab ?? {}), "wallpaper-scene": v.spec! }
  const t = buildTheme(state.look, state.desktop, state.basePreset, "aspirational")
  expect(t.fx("procedural-wallpaper")).toBe(true)
  return { t, spec: v.spec!, paint: useWallpaper(computed(() => t)).value }
}

describe("a styled scene's paint", () => {
  it("paints a region that resolves", () => {
    const { t, spec, paint } = paintOf({ top: "bar", bottom: "horizon" })
    expect(renderFor(t, spec)!.style).not.toBeNull()
    expect(paint.scene).toEqual(spec)
  })
  it("refuses a region empty under this geometry instead of painting the scene without its chain", () => {
    // Valid (anchors move with the composition), but the horizon is below the bar here.
    const { t, spec, paint } = paintOf({ top: "horizon", bottom: "bar" })
    const r = renderFor(t, spec)!
    expect(r.style).toBeNull()
    expect(r.errors.some((e) => e.startsWith("style: style[0] invert: its region is empty here"))).toBe(true)
    expect(paint.scene).toBeNull()
  })
})
