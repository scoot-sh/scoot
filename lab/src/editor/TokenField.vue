<script setup lang="ts">
// One editable token. The control is a ui-sdk component named by the
// token's dotted path (aria-label), so the agent bridge can read and set
// any token by name: `act({ steps: [{ ref: "palette.accent", action:
// "setValue", args: ["#ff8800"] }] })`. Unset leaves show what they resolve
// to (the fallback) and can be cleared back to it.
//
// `apply` sets the value and returns why it was refused (null: taken). A
// refusal shows under the field, in a live region the control names with
// aria-describedby and marks aria-invalid, until the field's value changes
// (taken, set elsewhere, or another look). A typed field (text, color)
// still applies each keystroke it can, but holds a refusal back until the
// edit is committed (Enter or leaving the field), so a half-typed value
// neither announces nor moves the layout. The token's help is the
// control's description too: a quiet line under the control, always shown,
// so it never covers the row below and showing it never moves one.
import { computed, ref, useId, watch } from "vue"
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
  /** Set the value; the reason it was refused, or null. */
  apply: (value: unknown) => string | null
}>()

/** The name in pieces after each dot, hyphen and underscore: a long one wraps there, whole, instead of being cut off. */
const nameParts = computed(() => (props.label ?? props.path).split(/(?<=[._-])/))

const text = ref("")
/** Why the last edit was refused: what the field shows is not the look's value. */
const error = ref<string | null>(null)
/** A typed field's refusal, shown once the edit is committed (null: what is typed was taken). */
const typed = ref<string | null>(null)
watch(
  () => props.value,
  (v) => {
    text.value = v === undefined || v === null ? "" : String(v)
    error.value = null
    typed.value = null
  },
  { immediate: true },
)
const id = useId()
const errorId = `${id}-error`
const helpId = `${id}-help`
const describedBy = computed(() => [error.value ? errorId : null, props.help ? helpId : null].filter(Boolean).join(" ") || undefined)

function set(v: unknown) {
  error.value = props.apply(v)
}
function onText(v: string) {
  text.value = v
  if (props.kind.type === "color") {
    const hex = v.startsWith("#") ? v : `#${v}`
    typed.value = isHex(hex) ? props.apply(hex) : v.length > 0 ? `${props.path}: not a color (#rrggbb)` : null
  } else typed.value = props.apply(v === "" ? undefined : v)
  // Taken: nothing is wrong any more, say so at once.
  if (!typed.value) error.value = null
}
/** Enter or leaving a typed field: its refusal, if any, is now the field's. */
function commit() {
  error.value = typed.value
}
function onPick(e: Event) {
  const v = (e.target as HTMLInputElement).value
  text.value = v
  set(v)
}
const swatch = computed(() => (isHex(props.value) ? props.value : (props.resolved ?? "transparent")))
const num = computed(() => (typeof props.value === "number" ? props.value : null))
function onNum(v: number | null) {
  set(v === null || Number.isNaN(v) ? undefined : props.kind.type === "number" && props.kind.int ? Math.round(v) : v)
}
const UNSET = "(unset)"
const selectValue = computed(() => (typeof props.value === "string" ? props.value : props.value === undefined ? UNSET : String(props.value)))
function onSelect(v: string | null) {
  set(v === null || v === UNSET ? undefined : v)
}
const unset = computed(() => props.value === undefined || props.value === null)
</script>

<template>
  <div class="l-field" :data-unset="unset || undefined" :data-invalid="error ? true : undefined">
    <div class="l-label-row">
      <label class="l-label"><template v-for="(part, i) in nameParts" :key="i"><wbr v-if="i" />{{ part }}</template></label>
      <span v-if="tag" class="l-tag">{{ tag }}</span>
      <button v-if="clearable && !unset" type="button" class="l-clear" :aria-label="`Reset ${path}`" title="Reset to its fallback" @click="set(undefined)">↺</button>
    </div>
    <div class="l-control">
      <template v-if="kind.type === 'color'">
        <label class="l-swatch" :style="{ background: swatch }" :class="{ 'l-derived': unset }">
          <input type="color" :value="isHex(swatch) ? swatch : '#000000'" :aria-label="`${path} picker`" tabindex="-1" @input="onPick" />
        </label>
        <Input class="l-input l-mono" :aria-label="path" :aria-invalid="error ? true : undefined" :aria-describedby="describedBy" :value="text" :placeholder="fallback ? `= ${fallback}` : '#rrggbb'" spellcheck="false" @value-change="onText" @blur="commit" @keydown.enter="commit" />
      </template>
      <NumberInput v-else-if="kind.type === 'number'" class="l-num" :value="num" :min="kind.min" :max="kind.max" :step="kind.step" @value-change="onNum">
        <NumberInputGroup class="l-num-group">
          <NumberInputDecrement :aria-label="`Decrease ${path}`" class="l-step">−</NumberInputDecrement>
          <NumberInputControl :aria-label="path" :aria-invalid="error ? true : undefined" :aria-describedby="describedBy" class="l-input l-mono" :placeholder="fallback ? `= ${fallback}` : ''" />
          <NumberInputIncrement :aria-label="`Increase ${path}`" class="l-step">+</NumberInputIncrement>
        </NumberInputGroup>
      </NumberInput>
      <Select v-else-if="kind.type === 'enum'" :value="selectValue" @value-change="onSelect">
        <SelectTrigger :aria-label="path" :aria-invalid="error ? true : undefined" :aria-describedby="describedBy" class="l-input l-select">
          <SelectValue />
          <span class="l-chev">▾</span>
        </SelectTrigger>
        <SelectContent class="l-menu">
          <SelectItem v-if="clearable !== false" :value="UNSET" class="l-menu-item l-dimmed">{{ fallback ? `(unset = ${fallback})` : "(unset)" }}</SelectItem>
          <SelectItem v-for="o in kind.options" :key="o" :value="o" class="l-menu-item">{{ o }}</SelectItem>
        </SelectContent>
      </Select>
      <Switch v-else-if="kind.type === 'bool'" :checked="value === true" :aria-label="path" :aria-invalid="error ? true : undefined" :aria-describedby="describedBy" class="l-switch" @checked-change="(v: boolean) => set(v)">
        <SwitchThumb class="l-thumb" />
      </Switch>
      <Input v-else class="l-input" :aria-label="path" :aria-invalid="error ? true : undefined" :aria-describedby="describedBy" :value="text" :placeholder="fallback ? `= ${fallback}` : ''" spellcheck="false" @value-change="onText" @blur="commit" @keydown.enter="commit" />
    </div>
    <!-- Always in the page, so a screen reader hears the refusal the moment it appears. -->
    <p :id="errorId" class="l-error" aria-live="polite">{{ error ?? "" }}</p>
    <p v-if="help" :id="helpId" class="l-help">{{ help }}</p>
  </div>
</template>
