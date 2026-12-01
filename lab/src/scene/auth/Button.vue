<script setup lang="ts">
// A text button (the confirm rows): 36 px tall, radius CONTROL_RADIUS,
// 16 px of pad, label weight 500. `primary` fills with `accent`, `quiet`
// with the frosted surface and a hairline, `danger` with `urgent` and the
// ink that reads 4.5:1 on it. States follow the ladder: hover and pressed
// lay the button's own ink over its fill at the hover and pressed steps;
// focus shows the shared ring after keyboard navigation only; disabled
// drops to 45 %; busy keeps the label's width and shows the spinner.
//
// `force` pins a state for the component sheet; without it the button is
// live (pointer and keyboard).
import { computed, ref } from "vue"
import { BUTTON_HEIGHT } from "../../tokens/auth"
import { mix, rgba } from "../../tokens/color"
import { LADDER } from "../../tokens/notify"
import { PAD } from "../../tokens/surface"
import FocusRing from "./FocusRing.vue"
import Spinner from "./Spinner.vue"
import { controlRadius, useAuthTheme } from "./theme"
import type { ButtonState } from "./types"

const props = withDefaults(
  defineProps<{
    kind?: "primary" | "quiet" | "danger"
    label: string
    force?: ButtonState
    disabled?: boolean
    busy?: boolean
  }>(),
  { kind: "quiet", force: undefined, disabled: false, busy: false },
)
const emit = defineEmits<{ activate: [] }>()
const a = useAuthTheme()
const el = ref<HTMLButtonElement | null>(null)
defineExpose({ focus: () => el.value?.focus({ focusVisible: true } as FocusOptions) })

const hovered = ref(false)
const pressed = ref(false)
const focusVisible = ref(false)

const isDisabled = computed(() => props.force === "disabled" || (props.force === undefined && props.disabled))
const isBusy = computed(() => props.force === "busy" || (props.force === undefined && props.busy))
const showHover = computed(() => props.force === "hover" || (props.force === undefined && hovered.value && !isDisabled.value))
const showPressed = computed(() => props.force === "pressed" || (props.force === undefined && pressed.value && !isDisabled.value))
const showFocus = computed(() => props.force === "focus" || (props.force === undefined && focusVisible.value))

const colors = computed(() => {
  const A = a.value
  const solid = (fill: string, ink: string, opaque = true) => {
    const step = showPressed.value ? LADDER.pressed : showHover.value ? LADDER.hover : 0
    const base = mix(fill, ink, step)
    return { fill: opaque ? base : rgba(base, A.hc ? 0.94 : 0.8), gapFill: base, ink }
  }
  if (props.kind === "primary") return solid(A.accent, A.accentFg)
  if (props.kind === "danger") return solid(A.urgent, A.urgentInk)
  return solid(A.controlSolid, A.fg, false)
})

const style = computed(() => {
  const A = a.value
  const shadows: string[] = []
  if (props.kind === "quiet") shadows.push(`inset 0 0 0 1px ${A.hairline}`)
  if (A.highlight) shadows.push(A.highlight)
  if (!isDisabled.value) shadows.push(A.contact)
  return {
    height: `${A.px(BUTTON_HEIGHT)}px`,
    padding: `0 ${A.px(PAD)}px`,
    borderRadius: `${controlRadius(A)}px`,
    fontSize: `${A.px(14)}px`,
    background: colors.value.fill,
    color: colors.value.ink,
    boxShadow: shadows.join(", "),
    opacity: isDisabled.value ? 0.45 : 1,
    transition: A.reduced ? "none" : `background-color 80ms ease-out`,
  }
})

function onFocus(e: FocusEvent) {
  const t = e.target as HTMLElement
  focusVisible.value = t.matches?.(":focus-visible") ?? false
}
function activate() {
  if (isDisabled.value || isBusy.value || props.force) return
  emit("activate")
}
</script>

<template>
  <button
    ref="el"
    type="button"
    class="abtn"
    :style="style"
    :disabled="isDisabled"
    :aria-busy="isBusy || undefined"
    :tabindex="force ? -1 : 0"
    data-chain
    @pointerenter="hovered = true"
    @pointerleave="(hovered = false), (pressed = false)"
    @pointerdown="pressed = true"
    @pointerup="pressed = false"
    @focus="onFocus"
    @blur="focusVisible = false"
    @click="activate"
  >
    <span class="label" :style="{ visibility: isBusy ? 'hidden' : undefined }">{{ label }}</span>
    <span v-if="isBusy" class="busy"><Spinner :size="a.px(16)" :spinning="!a.reduced" /></span>
    <FocusRing :visible="showFocus" :gap="colors.gapFill" :radius="controlRadius(a)" />
  </button>
</template>

<style scoped>
.abtn {
  position: relative;
  display: inline-grid;
  place-items: center;
  border: 0;
  margin: 0;
  font: inherit;
  font-weight: 500;
  letter-spacing: -0.005em;
  white-space: nowrap;
  cursor: pointer;
  outline: none;
  -webkit-tap-highlight-color: transparent;
}
.abtn:disabled {
  cursor: default;
}
.label,
.busy {
  grid-area: 1 / 1;
}
.busy {
  display: grid;
  place-items: center;
}
</style>
