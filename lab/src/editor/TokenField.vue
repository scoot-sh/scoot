<script setup lang="ts">
// One editable token. The control is a ui-sdk component named by the
// token's dotted path (aria-label), so the agent bridge can read and set
// any token by name: `act({ steps: [{ ref: "palette.accent", action:
// "setValue", args: ["#ff8800"] }] })`. Unset leaves show what they resolve
// to (the fallback) and can be cleared back to it.
import { computed, ref, watch } from "vue"
import { Input } from "@ui-sdk/vue/input"
import { NumberInput, NumberInputControl, NumberInputDecrement, NumberInputGroup, NumberInputIncrement } from "@ui-sdk/vue/number-input"
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/vue/select"
import { Switch, SwitchThumb } from "@ui-sdk/vue/switch"
import { isHex } from "../tokens/color"

export type FieldKind =
  | { type: "color" }
  | { type: "number"; min: number; max: number; step: number; int?: boolean }
  | { type: "enum"; options: readonly string[] }
  | { type: "text" }
  | { type: "bool" }

const props = defineProps<{
  path: string
  label?: string
  kind: FieldKind
  value: unknown
  /** What an unset leaf resolves to, shown as a placeholder. */
  fallback?: string
  /** Resolved color to show in the swatch when unset. */
  resolved?: string
  help?: string
  clearable?: boolean
  tag?: string
}>()
const emit = defineEmits<{ set: [value: unknown] }>()

const text = ref("")
watch(
  () => props.value,
  (v) => (text.value = v === undefined || v === null ? "" : String(v)),
  { immediate: true },
)
const invalid = ref(false)

function onText(v: string) {
  text.value = v
  if (props.kind.type === "color") {
    const hex = v.startsWith("#") ? v : `#${v}`
    if (isHex(hex)) {
      invalid.value = false
      emit("set", hex)
    } else invalid.value = v.length > 0
  } else emit("set", v === "" ? undefined : v)
}
function onPick(e: Event) {
  const v = (e.target as HTMLInputElement).value
  text.value = v
  invalid.value = false
  emit("set", v)
}
const swatch = computed(() => (isHex(props.value) ? props.value : (props.resolved ?? "transparent")))
const num = computed(() => (typeof props.value === "number" ? props.value : null))
function onNum(v: number | null) {
  emit("set", v === null || Number.isNaN(v) ? undefined : props.kind.type === "number" && props.kind.int ? Math.round(v) : v)
}
const UNSET = "(unset)"
const selectValue = computed(() => (typeof props.value === "string" ? props.value : props.value === undefined ? UNSET : String(props.value)))
function onSelect(v: string | null) {
  emit("set", v === null || v === UNSET ? undefined : v)
}
const unset = computed(() => props.value === undefined || props.value === null)
</script>

<template>
  <div class="l-field" :data-unset="unset || undefined" :data-invalid="invalid || undefined">
    <div class="l-label-row">
      <label class="l-label" :title="help">{{ label ?? path }}</label>
      <span v-if="tag" class="l-tag">{{ tag }}</span>
      <button v-if="clearable && !unset" type="button" class="l-clear" :aria-label="`Reset ${path}`" title="Reset to its fallback" @click="emit('set', undefined)">↺</button>
    </div>
    <div class="l-control">
      <template v-if="kind.type === 'color'">
        <label class="l-swatch" :style="{ background: swatch }" :class="{ 'l-derived': unset }">
          <input type="color" :value="isHex(swatch) ? swatch : '#000000'" :aria-label="`${path} picker`" tabindex="-1" @input="onPick" />
        </label>
        <Input class="l-input l-mono" :aria-label="path" :value="text" :placeholder="fallback ? `= ${fallback}` : '#rrggbb'" spellcheck="false" @value-change="onText" />
      </template>
      <NumberInput v-else-if="kind.type === 'number'" class="l-num" :value="num" :min="kind.min" :max="kind.max" :step="kind.step" @value-change="onNum">
        <NumberInputGroup class="l-num-group">
          <NumberInputDecrement :aria-label="`Decrease ${path}`" class="l-step">−</NumberInputDecrement>
          <NumberInputControl :aria-label="path" class="l-input l-mono" :placeholder="fallback ? `= ${fallback}` : ''" />
          <NumberInputIncrement :aria-label="`Increase ${path}`" class="l-step">+</NumberInputIncrement>
        </NumberInputGroup>
      </NumberInput>
      <Select v-else-if="kind.type === 'enum'" :value="selectValue" @value-change="onSelect">
        <SelectTrigger :aria-label="path" class="l-input l-select">
          <SelectValue />
          <span class="l-chev">▾</span>
        </SelectTrigger>
        <SelectContent class="l-menu">
          <SelectItem v-if="clearable !== false" :value="UNSET" class="l-menu-item l-dimmed">{{ fallback ? `(unset = ${fallback})` : "(unset)" }}</SelectItem>
          <SelectItem v-for="o in kind.options" :key="o" :value="o" class="l-menu-item">{{ o }}</SelectItem>
        </SelectContent>
      </Select>
      <Switch v-else-if="kind.type === 'bool'" :checked="value === true" :aria-label="path" class="l-switch" @checked-change="(v: boolean) => emit('set', v)">
        <SwitchThumb class="l-thumb" />
      </Switch>
      <Input v-else class="l-input" :aria-label="path" :value="text" :placeholder="fallback ? `= ${fallback}` : ''" spellcheck="false" @value-change="onText" />
    </div>
  </div>
</template>
