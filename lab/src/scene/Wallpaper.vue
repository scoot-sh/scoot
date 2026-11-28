<script setup lang="ts">
// scootbg: a color or an image per output, in fill (cover, the default),
// fit (letterboxed in `fill`), stretch, center (unscaled) or tile (unscaled
// from top-left). Lab gap effects: a procedural gradient instead of the
// image, and film grain.
import { computed } from "vue"
import { workspace } from "../state"
import { useStrip } from "./strip"
import { useTheme } from "./theme"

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
  <div class="wallpaper" data-surface="wallpaper">
    <div class="pan" :style="[style, pan ?? {}]" />
    <div v-if="grain" class="grain" :style="{ opacity: grain * 4, backgroundImage: GRAIN }" />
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
