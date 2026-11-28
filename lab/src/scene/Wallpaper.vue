<script setup lang="ts">
// scootbg: a color or an image per output, in fill (cover, the default),
// fit (letterboxed in `fill`), stretch, center (unscaled) or tile (unscaled
// from top-left). Lab gap effects: a procedural gradient instead of the
// image, and film grain.
import { computed } from "vue"
import { useTheme } from "./theme"

const t = useTheme()

const GRAIN =
  "url(\"data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='160' height='160'><filter id='n'><feTurbulence type='fractalNoise' baseFrequency='.85' numOctaves='3' stitchTiles='stitch'/><feColorMatrix values='0 0 0 0 .5  0 0 0 0 .5  0 0 0 0 .5  0 0 0 1 0'/></filter><rect width='100%' height='100%' filter='url(%23n)'/></svg>\")"

const style = computed(() => {
  const th = t.value
  const wp = th.r.wallpaper
  const lab = th.lab
  if (th.fx("procedural-wallpaper") && lab["wallpaper-gradient"]?.length) {
    return {
      background: `linear-gradient(${lab["wallpaper-gradient-angle"] ?? 160}deg, ${lab["wallpaper-gradient"].join(", ")})`,
    }
  }
  if (wp.color || !th.wallpaperUrl) return { background: wp.color ?? th.comp.background }
  const url = `url("${th.wallpaperUrl}")`
  const base = { backgroundColor: wp.fill, backgroundImage: url, backgroundRepeat: "no-repeat", backgroundPosition: "center" }
  switch (wp.mode) {
    case "fit":
      return { ...base, backgroundSize: "contain" }
    case "stretch":
      return { ...base, backgroundSize: "100% 100%" }
    case "center":
      return { ...base, backgroundSize: "auto" }
    case "tile":
      return { ...base, backgroundSize: "auto", backgroundRepeat: "repeat", backgroundPosition: "0 0" }
    default:
      return { ...base, backgroundSize: "cover" }
  }
})
const grain = computed(() => (t.value.fx("grain") && t.value.lab.grain ? t.value.lab.grain : 0))
</script>

<template>
  <div class="wallpaper" :style="style" data-surface="wallpaper">
    <div v-if="grain" class="grain" :style="{ opacity: grain * 4, backgroundImage: GRAIN }" />
  </div>
</template>

<style scoped>
.wallpaper {
  position: absolute;
  inset: 0;
}
.grain {
  position: absolute;
  inset: 0;
  mix-blend-mode: overlay;
}
</style>
