<script setup lang="ts">
// A labelled number field that may be left empty (null: the default), with
// − and + as the Generate tab's: out of the tab order, ArrowUp and
// ArrowDown in the field step it.
import { NumberInput, NumberInputControl, NumberInputDecrement, NumberInputGroup, NumberInputIncrement } from "@ui-sdk/vue/number-input"

defineProps<{ label: string; name: string; min: number; max: number; step?: number; placeholder?: string }>()
const value = defineModel<number | null>({ required: true })
</script>

<template>
  <div class="l-field">
    <label class="l-label">{{ label }}</label>
    <NumberInput class="l-num" :value="value" :min="min" :max="max" :step="step ?? 1" @value-change="(v: number | null) => (value = v)">
      <NumberInputGroup class="l-num-group">
        <NumberInputDecrement :aria-label="`Decrease ${name.toLowerCase()}`" class="l-step">−</NumberInputDecrement>
        <NumberInputControl :aria-label="name" class="l-input l-mono" :placeholder="placeholder" />
        <NumberInputIncrement :aria-label="`Increase ${name.toLowerCase()}`" class="l-step">+</NumberInputIncrement>
      </NumberInputGroup>
    </NumberInput>
  </div>
</template>
