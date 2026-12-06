<script setup lang="ts">
// The busy arc: 270° of a 3 px stroke (times the text scale), one turn per
// 900 ms stepped at 30 fps (27 frames a turn, as a 30 fps timer draws it
// natively), so it costs a 20x20 repaint 30 times a second and nothing when
// `spinning` is off (the static arc past BUSY_STOP_MS).
import { computed } from "vue"
import { SPINNER_ARC_DEG, SPINNER_FPS, SPINNER_REV_MS, SPINNER_STROKE } from "../../tokens/auth"
import { useAuthTheme } from "./theme"

const props = withDefaults(defineProps<{ size?: number; spinning?: boolean }>(), { size: 16, spinning: true })
const a = useAuthTheme()
const stroke = computed(() => SPINNER_STROKE * a.value.k)
const r = computed(() => (props.size - stroke.value) / 2)
const dash = computed(() => {
  const c = 2 * Math.PI * r.value
  return `${(c * SPINNER_ARC_DEG) / 360} ${c}`
})
const frames = Math.round((SPINNER_REV_MS * SPINNER_FPS) / 1000)
const style = computed(() => (props.spinning ? { animation: `auth-spin ${SPINNER_REV_MS}ms steps(${frames}) infinite` } : {}))
</script>

<template>
  <svg class="spinner" :width="size" :height="size" :viewBox="`0 0 ${size} ${size}`" :style="style" role="img" aria-label="Checking">
    <circle :cx="size / 2" :cy="size / 2" :r="r" fill="none" stroke="currentColor" :stroke-width="stroke" stroke-linecap="round" :stroke-dasharray="dash" :transform="`rotate(-90 ${size / 2} ${size / 2})`" />
  </svg>
</template>

<style scoped>
.spinner {
  display: block;
  flex: none;
}
</style>

<style>
@keyframes auth-spin {
  to {
    transform: rotate(360deg);
  }
}
</style>
