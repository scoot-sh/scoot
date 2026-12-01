// The preview's desktop model: the bar where the look puts it, each window
// with its ring and translucent background, the last one focused, all
// scaled to the preview.
import { beforeEach, describe, expect, it } from "vitest"
import { drawDesktop, type Paint } from "../src/critique/desktop"
import { applyPreset, state } from "../src/state"
import { buildTheme } from "../src/scene/theme"
import { rgba } from "../src/tokens/color"

type Op = { op: string; args: number[]; fill?: unknown; stroke?: unknown; lineWidth?: number }

function recorder(): Paint & { ops: Op[] } {
  const ops: Op[] = []
  const p = {
    ops,
    fillStyle: "" as unknown,
    strokeStyle: "" as unknown,
    lineWidth: 1,
    shadowBlur: 0,
    shadowColor: "",
    shadowOffsetY: 0,
    beginPath() {},
    roundRect(...args: number[]) {
      ops.push({ op: "rect", args })
    },
    fill() {
      ops.push({ op: "fill", args: [], fill: p.fillStyle })
    },
    stroke() {
      ops.push({ op: "stroke", args: [], stroke: p.strokeStyle, lineWidth: p.lineWidth })
    },
    save() {},
    restore() {},
    createLinearGradient() {
      return { addColorStop() {} }
    },
  }
  return p as unknown as Paint & { ops: Op[] }
}

beforeEach(() => {
  state.drafts = {}
  applyPreset("afterglow", "a", { fresh: true })
})

describe("the preview's desktop", () => {
  const out = { w: 1920, h: 1080 }
  const windows = [
    { x: 12, y: 60, w: 940, h: 1008 },
    { x: 964, y: 60, w: 940, h: 1008 },
  ]
  it("draws each window's ring (the last focused) and background, then the bar, scaled", () => {
    const t = buildTheme(state.look, state.desktop, state.basePreset, "native")
    const p = recorder()
    drawDesktop(p, t, windows, 12, out, 0.25, true)
    const strokes = p.ops.filter((o) => o.op === "stroke")
    if (t.comp.ringWidth > 0) expect(strokes.at(-1)!.stroke).toBe(t.comp.activeColor)
    if (t.comp.ringInactiveWidth > 0) expect(strokes[0]!.stroke).toBe(t.comp.inactiveColor)
    const bodies = p.ops.filter((o) => o.op === "fill" && o.fill === rgba(t.r.palette.background, t.terminalAlpha))
    expect(bodies).toHaveLength(2)
    // The second window's body, at a quarter scale.
    const rects = p.ops.filter((o) => o.op === "rect")
    expect(rects.some((r) => r.args[0] === 964 * 0.25 && r.args[1] === 60 * 0.25 && r.args[2] === 940 * 0.25)).toBe(true)
    // The bar, inset by its margins.
    const [mt, mr, , ml] = t.bar.margin
    const bar = rects.find((r) => r.args[0] === ml * 0.25 && r.args[2] === (out.w - ml - mr) * 0.25 && r.args[3] === t.bar.height * 0.25)
    expect(bar, "bar rect").toBeDefined()
    expect(bar!.args[1]).toBe(t.bar.edge === "top" ? mt * 0.25 : (out.h - t.bar.margin[2] - t.bar.height) * 0.25)
  })
  it("draws no bar when the bar is off, and nothing for no windows", () => {
    const t = buildTheme(state.look, state.desktop, state.basePreset, "native")
    const p = recorder()
    drawDesktop(p, t, [], 12, out, 0.25, false)
    expect(p.ops).toEqual([])
  })
  it("keeps every rect's size and radius non-negative for a degenerate window", () => {
    const t = buildTheme(state.look, state.desktop, state.basePreset, "native")
    const p = recorder()
    drawDesktop(p, t, [{ x: 0, y: 0, w: 0, h: 0 }], 12, out, 0.25, true)
    for (const r of p.ops.filter((o) => o.op === "rect")) for (const v of r.args.slice(2)) expect(v).toBeGreaterThanOrEqual(0)
  })

  it("draws the bar's shape and chrome: a capsule per section, one capsule, chips", () => {
    const fills = (shape: string, chrome = "none") => {
      state.look.apps.scootbar = { ...state.look.apps.scootbar, "bar.shape": shape, "bar.chrome": chrome }
      const t = buildTheme(state.look, state.desktop, state.basePreset, "native")
      const p = recorder()
      drawDesktop(p, t, [], 12, out, 0.25, true)
      const bar = rgba(t.bar.colors.background, t.bar.opacity)
      const chip = rgba(t.bar.colors.foreground, 20 / 255)
      return { bar: p.ops.filter((o) => o.op === "fill" && o.fill === bar).length, chips: p.ops.filter((o) => o.op === "fill" && o.fill === chip).length }
    }
    expect(fills("span").bar).toBe(1)
    expect(fills("islands").bar).toBe(3)
    expect(fills("island").bar).toBe(1)
    expect(fills("span").chips).toBe(0)
    expect(fills("islands", "chips").chips).toBe(8)
  })
})
