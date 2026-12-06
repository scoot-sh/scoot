<script setup lang="ts">
// One auth kit glyph (./icons.ts) at `size` px in the current color.
import { computed } from "vue"
import { ICON_STROKE } from "../../tokens/auth"
import { AUTH_ICONS, type AuthIcon } from "./icons"
import { useAuthTheme } from "./theme"

const props = withDefaults(defineProps<{ name: AuthIcon; size?: number; stroke?: number }>(), { size: 20, stroke: ICON_STROKE })
const a = useAuthTheme()
// The stroke keeps its width in px whatever the size (ICON_STROKE, 1.75, at
// 20 px), times the text scale as every size is (scootui's widget scale).
const width = computed(() => (props.stroke * a.value.k * 24) / props.size)
</script>

<template>
  <svg class="glyph" :width="size" :height="size" viewBox="0 0 24 24" fill="none" stroke="currentColor" :stroke-width="width" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    <path v-for="(d, i) in AUTH_ICONS[name]" :key="i" :d="d" />
  </svg>
</template>

<style scoped>
.glyph {
  display: block;
  flex: none;
}
</style>
