<script setup lang="ts">
// The active workspace's strip of columns, laid out with scoot-core's math
// (layout.ts): usable area below the bar's exclusive zone, columns at their
// proportional widths with `gap` between, stacked windows split evenly,
// the view scrolled the minimal amount to show the focused column. With
// [animation] on, columns slide on the compositor's own curve.
import { computed, watch } from "vue"
import { state, workspace } from "../state"
import { clampRadius, clampRing, scrollIntoView } from "./layout"
import { rgba, splitAlpha } from "../tokens/color"
import { tintedRing } from "../tokens/app-color"
import { placeWindows, subjectSide, useStrip } from "./strip"
import { cssEasing } from "./motion"
import { shadowCss, useTheme } from "./theme"
import Window from "./Window.vue"

const t = useTheme()

const { area, widths } = useStrip(t)

// Keep the focused column in view (scroll_into_view), in the shared scene
// state so compare mode's two desktops scroll together.
watch(
  [() => workspace.value.focused, widths, () => area.value.w],
  () => {
    const ws = workspace.value
    ws.view = scrollIntoView(ws.view, widths.value, t.value.desktop.layout.gap, ws.focused, area.value.w)
  },
  { immediate: true },
)

const windows = computed(() => placeWindows(workspace.value, area.value, widths.value, t.value.desktop.layout.gap, subjectSide(t.value)))

// The window an agent acts on while one is at work: the first window of the
// first column that is not focused, so focus and agent are told apart, or
// the only one.
const agentTarget = computed(() => (state.surfaces.agent ? ((windows.value.find((w) => !w.focused) ?? windows.value[0])?.key ?? null) : null))

// Its glow: the focused ring's shape in the agent's color, never weaker than
// AGENT_GLOW, also in a look whose rings do not glow (src/scoot/agent.blood).
const AGENT_GLOW = 0.6
const agentGlow = computed(() => {
  const th = t.value
  const c = th.comp
  const w = windows.value.find((w) => w.key === agentTarget.value)
  const { hex, alpha } = splitAlpha(c.agentColor)
  if (!w || alpha === 0 || clampRing(2, th.desktop.layout.gap) <= 0) return null
  return {
    key: `agent-glow-${w.key}`,
    style: {
      left: `${w.rect.x}px`,
      top: `${w.rect.y}px`,
      width: `${w.rect.w}px`,
      height: `${w.rect.h}px`,
      borderRadius: `${clampRadius(c.cornerRadius, w.rect.w, w.rect.h)}px`,
      boxShadow: `0 0 12px 1px ${rgba(hex, (alpha / 255) * Math.max(c.ringGlow, AGENT_GLOW) * 0.55)}`,
      transition: anim.value,
    },
  }
})

// The focused ring's glow (shape.ring-glow, appearance.focus_ring_glow;
// native: decorations/glow.rs): the window's rounded rect grown 1 px and
// blurred 12 px in the focused ring's color at 0.55 x the strength, under
// every window (drawn first) so it shows in the gaps and never over a
// neighbor. An outer box-shadow paints nothing inside its own box, as the
// compositor cuts the glow to the window. Keyed by window, so it snaps to
// the newly focused window as the ring does rather than sliding there.
// Native scales the premultiplied ring pixel, so a `#rrggbbaa` ring glows
// in its tinted RGB at its alpha times that, and one with alpha 0 not at all.
const glow = computed(() => {
  const th = t.value
  const c = th.comp
  const f = windows.value.find((w) => w.focused)
  if (!f || f.key === agentTarget.value || c.ringGlow <= 0 || clampRing(c.ringWidth, th.desktop.layout.gap) <= 0) return null
  const { hex, alpha } = splitAlpha(c.activeColor)
  if (alpha === 0) return null
  const color = tintedRing(hex, f.model.app, c.ringTint)
  return {
    key: `glow-${f.key}`,
    style: {
      left: `${f.rect.x}px`,
      top: `${f.rect.y}px`,
      width: `${f.rect.w}px`,
      height: `${f.rect.h}px`,
      borderRadius: `${clampRadius(c.cornerRadius, f.rect.w, f.rect.h)}px`,
      boxShadow: `0 0 12px 1px ${rgba(color, (alpha / 255) * c.ringGlow * 0.55)}`,
      transition: anim.value,
    },
  }
})

// The windows' shadow (effects.shadow, appearance.window_shadow; native:
// decorations/shadow.rs): the look's shared preset under every window. A
// tiled window's is drawn before the strip, so it shows in the gaps and never
// over a neighbor, as the compositor puts every tiled window's shadow under
// the strip; a floating window's directly under that window, over the strip
// and any floating window below it, as the compositor ends each floating
// window's own run with its shadow. An outer box-shadow
// paints nothing inside its own box, as the compositor cuts the shadow to
// the window. `glow` takes the focused ring's active color at its alpha
// (native scales the premultiplied ring pixel); `soft` and `deep` are black.
const shadows = computed(() => {
  const th = t.value
  const c = th.comp
  const style = th.r.effects.shadow
  if (!style || style === "none") return []
  const { hex, alpha } = splitAlpha(c.activeColor)
  if (style === "glow" && alpha === 0) return []
  const css = style === "glow" ? shadowCss(style, hex, alpha / 255) : shadowCss(style)
  return windows.value.map((w) => ({
    key: `shadow-${w.key}`,
    window: w.key,
    floating: w.floating,
    style: {
      left: `${w.rect.x}px`,
      top: `${w.rect.y}px`,
      width: `${w.rect.w}px`,
      height: `${w.rect.h}px`,
      borderRadius: `${clampRadius(c.cornerRadius, w.rect.w, w.rect.h)}px`,
      boxShadow: css,
      transition: anim.value,
    },
  }))
})

const tiled = computed(() => windows.value.filter((w) => !w.floating))
const floating = computed(() => windows.value.filter((w) => w.floating))
const tiledShadows = computed(() => shadows.value.filter((s) => !s.floating))
const floatingShadow = computed(() => new Map(shadows.value.filter((s) => s.floating).map((s) => [s.window, s])))

const anim = computed(() => {
  const a = t.value.desktop.animation
  if (!a.enabled || a.durationMs === 0) return "none"
  const ease = cssEasing(a.easing === "spring" ? "spring" : a.easing === "linear" ? "linear" : "ease-out")
  return `left ${a.durationMs}ms ${ease}, top ${a.durationMs}ms ${ease}, width ${a.durationMs}ms ${ease}, height ${a.durationMs}ms ${ease}`
})
</script>

<template>
  <div class="strip" data-surface="windows" :key="state.activeWorkspace">
    <div v-for="s in tiledShadows" :key="s.key" class="window-shadow" :style="s.style" />
    <div v-if="glow" :key="glow.key" class="ring-glow" :style="glow.style" />
    <div v-if="agentGlow" :key="agentGlow.key" class="ring-glow" :style="agentGlow.style" />
    <Window v-for="w in tiled" :key="w.key" :rect="w.rect" :model="w.model" :focused="w.focused" :agent="w.key === agentTarget" :transition="anim" />
    <template v-for="w in floating" :key="w.key">
      <div v-if="floatingShadow.get(w.key)" class="window-shadow" :style="floatingShadow.get(w.key)!.style" />
      <Window :rect="w.rect" :model="w.model" :focused="w.focused" :agent="w.key === agentTarget" :transition="anim" />
    </template>
  </div>
</template>

<style scoped>
.strip {
  position: absolute;
  inset: 0;
}
.ring-glow,
.window-shadow {
  position: absolute;
  pointer-events: none;
}
</style>
