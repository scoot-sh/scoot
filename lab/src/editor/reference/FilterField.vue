<script setup lang="ts">
// The filter a long reference list shares: a labelled search field and a
// count of what it shows, announced as it changes.
import { Input } from "@ui-sdk/vue/input"

defineProps<{ label: string; shown: number; total: number; noun: string }>()
const text = defineModel<string>({ required: true })
</script>

<template>
  <div class="filter">
    <Input class="l-input" type="search" :aria-label="label" :placeholder="`${label}…`" :value="text" spellcheck="false" @value-change="(v: string) => (text = v)" />
    <p class="l-ref-p count" role="status" :aria-label="`${label} count`">{{ shown === total ? `${total} ${noun}` : `${shown} of ${total} ${noun}` }}</p>
  </div>
</template>

<style scoped>
.filter {
  display: grid;
  gap: 6px;
}
.count {
  font-size: 12px;
}
</style>
