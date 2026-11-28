<script setup lang="ts">
// One tiled window as the compositor draws it: the client's buffer, a focus
// ring outside the window rect (clamped to gap/2, active = focus color,
// inactive = border color, snapping on focus change), and rounded corners
// clipping window and ring together. Natively the corner clip is a 1 px
// staircase (rounded.rs); anti-aliased corners are gap:aa-window-corners.
import { computed } from "vue"
import type { WindowModel } from "../state"
import { rgba } from "../tokens/color"
import { clampRadius, clampRing, staircaseClip, type Rect } from "./layout"
import { cornerShape, useTheme } from "./theme"
import Terminal from "./clients/Terminal.vue"
import Editor from "./clients/Editor.vue"
import Browser from "./clients/Browser.vue"
import Btop from "./clients/Btop.vue"

const props = defineProps<{ rect: Rect; model: WindowModel; focused: boolean; transition: string }>()
const t = useTheme()

const ring = computed(() => {
  const c = t.value.comp
  const gap = t.value.desktop.layout.gap
  const width = clampRing(props.focused ? c.ringWidth : c.ringInactiveWidth, gap)
  return { width, color: props.focused ? c.activeColor : c.inactiveColor }
})
const radius = computed(() => clampRadius(t.value.comp.cornerRadius, props.rect.w, props.rect.h))

const frame = computed(() => {
  const th = t.value
  const r = radius.value
  const shadows: string[] = []
  const gradient = props.focused && th.fx("gradient-ring") && th.lab["ring-gradient"]
  if (ring.value.width > 0 && !gradient) shadows.push(`0 0 0 ${ring.value.width}px ${ring.value.color}`)
  const ws = th.fx("window-shadow") ? th.lab["window-shadow"] : undefined
  if (ws === "soft") shadows.push(`0 4px 12px ${rgba("#000000", 0.36)}`)
  if (ws === "deep") shadows.push(`0 10px 28px ${rgba("#000000", 0.55)}`)
  return {
    left: `${props.rect.x}px`,
    top: `${props.rect.y}px`,
    width: `${props.rect.w}px`,
    height: `${props.rect.h}px`,
    borderRadius: `${r}px`,
    boxShadow: shadows.join(", ") || "none",
    transition: props.transition,
    ...smooth.value,
  }
})

// gap:continuous-corners on windows rides on gap:aa-window-corners: the
// staircase cut has no profile to change.
const smooth = computed(() => (t.value.fx("aa-window-corners") ? cornerShape(t.value) : {}))

const gradientRing = computed(() => {
  const th = t.value
  const g = th.lab["ring-gradient"]
  if (!props.focused || !th.fx("gradient-ring") || !g || ring.value.width === 0) return null
  const w = ring.value.width
  return {
    inset: `${-w}px`,
    borderRadius: `${radius.value + w}px`,
    padding: `${w}px`,
    background: `linear-gradient(${th.lab["ring-gradient-angle"] ?? 45}deg, ${g[0]}, ${g[1]})`,
    ...smooth.value,
  }
})

const clip = computed(() => {
  if (t.value.fx("aa-window-corners")) return { borderRadius: `${radius.value}px`, overflow: "hidden", ...smooth.value }
  const path = staircaseClip(props.rect.w, props.rect.h, radius.value)
  return path === "none" ? {} : { clipPath: path }
})

const dim = computed(() => {
  const th = t.value
  return !props.focused && th.fx("focus-dim") ? (th.lab["unfocused-dim"] ?? 0) : 0
})

const client = computed(() => {
  switch (props.model.kind) {
    case "editor":
      return Editor
    case "browser":
      return Browser
    case "btop":
      return Btop
    default:
      return Terminal
  }
})
</script>

<template>
  <div class="window" :style="frame" :data-focused="focused || undefined" :data-kind="model.kind">
    <div v-if="gradientRing" class="gradient-ring" :style="gradientRing" />
    <div class="content" :style="clip">
      <component :is="client" :kind="model.kind" :focused="focused" :w="rect.w" :h="rect.h" :title="model.title" />
      <div v-if="dim" class="dim" :style="{ background: `rgb(0 0 0 / ${dim})` }" />
    </div>
  </div>
</template>

<style scoped>
.window {
  position: absolute;
}
.content {
  position: absolute;
  inset: 0;
}
.gradient-ring {
  position: absolute;
  -webkit-mask:
    linear-gradient(#000 0 0) content-box,
    linear-gradient(#000 0 0);
  -webkit-mask-composite: xor;
  mask-composite: exclude;
}
.dim {
  position: absolute;
  inset: 0;
  pointer-events: none;
}
</style>
