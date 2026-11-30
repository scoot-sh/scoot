<script setup lang="ts">
// A bar glyph. scootbar draws Nerd Font characters through the font chain
// and its built-in SVG paths (volume levels, media play/pause) with its
// path rasterizer, fill only, one tint. The lab draws a Nerd Font MDI
// codepoint as the matching MDI path (same glyph, no font needed), a known
// built-in path by name, an `icon-path` as its path data, and anything
// else as text.
import { computed } from "vue"
import { MDI } from "./mdi"
import { BUILTIN_PATHS } from "./icons"
import { hasOwn } from "../tokens/grammar"

const props = defineProps<{ glyph?: string | null; size: number }>()

const d = computed(() => {
  const g = props.glyph
  if (!g) return null
  // Own names only: a glyph "toString" is text, not Object.prototype.toString.
  if (hasOwn(BUILTIN_PATHS, g)) return BUILTIN_PATHS[g]
  // A module's `icon-path`: SVG path data on the 24 by 24 viewbox.
  if (/^M[\d\s.,\-MLCZz]+$/.test(g)) return g
  const cp = g.codePointAt(0)
  if (cp !== undefined && [...g].length === 1) {
    const hex = cp.toString(16).toUpperCase().padStart(4, "0")
    return hasOwn(MDI, hex) ? MDI[hex]!.d : null
  }
  return null
})
</script>

<template>
  <svg v-if="d" class="icon" :width="size" :height="size" viewBox="0 0 24 24" aria-hidden="true">
    <path :d="d" fill="currentColor" />
  </svg>
  <span v-else-if="glyph" class="icon-text">{{ glyph }}</span>
</template>

<style scoped>
.icon {
  display: block;
  flex: none;
}
.icon-text {
  flex: none;
}
</style>
