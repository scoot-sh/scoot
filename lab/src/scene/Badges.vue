<script setup lang="ts">
// In aspirational mode, mark each surface that draws a gap effect with the
// gap ids it uses, so nothing that would not ship goes unnoticed.
import { computed } from "vue"
import { GAP_BY_ID } from "../fidelity"
import { OUTPUTS, state } from "../state"
import { useTheme } from "./theme"

const t = useTheme()
const POS: Record<string, { left?: number; right?: number; top?: number; bottom?: number }> = {
  wallpaper: { left: 16, bottom: 16 },
  windows: { left: 16, bottom: 52 },
  bar: { left: 16, top: 0 },
  launcher: { right: 16, bottom: 16 },
  popups: { right: 16, top: 0 },
  notifications: { right: 16, bottom: 52 },
}
const groups = computed(() => {
  const out: { surface: string; ids: string[] }[] = []
  const by = new Map<string, string[]>()
  for (const id of t.value.gaps) {
    const g = GAP_BY_ID.get(id)
    if (!g) continue
    for (const s of g.surfaces) {
      const visible =
        (s === "launcher" && state.surfaces.launcher) ||
        (s === "popups" && state.surfaces.popup) ||
        (s === "notifications" && state.surfaces.notifications) ||
        (s === "bar" && state.surfaces.bar) ||
        (s === "windows" && state.surfaces.windows) ||
        (s === "wallpaper" && state.surfaces.wallpaper)
      if (!visible) continue
      by.set(s, [...(by.get(s) ?? []), id])
    }
  }
  for (const [surface, ids] of by) out.push({ surface, ids: [...new Set(ids)] })
  return out
})
const barBottom = computed(() => t.value.bar.height + t.value.bar.margin[0] + 6)
function pos(surface: string) {
  const p = { ...POS[surface] }
  if (surface === "bar" || surface === "popups") p.top = barBottom.value + (surface === "popups" ? 28 : 0)
  return Object.fromEntries(Object.entries(p).map(([k, v]) => [k, `${v}px`]))
}
defineExpose({ OUTPUTS })
</script>

<template>
  <div class="badges" aria-hidden="true">
    <div v-for="g in groups" :key="g.surface" class="badge" :style="pos(g.surface)">
      <b>{{ g.surface }}</b>
      <span v-for="id in g.ids" :key="id">gap:{{ id }}</span>
    </div>
  </div>
</template>

<style scoped>
.badges {
  position: absolute;
  inset: 0;
  z-index: 70;
  pointer-events: none;
}
.badge {
  position: absolute;
  display: flex;
  gap: 6px;
  align-items: center;
  padding: 5px 10px;
  border-radius: 999px;
  background: rgb(14 14 18 / 0.82);
  border: 1px dashed rgb(255 196 92 / 0.85);
  color: #ffd38a;
  font: 600 14px/1 ui-monospace, "DejaVu Sans Mono", monospace;
  white-space: nowrap;
}
.badge b {
  color: #fff;
  font-weight: 700;
  text-transform: uppercase;
  letter-spacing: 0.06em;
  font-size: 12px;
}
</style>
