<script setup lang="ts">
// scootbg: a color or an image per output, in fill (cover, the default),
// fit (letterboxed in `fill`), stretch, center (unscaled) or tile (unscaled
// from top-left). What it paints comes from ./wallpaper.ts (scene spec,
// gradient, image or color); the grain overlay stands in for the grain a
// scene bakes into its WebP.
import { computed } from "vue"
import { state, workspace } from "../state"
import { useStrip } from "./strip"
import { useTheme } from "./theme"
import { injectWallpaper } from "./wallpaper"
import { tx } from "../transition/player"
import TransitionCanvas from "../transition/TransitionCanvas.vue"

const props = defineProps<{ side?: "a" | "b" }>()
// A transition (lab.transition) runs on slot A only.
const transitioning = computed(() => tx.active && props.side !== "b")

const t = useTheme()

// gap:wallpaper-parallax: the picture is laid out wider than the output by
// the strip's overflow times the factor, and slides by view times the
// factor, so it moves at that fraction of the column scroll.
const strip = useStrip(t)
const pan = computed(() => {
  const th = t.value
  const k = th.fx("wallpaper-parallax") ? (th.lab.parallax ?? 0) : 0
  if (!k) return null
  const ws = strip.widths.value
  const total = ws.reduce((a, b) => a + b, 0) + th.desktop.layout.gap * Math.max(0, ws.length - 1)
  const extra = Math.round(Math.max(0, total - strip.area.value.w) * k)
  return { width: `calc(100% + ${extra}px)`, transform: `translateX(${-Math.round(Math.min(workspace.value.view * k, extra))}px)` }
})

const GRAIN =
  "url(\"data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='160' height='160'><filter id='n'><feTurbulence type='fractalNoise' baseFrequency='.85' numOctaves='3' stitchTiles='stitch'/><feColorMatrix values='0 0 0 0 .5  0 0 0 0 .5  0 0 0 0 .5  0 0 0 1 0'/></filter><rect width='100%' height='100%' filter='url(%23n)'/></svg>\")"

const paint = injectWallpaper()
// A dropped-in photo (src/photo/photo.ts) covers the output centered, as
// scootbg's `fill` mode does, over the look's fill color.
const style = computed(() =>
  state.photo
    ? { backgroundImage: `url(${JSON.stringify(state.photo.url)})`, backgroundSize: "cover", backgroundPosition: "center", backgroundColor: t.value.r.wallpaper.fill }
    : paint.value.style,
)
const grain = computed(() => (state.photo ? 0 : paint.value.grain))
</script>

<template>
  <div class="wallpaper" data-surface="wallpaper">
    <TransitionCanvas v-if="transitioning" />
    <div v-else class="pan" :style="[style, pan ?? {}]" />
    <div v-if="grain && !transitioning" class="grain" :style="{ opacity: grain * 4, backgroundImage: GRAIN }" />
  </div>
</template>

<style scoped>
.wallpaper {
  position: absolute;
  inset: 0;
  overflow: hidden;
}
.pan {
  position: absolute;
  inset: 0;
  transition: transform 220ms cubic-bezier(0.23, 1, 0.32, 1);
}
.grain {
  position: absolute;
  inset: 0;
  mix-blend-mode: overlay;
}
</style>
