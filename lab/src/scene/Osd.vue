<script setup lang="ts">
// The volume/brightness OSD is wob (third party, themed by the look,
// scoot-look/src/leaves.rs:125-159): 400x40 at the bottom, margin 48, on
// the overlay layer. background = background, bar = accent, border = focus;
// past 100% bar and border turn `urgent`; muted turns them `dim`. wob's own
// geometry: border 4, border offset 4, bar padding 4.
import { computed } from "vue"
import { state } from "../state"
import { useTheme } from "./theme"

const t = useTheme()
const p = computed(() => t.value.r.palette)
const over = computed(() => state.osdValue > 100)
const muted = computed(() => state.osdValue === 0)
const barColor = computed(() => (over.value ? p.value.urgent : muted.value ? p.value.dim : p.value.accent))
const borderColor = computed(() => (over.value ? p.value.urgent : muted.value ? p.value.dim : p.value.focus))
const fill = computed(() => Math.min(100, Math.max(0, state.osdValue)))
</script>

<template>
  <div class="wob" :style="{ background: p.background, borderColor }" data-surface="osd" role="meter" :aria-valuenow="state.osdValue" aria-label="Volume">
    <div class="track" :style="{ background: p.background }">
      <div class="fill" :style="{ width: `${fill}%`, background: barColor }" />
    </div>
  </div>
</template>

<style scoped>
.wob {
  position: absolute;
  left: 50%;
  bottom: 48px;
  translate: -50% 0;
  width: 400px;
  height: 40px;
  box-sizing: border-box;
  border: 4px solid;
  padding: 4px;
  z-index: 45;
}
.track {
  height: 100%;
  padding: 4px;
  box-sizing: border-box;
}
.fill {
  height: 100%;
}
</style>
