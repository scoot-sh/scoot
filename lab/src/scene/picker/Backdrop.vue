<script setup lang="ts">
// The picker's frosted backdrop (crates/scootlaunch/src/looks/backdrop.rs):
// the wallpaper blurred, under the launcher's surface at the measured tint.
// Only the wallpaper, never the windows: natively it is scootbg's blurred
// lock picture (made once per wallpaper change, never a blur per frame),
// upscaled under the pane. The lab blurs the wallpaper with CSS instead
// (LAB_APPROXIMATIONS "picker-backdrop").
//
// `x`/`y` place the surface on the output, so the region of the wallpaper
// under it lines up with the wallpaper around it.
import { computed } from "vue"
import { OUTPUTS, state } from "../../state"
import { rgba } from "../../tokens/color"
import { FROSTED } from "../../tokens/surface"
import { pickerInks } from "./inks"
import { useTheme } from "../theme"
import { injectWallpaper } from "../wallpaper"

const props = defineProps<{ x: number; y: number; tint?: number }>()
const t = useTheme()
const paint = injectWallpaper()
const out = computed(() => OUTPUTS[state.output])
const img = computed(() => {
  const base = state.photo
    ? { backgroundImage: `url(${JSON.stringify(state.photo.url)})`, backgroundSize: "cover", backgroundPosition: "center", backgroundColor: t.value.r.wallpaper.fill }
    : paint.value.style
  return {
    ...base,
    left: `${-props.x}px`,
    top: `${-props.y}px`,
    width: `${out.value.w}px`,
    height: `${out.value.h}px`,
    filter: `blur(${FROSTED.blur}px) saturate(1.15)`,
  }
})
// The tint is pickerInks' (inks.ts): FROSTED's, raised until text reads
// over any wallpaper. Over the launcher's surface, as the native pane.
const tint = computed(() => {
  const c = t.value.launch.colors
  return rgba(c.surface, props.tint ?? pickerInks(c).tint / 255)
})
</script>

<template>
  <div class="backdrop" aria-hidden="true">
    <div class="img" :style="img" />
    <div class="tint" :style="{ background: tint }" />
  </div>
</template>

<style scoped>
.backdrop {
  position: absolute;
  inset: 0;
  overflow: hidden;
  border-radius: inherit;
  corner-shape: inherit;
}
.img {
  position: absolute;
  /* The blur reaches past the picture's edge; scale it so no edge goes soft. */
  transform: scale(1.06);
}
.tint {
  position: absolute;
  inset: 0;
}
</style>
