<script setup lang="ts">
// The keyboard layout in the password field's trailing slot, before ⇪:
// a short code ("EN", "DE") only when the keymap has more than one group
// (`code` null otherwise, and nothing is drawn). A display, not a button:
// a client cannot switch the group. The full name is its tooltip.
import { computed } from "vue"
import { CHIP_WEIGHT, LAYOUT_CHIP } from "../../tokens/auth"
import { boundText, BOUNDS } from "./text"
import { LADDER } from "../../tokens/notify"
import { mix } from "../../tokens/color"
import { useAuthTheme } from "./theme"

const props = defineProps<{ code: string | null; name?: string }>()
const a = useAuthTheme()
const text = computed(() => (props.code ? boundText(props.code, { maxBytes: 12, maxChars: 3, ellipsis: false }).toUpperCase() : ""))
const style = computed(() => {
  const h = a.value.px(LAYOUT_CHIP)
  return {
    height: `${h}px`,
    padding: `0 ${a.value.px(7)}px`,
    borderRadius: `${h / 2}px`,
    fontSize: `${a.value.px(11)}px`,
    fontWeight: CHIP_WEIGHT,
    color: a.value.fg,
    // A hover step of ink over the field's own fill: a quiet inset label.
    background: mix(a.value.fieldSolid, a.value.fg, LADDER.hover),
  }
})
</script>

<template>
  <span v-if="text" class="chip" :style="style" :title="name ? boundText(name, BOUNDS.name) : text" :aria-label="`Keyboard layout ${name ? boundText(name, BOUNDS.name) : text}`">{{ text }}</span>
</template>

<style scoped>
.chip {
  display: inline-grid;
  place-items: center;
  flex: none;
  letter-spacing: 0.04em;
  font-variant-numeric: tabular-nums;
  line-height: 1;
}
</style>
