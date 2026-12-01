<script setup lang="ts">
// The active workspace's strip of columns, laid out with scoot-core's math
// (layout.ts): usable area below the bar's exclusive zone, columns at their
// proportional widths with `gap` between, stacked windows split evenly,
// the view scrolled the minimal amount to show the focused column. With
// [animation] on, columns slide on the compositor's own curve.
import { computed, watch } from "vue"
import { state, workspace } from "../state"
import { scrollIntoView } from "./layout"
import { placeWindows, useStrip } from "./strip"
import { cssEasing } from "./motion"
import { useTheme } from "./theme"
import Window from "./Window.vue"

const t = useTheme()

const { area, widths } = useStrip(t)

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

const windows = computed(() => placeWindows(workspace.value, area.value, widths.value, t.value.desktop.layout.gap))

// The window an agent acts on (gap:agent-presence): the first window of the
// first column that is not focused, so focus and agent are told apart.
const agentTarget = computed(() => windows.value.find((w) => !w.focused)?.key ?? null)

const anim = computed(() => {
  const a = t.value.desktop.animation
  if (!a.enabled || a.durationMs === 0) return "none"
  const ease = cssEasing(a.easing === "spring" ? "spring" : a.easing === "linear" ? "linear" : "ease-out")
  return `left ${a.durationMs}ms ${ease}, top ${a.durationMs}ms ${ease}, width ${a.durationMs}ms ${ease}, height ${a.durationMs}ms ${ease}`
})
</script>

<template>
  <div class="strip" data-surface="windows" :key="state.activeWorkspace">
    <Window v-for="w in windows" :key="w.key" :rect="w.rect" :model="w.model" :focused="w.focused" :agent="state.surfaces.agent && w.key === agentTarget" :transition="anim" />
  </div>
</template>

<style scoped>
.strip {
  position: absolute;
  inset: 0;
}
</style>
