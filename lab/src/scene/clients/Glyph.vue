<script setup lang="ts">
defineProps<{ d: string; size?: number }>()
</script>

<template>
  <svg class="glyph" :width="size ?? 16" :height="size ?? 16" viewBox="0 0 24 24" aria-hidden="true"><path :d="d" fill="currentColor" /></svg>
</template>

<style scoped>
.glyph {
  flex: none;
  display: block;
}
</style>
