<script setup lang="ts">
// The focus ring every auth control shares (brief §1.7): 2 px of `accent`
// at a 2 px offset outside the control, the control's own fill in the gap,
// and a 1 px `background` halo at 60 % outside the ring, so it holds 3:1
// against any wallpaper (accent alone is 1.94:1 on afterglow's scrimmed
// backdrop at worst). Concentric: each layer is the control's radius plus
// its offset. 3 px under high contrast. `glow` adds the password field's
// soft bloom. Native twin: scootui's entry::FocusRing.
//
// Drop it inside a positioned control; it draws outside the control's box
// and takes no input. Buttons show it after keyboard navigation only
// (`:focus-visible`); the password field shows it whenever it is active.
import { computed } from "vue"
import { useAuthTheme } from "./theme"

const props = withDefaults(
  defineProps<{
    visible: boolean
    /** The control's own fill, shown in the ring's gap. */
    gap: string
    /** The ring's color: `accent`, or `urgent` after a failure, `dim` while checking. */
    tone?: string
    radius: number | string
    glow?: boolean
  }>(),
  { tone: undefined, glow: false },
)
const a = useAuthTheme()
const style = computed(() => ({
  borderRadius: typeof props.radius === "number" ? `${props.radius}px` : props.radius,
  boxShadow: props.visible ? a.value.ring(props.tone ?? a.value.accent, props.gap, props.glow).join(", ") : "none",
}))
</script>

<template>
  <span class="focus-ring" :style="style" aria-hidden="true" />
</template>

<style scoped>
.focus-ring {
  position: absolute;
  inset: 0;
  pointer-events: none;
}
</style>
