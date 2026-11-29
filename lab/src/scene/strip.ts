// The active workspace's strip geometry (usable area and column widths),
// shared by the Strip that draws the windows and by the bar's column
// minimap (scootbar's `minimap` module), so both read one source.

import { computed, type ComputedRef } from "vue"
import { OUTPUTS, state, workspace } from "../state"
import { columnWidth, usableArea, type Rect } from "./layout"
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
