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
import Files from "./clients/Files.vue"
import Music from "./clients/Music.vue"
import Chat from "./clients/Chat.vue"
import { mix } from "../tokens/color"
import { OUTPUTS, state } from "../state"
import { appColor } from "../tokens/app-color"
import { injectWallpaper } from "./wallpaper"

const props = defineProps<{ rect: Rect; model: WindowModel; focused: boolean; transition: string; agent?: boolean }>()
const t = useTheme()

const ring = computed(() => {
  const th = t.value
  const c = th.comp
  const gap = th.desktop.layout.gap
  const width = clampRing(props.focused ? c.ringWidth : c.ringInactiveWidth, gap)
  // shape.ring-tint (native: decorations.rs tinted_ring_color): the focused
  // ring takes this much of the window's app color, searched against the
  // compositor's background with the active color as the ink candidate.
  const tint = props.focused ? c.ringTint : 0
  const own = tint > 0 ? appColor(props.model.app, c.background, c.activeColor) : null
  const active = own ? mix(c.activeColor, own.fill, tint * 255) : c.activeColor
  return { width, color: props.focused ? active : c.inactiveColor }
})
const radius = computed(() => clampRadius(t.value.comp.cornerRadius, props.rect.w, props.rect.h))

const frame = computed(() => {
  const th = t.value
  const r = radius.value
  const shadows: string[] = []
  const gradient = props.focused && th.fx("gradient-ring") && th.lab["ring-gradient"]
  if (ring.value.width > 0 && !gradient) shadows.push(`0 0 0 ${ring.value.width}px ${ring.value.color}`)
  // gap:ring-glow: a soft bloom of the ring color around the focused window.
  if (glow.value) shadows.push(`0 0 12px 1px ${rgba(ring.value.color, glow.value * 0.55)}`)
  // gap:agent-presence: the window an agent acts on wears the agent color.
  if (agentColor.value) shadows.push(`0 0 0 2px ${agentColor.value}`, `0 0 16px 2px ${rgba(agentColor.value, 0.35)}`)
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

const glow = computed(() => {
  const th = t.value
  return props.focused && th.fx("ring-glow") && ring.value.width > 0 ? (th.lab["ring-glow"] ?? 0) : 0
})
const agentColor = computed(() => {
  const th = t.value
  return props.agent && th.fx("agent-presence") ? (th.lab["agent-color"] ?? null) : null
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
      <div v-if="glow" class="glow" :style="{ boxShadow: `inset 0 0 0 1px ${rgba(ring.color, glow)}`, borderRadius: 'inherit' }" />
    </div>
    <template v-if="agentColor">
      <div class="agent-tag" :style="{ background: agentColor, color: '#fff' }">Agent</div>
      <div class="agent-cursor" :style="{ left: `${Math.round(rect.w * 0.58)}px`, top: `${Math.round(rect.h * 0.46)}px` }">
        <svg width="22" height="22" viewBox="0 0 24 24" aria-hidden="true"><path d="M4 2.5v17.2l4.7-4.4 3 6.7 3-1.3-3-6.6 6.5-.3L4 2.5Z" :fill="agentColor" stroke="#fff" stroke-width="1.4" stroke-linejoin="round" /></svg>
        <span class="agent-label" :style="{ background: agentColor }">typing</span>
      </div>
    </template>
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
.glow {
  position: absolute;
  inset: 0;
  pointer-events: none;
}
.agent-tag {
  position: absolute;
  top: -11px;
  left: 14px;
  height: 20px;
  line-height: 20px;
  padding: 0 9px;
  border-radius: 999px;
  font: 600 11px/20px var(--font-ui);
  letter-spacing: 0.02em;
  z-index: 2;
}
.agent-cursor {
  position: absolute;
  z-index: 3;
  display: flex;
  align-items: flex-start;
  gap: 2px;
  filter: drop-shadow(0 2px 4px rgb(0 0 0 / 0.35));
}
.agent-label {
  margin-top: 16px;
  padding: 2px 8px;
  border-radius: 999px;
  color: #fff;
  font: 600 11px/16px var(--font-ui);
}
.dim {
  position: absolute;
  inset: 0;
  pointer-events: none;
}
</style>
