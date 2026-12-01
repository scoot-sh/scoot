<script setup lang="ts">
// Gives its subtree its own theme (and the theme's CSS variables): the bar
// takes its own while a transition cross-fades it on a lead window.
import { computed } from "vue"
import { provideTheme, type Theme } from "./theme"

const props = defineProps<{ theme: Theme }>()
provideTheme(computed(() => props.theme))
</script>

<template>
  <div class="scope" :style="theme.vars"><slot /></div>
</template>

<style scoped>
.scope {
  display: contents;
}
</style>
