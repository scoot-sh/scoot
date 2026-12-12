// The active workspace's strip geometry (usable area and column widths),
// shared by the Strip that draws the windows and by the bar's column
// minimap (scootbar's `minimap` module), so both read one source.

import { computed, type ComputedRef } from "vue"
import { OUTPUTS, state, workspace, type WindowModel, type WorkspaceModel } from "../state"
import { columnOffsets, columnWidth, distribute, usableArea, type Rect } from "./layout"
import type { Theme } from "./theme"

export function useStrip(t: ComputedRef<Theme>) {
  const area = computed<Rect>(() => {
    const out = OUTPUTS[state.output]
    const th = t.value
    const bar = state.surfaces.bar
      ? { edge: th.bar.edge, exclusive: th.bar.height + (th.bar.edge === "top" ? th.bar.margin[0] : th.bar.margin[2]) }
      : null
    return usableArea(out, th.desktop.layout.gap, bar)
  })
  const widths = computed(() => {
    const gap = t.value.desktop.layout.gap
    const props = t.value.desktop.layout.columnWidths
    return workspace.value.columns.map((c) => columnWidth(area.value.w, gap, props[c.width % props.length] ?? 0.5))
  })
  return { area, widths }
}

export interface PlacedWindow {
  key: string
  rect: Rect
  model: WindowModel
  focused: boolean
  /** In the floating layer: drawn above the strip, never focused here. */
  floating: boolean
}

/**
 * Every window of a workspace placed in the usable area: columns at their
 * widths with `gap` between, scrolled by the view, stacked windows split
 * evenly, then the floating layer (bottom first) on top. Floating windows
 * never move a column. Shared by the Strip, the critique's window rects and
 * transitions that start from the focused window.
 */
export function placeWindows(ws: WorkspaceModel, area: Rect, widths: number[], gap: number): PlacedWindow[] {
  const offs = columnOffsets(widths, gap)
  const out: PlacedWindow[] = []
  ws.columns.forEach((col, ci) => {
    const hs = distribute(area.h, col.windows.length, gap)
    let y = area.y
    col.windows.forEach((w, wi) => {
      const h = hs[wi] ?? 1
      out.push({
        key: w.id,
        rect: { x: area.x + (offs[ci] ?? 0) - ws.view, y, w: widths[ci] ?? 1, h },
        model: w,
        focused: ci === ws.focused && wi === col.focused,
        floating: false,
      })
      y += h + gap
    })
  })
  for (const f of ws.floating ?? []) out.push({ key: f.window.id, rect: floatingRect(f, area), model: f.window, focused: false, floating: true })
  return out
}

/** A floating window's rect: its size capped to the area, centred on its point, then kept inside the area. */
export function floatingRect(f: { w: number; h: number; cx: number; cy: number }, area: Rect): Rect {
  const w = Math.max(1, Math.min(Math.round(f.w), area.w))
  const h = Math.max(1, Math.min(Math.round(f.h), area.h))
  const x = Math.round(area.x + area.w * f.cx - w / 2)
  const y = Math.round(area.y + area.h * f.cy - h / 2)
  return {
    x: Math.max(area.x, Math.min(x, area.x + area.w - w)),
    y: Math.max(area.y, Math.min(y, area.y + area.h - h)),
    w,
    h,
  }
}
