<script setup lang="ts">
// A surface's options in the header: a titled group of chips, and the
// group's one status line (a live region, always in the page), which says
// why a value was refused.
defineProps<{ title: string; surface: string; note: string }>()
</script>

<template>
  <div class="opt-group" role="group" :aria-label="`${title} options`" :data-surface-options="surface" data-own-keys>
    <span class="opt-title">{{ title }}</span>
    <slot />
    <p class="opt-note l-status" role="status" :aria-label="`${title} options result`">{{ note }}</p>
  </div>
</template>
