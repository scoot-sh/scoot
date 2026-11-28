<script setup lang="ts">
// The active workspace's strip of columns, laid out with scoot-core's math
// (layout.ts): usable area below the bar's exclusive zone, columns at their
// proportional widths with `gap` between, stacked windows split evenly,
// the view scrolled the minimal amount to show the focused column. With
// [animation] on, columns slide on the compositor's own curve.
import { computed, watch } from "vue"
import { OUTPUTS, state, workspace } from "../state"
import { columnOffsets, columnWidth, distribute, scrollIntoView, usableArea, type Rect } from "./layout"
import { cssEasing } from "./motion"
import { useTheme } from "./theme"
import Window from "./Window.vue"

const t = useTheme()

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

// Keep the focused column in view (scroll_into_view), in the shared scene
// state so compare mode's two desktops scroll together.
watch(
  [() => workspace.value.focused, widths, () => area.value.w],
  () => {
    const ws = workspace.value
    ws.view = scrollIntoView(ws.view, widths.value, t.value.desktop.layout.gap, ws.focused, area.value.w)
  },
  { immediate: true },
)

const windows = computed(() => {
  const gap = t.value.desktop.layout.gap
  const offs = columnOffsets(widths.value, gap)
  const ws = workspace.value
  const out: { key: string; rect: Rect; model: (typeof ws.columns)[number]["windows"][number]; focused: boolean }[] = []
  ws.columns.forEach((col, ci) => {
    const hs = distribute(area.value.h, col.windows.length, gap)
    let y = area.value.y
    col.windows.forEach((w, wi) => {
      const h = hs[wi] ?? 1
      out.push({
        key: w.id,
        rect: { x: area.value.x + (offs[ci] ?? 0) - ws.view, y, w: widths.value[ci] ?? 1, h },
        model: w,
        focused: ci === ws.focused && wi === col.focused,
      })
      y += h + gap
    })
  })
  return out
})

const anim = computed(() => {
  const a = t.value.desktop.animation
  if (!a.enabled || a.durationMs === 0) return "none"
  const ease = cssEasing(a.easing === "spring" ? "spring" : a.easing === "linear" ? "linear" : "ease-out")
  return `left ${a.durationMs}ms ${ease}, top ${a.durationMs}ms ${ease}, width ${a.durationMs}ms ${ease}, height ${a.durationMs}ms ${ease}`
})
</script>

<template>
  <div class="strip" data-surface="windows" :key="state.activeWorkspace">
    <Window v-for="w in windows" :key="w.key" :rect="w.rect" :model="w.model" :focused="w.focused" :transition="anim" />
  </div>
</template>

<style scoped>
.strip {
  position: absolute;
  inset: 0;
}
</style>
