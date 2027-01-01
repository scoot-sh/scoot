<script setup lang="ts">
// One tiled window as the compositor draws it: the client's buffer, a focus
// ring outside the window rect (clamped to gap/2, active = focus color,
// inactive = border color, snapping on focus change), and rounded corners
// clipping window and ring together: anti-aliased under a painted ring,
// a 1 px staircase with none (rounded.rs; windowCorners).
import { computed } from "vue"
import type { WindowModel } from "../state"
import { rgba, splitAlpha } from "../tokens/color"
import { clampRadius, clampRing, staircaseClip, windowCorners, type Rect } from "./layout"
import { cornerShape, useTheme } from "./theme"
import Terminal from "./clients/Terminal.vue"
import Editor from "./clients/Editor.vue"
import Browser from "./clients/Browser.vue"
import Btop from "./clients/Btop.vue"
import Files from "./clients/Files.vue"
import Music from "./clients/Music.vue"
import Chat from "./clients/Chat.vue"
import { mix } from "../tokens/color"
import { OUTPUTS, state } from "../state"
import { tintedRing } from "../tokens/app-color"
import { injectWallpaper } from "./wallpaper"

const props = defineProps<{ rect: Rect; model: WindowModel; focused: boolean; transition: string; agent?: boolean }>()
const t = useTheme()

const ring = computed(() => {
  const th = t.value
  const c = th.comp
  const gap = th.desktop.layout.gap
  // The window an agent acts on wears the agent's color, focused or not, at
  // least 2 px wide (src/scoot/agent.blood frame_around).
  if (props.agent) return { width: clampRing(Math.max(props.focused ? c.ringWidth : c.ringInactiveWidth, 2), gap), color: c.agentColor }
  const width = clampRing(props.focused ? c.ringWidth : c.ringInactiveWidth, gap)
  // shape.ring-tint (native: focus_tint.rs tint_toward_app): the focused
  // ring's hue turns this far toward the window's app hue, at the active
  // color's own OKLCH lightness and chroma; a #rrggbbaa color keeps its alpha.
  const active = props.focused ? tintedRing(c.activeColor, props.model.app, c.ringTint) : c.activeColor
  return { width, color: props.focused ? active : c.inactiveColor }
})
const radius = computed(() => clampRadius(t.value.comp.cornerRadius, props.rect.w, props.rect.h))

const frame = computed(() => {
  const th = t.value
  const r = radius.value
  const shadows: string[] = []
  const gradient = props.focused && !props.agent && th.fx("gradient-ring") && th.lab["ring-gradient"]
  if (ring.value.width > 0 && !gradient) shadows.push(`0 0 0 ${ring.value.width}px ${ring.value.color}`)
  // The focused ring's glow (focus_ring_glow) and the window's shadow
  // (effects.shadow, window_shadow) are drawn by Strip.vue, under every
  // window, as the compositor draws them.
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

// Mocu's rim (src/scoot-cursor/draw.blood rim_of): dark around a light fill, light around a dark one.
const pointer = computed(() => {
  const fill = splitAlpha(t.value.comp.agentColor).hex
  const [r, g, b] = [1, 3, 5].map((i) => Number.parseInt(fill.slice(i, i + 2), 16)) as [number, number, number]
  return { fill, rim: 0.2126 * r + 0.7152 * g + 0.0722 * b < 0.45 * 255 ? "#f9f9f9" : "#222222" }
})

// On the configured ring color, before shape.ring-tint, as painted_ring_width.
const corners = computed(() => {
  const c = t.value.comp
  return windowCorners(ring.value.width, props.agent ? c.agentColor : props.focused ? c.activeColor : c.inactiveColor)
})

// gap:continuous-corners on windows applies to the smooth cut only: the
// lab's staircase is circular (scoot cuts a continuous staircase too).
const smooth = computed(() => (corners.value === "smooth" ? cornerShape(t.value) : {}))

const gradientRing = computed(() => {
  const th = t.value
  const g = th.lab["ring-gradient"]
  if (!props.focused || props.agent || !th.fx("gradient-ring") || !g || ring.value.width === 0) return null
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
  if (corners.value === "smooth") return { borderRadius: `${radius.value}px`, overflow: "hidden", ...smooth.value }
  const path = staircaseClip(props.rect.w, props.rect.h, radius.value)
  return path === "none" ? {} : { clipPath: path }
})

// gap:window-glass: translucent windows show the pre-blurred wallpaper. The
// lab blurs the same paint the wallpaper layer draws, placed at the
// window's output position; scootbg would bake it once per wallpaper set.
const paint = injectWallpaper()
const glass = computed(() => {
  const th = t.value
  if (!th.fx("window-glass") || th.lab["window-glass"] !== "baked") return null
  const out = OUTPUTS[state.output]
  const blur = th.lab["glass-blur"] ?? 28
  return {
    left: `${-props.rect.x}px`,
    top: `${-props.rect.y}px`,
    width: `${out.w}px`,
    height: `${out.h}px`,
    filter: `blur(${blur}px) saturate(1.2)`,
    ...paint.value.style,
  }
})

// App panels (GTK headerbars, sidebars, content) as the client paints them:
// opaque natively, translucent under window glass.
const appVars = computed(() => {
  const th = t.value
  const p = th.r.palette
  const a = glass.value ? (th.lab["window-glass-alpha"] ?? 0.8) : 1
  const panel = mix(p.surface, p.foreground, th.r.polarity === "light" ? 8 : 10)
  return {
    "--app-bg": rgba(p.background, a),
    "--app-panel": rgba(panel, glass.value ? Math.max(0.3, a - 0.08) : 1),
  }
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
    case "files":
      return Files
    case "music":
      return Music
    case "chat":
      return Chat
    default:
      return Terminal
  }
})
</script>

<template>
  <div class="window" :style="frame" :data-focused="focused || undefined" :data-kind="model.kind">
    <div v-if="gradientRing" class="gradient-ring" :style="gradientRing" />
    <div class="content" :style="[clip, appVars]">
      <div v-if="glass" class="glass" :style="glass" />
      <component :is="client" :kind="model.kind" :focused="focused" :w="rect.w" :h="rect.h" :title="model.title" />
      <div v-if="dim" class="dim" :style="{ background: `rgb(0 0 0 / ${dim})` }" />
    </div>
    <!-- The pointer an agent moves: scoot's own arrow (src/scoot-cursor/art.blood) in the agent's color, its tip on the spot. -->
    <svg
      v-if="agent"
      class="agent-pointer"
      :width="t.comp.cursorSize"
      :height="t.comp.cursorSize"
      viewBox="0 0 24 24"
      aria-hidden="true"
      :style="{ left: `${Math.round(rect.w * 0.58)}px`, top: `${Math.round(rect.h * 0.46)}px`, translate: `${-t.comp.cursorSize / 24}px ${-t.comp.cursorSize / 24}px` }"
    >
      <path d="m1 1v13.75l3.94-1.63 1.72 4.16 1.84-0.78-1.71-4.15 3.94-1.63z" :fill="pointer.fill" :stroke="pointer.rim" stroke-width="2" stroke-linejoin="round" paint-order="stroke" />
    </svg>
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
.glass {
  position: absolute;
  pointer-events: none;
}
.agent-pointer {
  position: absolute;
  z-index: 3;
  overflow: visible;
}
.dim {
  position: absolute;
  inset: 0;
  pointer-events: none;
}
</style>
