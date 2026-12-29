<script setup lang="ts">
// Gives what stands in the login screen's corner the auth theme for the
// pixels it stands on (theme.ts provideAuthGround).
import { provideAuthGround } from "./theme"

const props = defineProps<{ under: [number, number, number][]; line: [number, number, number][] }>()
provideAuthGround(
  () => props.under,
  () => props.line,
)
</script>

<template>
  <slot />
</template>
