// The active workspace's strip geometry (usable area and column widths),
// shared by the Strip that draws the windows and by the bar's column
// minimap (scootbar's `minimap` module), so both read one source.

import { computed, type ComputedRef } from "vue"
import { OUTPUTS, state, workspace, type WindowModel, type WorkspaceModel } from "../state"
import { columnOffsets, columnWidth, distribute, usableArea, type Rect } from "./layout"
import { lockSubject, type Composition } from "./lock/layout"
import type { Theme } from "./theme"

/**
 * Where a desktop's wallpaper subject sits, for a workspace laid out around
 * it (WorkspaceModel.followsSubject): read as the lock screen reads it, the
 * look's `[apps.scootlock] text-side` (the subject opposite), else its
 * scene's composition (absent: right); unknown for a plain picture or a
 * dropped-in photo.
 */
export function subjectSide(t: Theme): Composition {
  return lockSubject(t.look.apps?.scootlock?.["text-side"], t.look.lab?.["wallpaper-scene"] ?? null, !!state.photo, true)
}

export function useStrip(t: ComputedRef<Theme>) {
  const area = computed<Rect>(() => {
    const out = OUTPUTS[state.output]
    const th = t.value
    const bar = state.surfaces.bar
      ? { edge: th.bar.edge, exclusive: th.bar.height + (th.bar.edge === "top" ? th.bar.margin[0] : th.bar.margin[2]) }
      : null
    return usableArea(out, th.desktop.layout.gap, bar)
  })
  const widths = computed(() => columnWidths(workspace.value, area.value, t.value))
  return { area, widths }
}

/** The widths of a workspace's columns in `area`. */
export function columnWidths(ws: WorkspaceModel, area: Rect, t: Theme): number[] {
  const props = t.desktop.layout.columnWidths
  return ws.columns.map((c) => columnWidth(area.w, t.desktop.layout.gap, props[c.width % props.length] ?? 0.5))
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
 * never move a column. A workspace that follows the wallpaper's subject is
 * mirrored about the area's middle when `subject` is "left": the strip
 * flush right, the floating layer reflected. Shared by the Strip, the
 * critique's window rects and transitions that start from the focused
 * window.
 */
export function placeWindows(ws: WorkspaceModel, area: Rect, widths: number[], gap: number, subject: Composition = null): PlacedWindow[] {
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
  const last = ws.columns.length - 1
  const stripEnd = last >= 0 ? area.x + (offs[last] ?? 0) + (widths[last] ?? 1) - ws.view : null
  for (const f of ws.floating ?? []) {
    const at = f.beside && stripEnd !== null ? stripEnd + gap : null
    out.push({ key: f.window.id, rect: floatingRect(f, area, at), model: f.window, focused: false, floating: true })
  }
  if (ws.followsSubject && subject === "left") for (const p of out) p.rect = { ...p.rect, x: 2 * area.x + area.w - p.rect.x - p.rect.w }
  return out
}

/**
 * A floating window's rect: its size (shrunk in proportion on an area
 * narrower than its `fit`) capped to the area, centred on its point, or
 * its left edge at `left` when given, then kept inside the area.
 */
export function floatingRect(f: { w: number; h: number; cx: number; cy: number; fit?: number }, area: Rect, left: number | null = null): Rect {
  const k = f.fit && f.fit > 0 && area.w < f.fit ? area.w / f.fit : 1
  const w = Math.max(1, Math.min(Math.round(f.w * k), area.w))
  const h = Math.max(1, Math.min(Math.round(f.h * k), area.h))
  const x = left ?? Math.round(area.x + area.w * f.cx - w / 2)
  const y = Math.round(area.y + area.h * f.cy - h / 2)
  return {
    x: Math.max(area.x, Math.min(x, area.x + area.w - w)),
    y: Math.max(area.y, Math.min(y, area.y + area.h - h)),
    w,
    h,
  }
}
