<script setup lang="ts">
// The wallpaper while a transition runs: the player's blended frame, drawn
// at the output size (half size while it plays).
import { onBeforeUnmount, onMounted, ref } from "vue"
import { attachCanvas } from "./player"

const el = ref<HTMLCanvasElement | null>(null)
onMounted(() => attachCanvas(el.value))
onBeforeUnmount(() => attachCanvas(null))
</script>

<template>
  <canvas ref="el" class="transition" data-transition />
</template>

<style scoped>
.transition {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
}
</style>
