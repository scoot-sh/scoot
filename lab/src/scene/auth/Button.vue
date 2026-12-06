<script setup lang="ts">
// A text button: a 40 px capsule (the field's height family, the shape
// language's "inputs and status are capsules"), never narrower than tall,
// 18 px of pad, label weight 500 in `foreground`. Native twin: scootui's
// entry::ButtonPainter. Fills come from the desktop's own buttons (the
// notification card's): `primary` is the accent washed over the surface
// at the ladder's pressed step, not a solid accent block; `danger` the
// same with `urgent`; `quiet` the frosted surface with a hairline; `bare`
// (inside a capsule group, the armed confirm) nothing until hovered. All
// sit at the frosted tint over the backdrop. States follow the ladder:
// hover and pressed lay `foreground` over the fill at those steps;
// focus shows the shared ring after keyboard navigation only; disabled
// drops to 45 %; busy keeps the label's width and shows the spinner.
//
// `force` pins a state for the component sheet; without it the button is
// live (pointer and keyboard).
import { computed, onBeforeUnmount, ref, watch } from "vue"
import { BUSY_STOP_MS, BUTTON_HEIGHT, BUTTON_PAD, BUTTON_SPINNER, BUTTON_TEXT, CONTROL_WEIGHT, DISABLED_PCT } from "../../tokens/auth"
import { mix, rgba } from "../../tokens/color"
import { LADDER } from "../../tokens/notify"
import FocusRing from "./FocusRing.vue"
import Spinner from "./Spinner.vue"
import { useAuthTheme } from "./theme"
import type { ButtonState } from "./types"

const props = withDefaults(
  defineProps<{
    kind?: "primary" | "quiet" | "danger" | "bare"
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
// Like the field's: the spinner turns at most BUSY_STOP_MS, then holds still.
const stalled = ref(false)
let stallTimer: ReturnType<typeof setTimeout> | null = null
watch(
  isBusy,
  (on) => {
    if (stallTimer) clearTimeout(stallTimer)
    stallTimer = null
    stalled.value = false
    if (on) stallTimer = setTimeout(() => (stalled.value = true), BUSY_STOP_MS)
  },
  { immediate: true },
)
onBeforeUnmount(() => stallTimer && clearTimeout(stallTimer))
const showHover = computed(() => props.force === "hover" || (props.force === undefined && hovered.value && !isDisabled.value))
const showPressed = computed(() => props.force === "pressed" || (props.force === undefined && pressed.value && !isDisabled.value))
const showFocus = computed(() => props.force === "focus" || (props.force === undefined && focusVisible.value))

const colors = computed(() => {
  const A = a.value
  const step = showPressed.value ? LADDER.pressed : showHover.value ? LADDER.hover : 0
  const tinted = (role: string) => mix(A.controlSolid, role, LADDER.pressed)
  const base = props.kind === "primary" ? tinted(A.accent) : props.kind === "danger" ? tinted(A.urgent) : A.controlSolid
  const solid = mix(base, A.fg, step)
  // A bare button shows nothing at rest: it sits on its group's capsule.
  const fill = props.kind === "bare" && step === 0 ? "transparent" : rgba(solid, A.controlAlpha)
  return { fill, gapFill: solid, ink: A.fg, solid }
})

const style = computed(() => {
  const A = a.value
  const shadows: string[] = []
  if (props.kind !== "bare") {
    shadows.push(`inset 0 0 0 1px ${A.hairline}`)
    if (A.highlight) shadows.push(A.highlight)
    if (!isDisabled.value) shadows.push(A.contact)
  }
  const h = A.px(BUTTON_HEIGHT)
  return {
    height: `${h}px`,
    minWidth: `${h}px`,
    padding: `0 ${A.px(BUTTON_PAD)}px`,
    borderRadius: `${h / 2}px`,
    fontSize: `${A.px(BUTTON_TEXT)}px`,
    fontWeight: CONTROL_WEIGHT,
    background: colors.value.fill,
    color: colors.value.ink,
    boxShadow: shadows.join(", "),
    opacity: isDisabled.value ? DISABLED_PCT / 100 : 1,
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
    <span class="label" :style="{ visibility: isBusy ? 'hidden' : undefined }" data-ink :data-ink-color="colors.ink" :data-ink-fill="colors.solid" :data-ink-fill-alpha="a.controlAlpha" :data-ink-exempt="isDisabled || undefined">{{ label }}</span>
    <span v-if="isBusy" class="busy"><Spinner :size="a.px(BUTTON_SPINNER)" :spinning="!a.reduced && !stalled" /></span>
    <FocusRing :visible="showFocus" :gap="colors.gapFill" :radius="`${a.px(BUTTON_HEIGHT) / 2}px`" />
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
