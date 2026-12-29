<script setup lang="ts">
// The lock's and greeter's backdrop (brief §1.1): the look's wallpaper,
// blurred (natively scootbg's ≤320 px blurred copy per output, upscaled
// once), then `background` as a scrim strongest behind the text column and
// lightest over the wallpaper's subject, then one soft bloom of `accent`
// behind the clock ("lit from the look"). Natively all three are baked once
// into a persistent buffer and cost nothing per frame; the lab draws them
// with a CSS blur and two gradients (LAB_APPROXIMATIONS auth-backdrop-blur).
// High contrast: a flat scrim at 85 % and no glow.
import { computed } from "vue"
import { state } from "../../state"
import { injectWallpaper } from "../wallpaper"
import { useTheme } from "../theme"
import { glowCss, scrimCss, type Glow, type ScrimAlphas, type Side } from "./backdrop"
import { BLEED_PX, BLUR_PX } from "./sample"
import { useAuthTheme } from "./theme"

const props = defineProps<{ side: Side; scrim: ScrimAlphas; glow?: Glow | null }>()
const t = useTheme()
const a = useAuthTheme()
const paint = injectWallpaper()

/** The picture under the blur: a dropped-in photo, else the look's own paint. */
const picture = computed<Record<string, string>>(() =>
  state.photo
    ? { backgroundImage: `url(${JSON.stringify(state.photo.url)})`, backgroundSize: "cover", backgroundPosition: "center", backgroundColor: t.value.r.wallpaper.fill }
    : paint.value.style,
)
defineExpose({ picture })
const layers = computed(() => {
  const A = a.value
  const bg = [scrimCss(A.bg, props.side, props.scrim, A.hc)]
  if (props.glow && !A.hc && !props.scrim.full) bg.unshift(glowCss(A.accent, props.glow, A.dark))
  return bg.join(", ")
})
</script>

<template>
  <div class="backdrop" :style="{ background: a.bg }" data-auth-backdrop>
    <div class="blur" :style="[picture, { inset: `-${BLEED_PX}px`, filter: `blur(${BLUR_PX}px)` }]" />
    <div class="wash" :style="{ background: layers }" />
  </div>
</template>

<style scoped>
.backdrop {
  position: absolute;
  inset: 0;
  overflow: hidden;
}
.blur,
.wash {
  position: absolute;
}
.wash {
  inset: 0;
}
</style>
