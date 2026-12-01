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
  bar: { left: 16, bottom: 88 },
  launcher: { right: 16, bottom: 16 },
  popups: { right: 16, bottom: 88 },
  notifications: { right: 16, bottom: 52 },
  lock: { left: 16, bottom: 16 },
}
const groups = computed(() => {
  const out: { surface: string; ids: string[] }[] = []
  const by = new Map<string, string[]>()
  for (const id of t.value.gaps) {
    const g = GAP_BY_ID.get(id)
    if (!g) continue
    for (const s of g.surfaces) {
      // The lock covers the desktop: only its own gaps are badged under it.
      if (state.surfaces.lock !== (s === "lock")) continue
      const visible =
        s === "lock" ||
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
function pos(surface: string) {
  const p = { ...POS[surface] }
  return Object.fromEntries(Object.entries(p).map(([k, v]) => [k, `${v}px`]))
}
defineExpose({ OUTPUTS })
</script>

<template>
  <div class="badges" aria-hidden="true">
    <div v-for="g in groups" :key="g.surface" class="badge" :style="pos(g.surface)" :title="g.ids.map((i) => `gap:${i}`).join(' ')">
      <i />{{ g.surface }} · {{ g.ids.length }} gap{{ g.ids.length > 1 ? "s" : "" }}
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
  padding: 6px 12px 6px 10px;
  border-radius: 999px;
  background: rgb(22 22 22 / 0.8);
  box-shadow: 0 0 0 1px rgb(255 196 92 / 0.5);
  color: #ffd38a;
  font: 600 13px/1 "Inter", system-ui, sans-serif;
  white-space: nowrap;
}
.badge i {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: #ffc45c;
}
</style>
