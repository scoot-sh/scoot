<script setup lang="ts">
// In aspirational mode, mark each surface that draws a gap effect with the
// gap ids it uses, so nothing that would not ship goes unnoticed.
import { computed } from "vue"
import { OUTPUTS, state } from "../state"
import { BADGE_POSITIONS, badgeGroups } from "./badges"
import { greetDirection } from "./greet/direction"
import { useTheme } from "./theme"

const t = useTheme()
// The greeter's direction as Greeter.vue draws it, fallback included.
const greetDrawn = computed(() => {
  const out = OUTPUTS[state.output]
  return greetDirection(state.greet.variant, t.value.look, !!state.photo, out.w, out.h).drawn
})
const groups = computed(() => badgeGroups(t.value.gaps, state.surfaces, greetDrawn.value))
function pos(surface: string) {
  const p = { ...BADGE_POSITIONS[surface as keyof typeof BADGE_POSITIONS] }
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
