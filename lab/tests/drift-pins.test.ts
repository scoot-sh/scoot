// Pins are drift: a spec that pins its roles away from the look's palette is
// judged against the look's own roles, in the critique and the sweep alike
// (both build their frame with frameOf).
import { beforeEach, describe, expect, it } from "vitest"
import { frameOf, stageOf } from "../src/critique/picture"
import { measure, metricIssues } from "../src/critique/score"
import { applyPreset, state } from "../src/state"
import { buildTheme } from "../src/scene/theme"
import { renderFor, wallPaletteOf } from "../src/scene/wallpaper"
import { mixOklab } from "../src/tokens/color"
import { validateSpec } from "../src/wallpaper/spec"

beforeEach(() => {
  state.drafts = {}
  state.output = "1920x1080"
  applyPreset("afterglow", "a", { fresh: true })
})

/** A 480x270 picture: `share` of it (the top rows) one color, the rest another. */
function field(top: string, rest: string, share: number) {
  const w = 480
  const h = 270
  const data = new Uint8ClampedArray(w * h * 4)
  const rgb = (hex: string) => [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16))
  const a = rgb(top)
  const b = rgb(rest)
  for (let y = 0; y < h; y++)
    for (let x = 0; x < w; x++) {
      const c = y < h * share ? a : b
      data.set([c[0]!, c[1]!, c[2]!, 255], (y * w + x) * 4)
    }
  return { data, w, h }
}

/** A flat field of { mix: ["blue", "sky-mid"], t: 0.3 } with an emblem on it. */
const flatField = {
  version: 1,
  layers: [
    { type: "fill", color: { mix: ["blue", "sky-mid"], t: 0.3 } },
    { type: "fill", color: "ground", top: "horizon" },
    { type: "emblem", kind: "planet", x: "focus", y: 0.45, size: 110 },
  ],
}

describe("palette drift and pins", () => {
  it("a flat field with blue and sky-mid pinned to greens under afterglow: a 72% green field drifts", () => {
    const base = flatField
    const spec = validateSpec({ ...base, pin: { blue: "#00ff00", "sky-mid": "#004400" } }).spec!
    const t = buildTheme(state.look, state.desktop, state.basePreset, "native")
    const rendered = renderFor(t, spec)!
    expect(rendered.palette.blue).toBe("#00ff00")
    const frame = frameOf(t, rendered, spec, stageOf(t))
    // Judged against the look's own roles, not the pins.
    const own = wallPaletteOf(t)
    expect(frame.roles.find((r) => r.name === "blue")!.hex).toBe(own.blue)
    expect(frame.roles.find((r) => r.name === "sky-mid")!.hex).toBe(own["sky-mid"])
    // The scene's field color is { mix: ["blue", "sky-mid"], t: 0.3 } of the pins.
    const green = mixOklab("#00ff00", "#004400", 0.3)
    const m = measure(field(green, own.ground, 0.72), frame)!
    expect(m.palette.drift!).toBeGreaterThan(6)
    expect(metricIssues(m, frame).some((i) => i.startsWith("wallpaper: drifts from the look's palette"))).toBe(true)
  })
  it("the same field from the unpinned roles is the palette", () => {
    const spec = validateSpec(flatField).spec!
    const t = buildTheme(state.look, state.desktop, state.basePreset, "native")
    const frame = frameOf(t, renderFor(t, spec)!, spec, stageOf(t))
    const own = wallPaletteOf(t)
    const m = measure(field(mixOklab(own.blue, own["sky-mid"], 0.3), own.ground, 0.72), frame)!
    expect(m.palette.drift!).toBeLessThan(1)
  })
})
