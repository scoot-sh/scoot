<script setup lang="ts">
// Slot A or B for a reference read-out (critique, preview, ID map). Each
// item's name starts with what it reads, so the many on one tab stay
// distinct to a screen reader.
import { SegmentedControl, SegmentedControlIndicator, SegmentedControlItem } from "@ui-sdk/vue/segmented-control"
import type { Slot } from "../../edit"

defineProps<{ what: string }>()
const slot = defineModel<Slot>({ required: true })
</script>

<template>
  <SegmentedControl v-model="slot" :aria-label="`${what} slot`" class="l-seg">
    <SegmentedControlIndicator class="l-seg-ind" />
    <SegmentedControlItem value="a" class="l-chip" :aria-label="`${what}: Slot A`">Slot A</SegmentedControlItem>
    <SegmentedControlItem value="b" class="l-chip" :aria-label="`${what}: Slot B`">Slot B</SegmentedControlItem>
  </SegmentedControl>
</template>
