<script setup lang="ts">
// The lock that ships today, drawn in native mode until scootlock lands
// (gap:scootlock, ./LockScreen.vue): swaylock-effects over the look's pre-blurred wallpaper
// (scootbg writes a ≤320 px blurred copy per output; nix/modules/
// idle-home.nix): indicator always shown, radius 100, thickness 10; ring =
// focus, inside = background, key highlight = accent, line = border, text
// = foreground; and the banner "Locked. Type your password and press Enter
// to unlock." (DejaVu Sans Bold 32 pt, white on #0000008C, 28x18 border)
// composed at 50%,68%. The blur is baked once, so it is native.
import { computed } from "vue"
import { useTheme } from "../theme"

const t = useTheme()
const p = computed(() => t.value.r.palette)
const bg = computed(() => {
  const th = t.value
  if (th.fx("procedural-wallpaper") && th.lab["wallpaper-gradient"]?.length)
    return `linear-gradient(${th.lab["wallpaper-gradient-angle"] ?? 160}deg, ${th.lab["wallpaper-gradient"].join(", ")})`
  return th.wallpaperUrl ? `url("${th.wallpaperUrl}") center/cover` : (th.r.wallpaper.color ?? p.value.background)
})
// The key-highlight arc: a quarter of the ring, as swaylock draws it while typing.
const arc = computed(() => `conic-gradient(from 20deg, ${p.value.accent} 0 40deg, transparent 40deg 360deg)`)
</script>

<template>
  <div class="lock" :style="{ background: p.background }" data-surface="lock">
    <div class="blur" :style="{ background: bg }" />
    <div class="indicator">
      <div class="ring" :style="{ background: p.focus }" />
      <div class="ring hl" :style="{ background: arc }" />
      <div class="inside" :style="{ background: p.background, boxShadow: `0 0 0 1px ${p.border}, inset 0 0 0 1px ${p.border}` }" />
    </div>
    <div class="banner">Locked. Type your password and press Enter to unlock.</div>
  </div>
</template>

<style scoped>
.lock {
  position: absolute;
  inset: 0;
  z-index: 60;
  overflow: hidden;
}
.blur {
  position: absolute;
  inset: -60px;
  filter: blur(28px);
}
.indicator {
  position: absolute;
  left: 50%;
  top: 50%;
  width: 220px;
  height: 220px;
  translate: -50% -50%;
}
.ring {
  position: absolute;
  inset: 0;
  border-radius: 50%;
  -webkit-mask: radial-gradient(circle, transparent 99px, #000 100px);
  mask: radial-gradient(circle, transparent 99px, #000 100px);
}
.inside {
  position: absolute;
  inset: 10px;
  border-radius: 50%;
}
.banner {
  position: absolute;
  left: 50%;
  top: 68%;
  translate: -50% -50%;
  padding: 18px 28px;
  background: #0000008c;
  color: #fff;
  font: 700 32pt/1.2 "DejaVu Sans", sans-serif;
  white-space: nowrap;
}
</style>
