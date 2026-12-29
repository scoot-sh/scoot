<script setup lang="ts">
// An icon button (power, switch user, back): a 40 px circle of the
// frosted surface with a hairline and, on dark looks, the lit top edge; a
// 20 px glyph in `foreground`. Hover lifts it a hover step, a press takes
// the pressed step and scales the glyph to 0.96 for 80 ms. Its label is a
// tooltip, and on keyboard focus also a small capsule under the button
// (over it with `tipAbove`, for the power row at the screen's bottom edge),
// so no meaning hangs on hover alone. No ghost buttons on the wallpaper:
// the glyph's contrast must not depend on the photo. Native twin:
// scootui's entry::IconButtonPainter.
import { computed, ref } from "vue"
import { CONTROL_WEIGHT, DISABLED_PCT, ICON_BUTTON, ICON_GLYPH, ICON_LABEL, ICON_LABEL_GAP, ICON_LABEL_PAD, ICON_LABEL_TEXT, PRESSED_GLYPH_PCT } from "../../tokens/auth"
import { mix } from "../../tokens/color"
import { LADDER } from "../../tokens/notify"
import AuthGlyph from "./AuthGlyph.vue"
import FocusRing from "./FocusRing.vue"
import type { AuthIcon } from "./icons"
import { useAuthTheme } from "./theme"
import type { ButtonState } from "./types"

const props = withDefaults(defineProps<{ icon: AuthIcon; label: string; force?: ButtonState; disabled?: boolean; tipAbove?: boolean; tipAlign?: "center" | "start" | "end" }>(), { force: undefined, disabled: false, tipAbove: false, tipAlign: "center" })
const emit = defineEmits<{ activate: [] }>()
const a = useAuthTheme()
const el = ref<HTMLButtonElement | null>(null)
defineExpose({ focus: () => el.value?.focus({ focusVisible: true } as FocusOptions), el })

const hovered = ref(false)
const pressed = ref(false)
const focusVisible = ref(false)
const isDisabled = computed(() => props.force === "disabled" || (props.force === undefined && props.disabled))
const showHover = computed(() => props.force === "hover" || (props.force === undefined && hovered.value && !isDisabled.value))
const showPressed = computed(() => props.force === "pressed" || (props.force === undefined && pressed.value && !isDisabled.value))
const showFocus = computed(() => props.force === "focus" || (props.force === undefined && focusVisible.value))

const solid = computed(() => mix(a.value.controlSolid, a.value.fg, showPressed.value ? LADDER.pressed : showHover.value ? LADDER.hover : 0))
const style = computed(() => {
  const A = a.value
  const d = A.px(ICON_BUTTON)
  const fill = showPressed.value ? A.controlPressed : showHover.value ? A.controlHover : A.controlFill
  return {
    width: `${d}px`,
    height: `${d}px`,
    background: fill,
    color: A.fg,
    boxShadow: [`inset 0 0 0 1px ${A.hairline}`, A.highlight, A.contact].filter(Boolean).join(", "),
    opacity: isDisabled.value && !A.controlFirm ? DISABLED_PCT / 100 : 1,
  }
})
const glyphStyle = computed(() => ({
  opacity: isDisabled.value && a.value.controlFirm ? DISABLED_PCT / 100 : 1,
  transform: showPressed.value && !a.value.reduced ? `scale(${PRESSED_GLYPH_PCT / 100})` : "none",
  transition: a.value.reduced ? "none" : "transform 80ms ease-out",
}))
const tipStyle = computed(() => {
  const A = a.value
  return {
    ...(props.tipAbove ? { bottom: `calc(100% + ${A.px(ICON_LABEL_GAP)}px)` } : { top: `calc(100% + ${A.px(ICON_LABEL_GAP)}px)` }),
    // At a row's end the label lines up with the button's outer edge rather than reaching past it (natively IconButtonPainter::paint_within).
    ...(props.tipAlign === "start" ? { left: "0", translate: "none" } : props.tipAlign === "end" ? { left: "auto", right: "0", translate: "none" } : {}),
    height: `${A.px(ICON_LABEL)}px`,
    minWidth: `${A.px(ICON_LABEL)}px`,
    padding: `0 ${A.px(ICON_LABEL_PAD)}px`,
    borderRadius: `${A.px(ICON_LABEL) / 2}px`,
    fontSize: `${A.px(ICON_LABEL_TEXT)}px`,
    fontWeight: CONTROL_WEIGHT,
    background: A.controlFill,
    color: A.fg,
    boxShadow: [`inset 0 0 0 1px ${A.hairline}`, A.contact].join(", "),
  }
})
function onFocus(e: FocusEvent) {
  focusVisible.value = (e.target as HTMLElement).matches?.(":focus-visible") ?? false
}
function activate() {
  if (isDisabled.value || props.force) return
  emit("activate")
}
</script>

<template>
  <button
    ref="el"
    type="button"
    class="ibtn"
    :style="style"
    :aria-label="label"
    :title="label"
    :disabled="isDisabled"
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
    <span class="g" :style="glyphStyle"><AuthGlyph :name="icon" :size="a.px(ICON_GLYPH)" /></span>
    <FocusRing :visible="showFocus" :gap="solid" radius="50%" />
    <span v-if="showFocus && label" class="tip" :style="tipStyle" data-surface-text>{{ label }}</span>
  </button>
</template>

<style scoped>
.ibtn {
  position: relative;
  display: grid;
  place-items: center;
  flex: none;
  border: 0;
  padding: 0;
  margin: 0;
  border-radius: 50%;
  font: inherit;
  cursor: pointer;
  outline: none;
  -webkit-tap-highlight-color: transparent;
}
.ibtn:disabled {
  cursor: default;
}
.tip {
  position: absolute;
  left: 50%;
  translate: -50% 0;
  display: grid;
  place-items: center;
  white-space: nowrap;
  pointer-events: none;
}
</style>
