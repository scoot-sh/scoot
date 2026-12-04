<script setup lang="ts">
// One choice in a surface's options: a chip showing its label and value,
// opening a menu. The name is the group's word plus the visible label.
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/vue/select"

defineProps<{ label: string; name: string; value: string; options: readonly { value: string; label: string }[] }>()
const emit = defineEmits<{ set: [value: string] }>()
</script>

<template>
  <Select :value="value" @value-change="(v: string | null) => v !== null && v !== value && emit('set', v)">
    <SelectTrigger :aria-label="name" class="l-chip opt">
      <span class="opt-k">{{ label }}</span>
      <SelectValue />
      <span class="l-chev">▾</span>
    </SelectTrigger>
    <SelectContent class="l-menu">
      <SelectItem v-for="o in options" :key="o.value" :value="o.value" class="l-menu-item">{{ o.label }}</SelectItem>
    </SelectContent>
  </Select>
</template>
