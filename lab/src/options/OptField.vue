<script setup lang="ts">
// A typed value in a surface's options: a number, text, a date and time, or
// several lines. It commits on change (Enter, leaving it, a spin step), not
// on every key; refused, it goes back to the value the mock holds.
import { computed } from "vue"

const props = defineProps<{
  label: string
  name: string
  value: string | number | null
  type?: "number" | "text" | "datetime-local" | "lines"
  min?: number
  max?: number
  step?: number
  placeholder?: string
  maxlength?: number
  /** The field's width in characters. */
  size?: number
}>()
/** set returns whether the value was taken. */
const emit = defineEmits<{ set: [value: string, done: (ok: boolean) => void] }>()
const shown = computed(() => (props.value === null ? "" : String(props.value)))
function commit(e: Event) {
  const el = e.target as HTMLInputElement | HTMLTextAreaElement
  if (el.value === shown.value) return
  emit("set", el.value, (ok) => {
    if (!ok) el.value = shown.value
  })
}
</script>

<template>
  <label class="l-chip opt opt-field" :class="{ lines: type === 'lines' }">
    <span class="opt-k">{{ label }}</span>
    <textarea
      v-if="type === 'lines'"
      class="opt-input"
      :aria-label="name"
      :value="shown"
      rows="2"
      :cols="size ?? 28"
      :maxlength="maxlength"
      :placeholder="placeholder"
      spellcheck="false"
      @change="commit"
    />
    <input
      v-else
      class="opt-input"
      :type="type ?? 'text'"
      :aria-label="name"
      :value="shown"
      :min="min"
      :max="max"
      :step="step"
      :maxlength="maxlength"
      :placeholder="placeholder"
      :style="{ width: `${(size ?? 6) + 2}ch` }"
      spellcheck="false"
      autocomplete="off"
      @change="commit"
    />
  </label>
</template>
