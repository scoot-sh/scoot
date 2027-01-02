<script setup lang="ts">
// What scoot asks before a key ends the session (src/scoot/question.blood):
// a card the compositor draws itself, in the middle of every output and over
// everything but the lock screen. Its paper is appearance.background and its
// frame the focused window's: ring, glow, shadow and corners. It loads no
// fonts, so the words are strokes (tokens/strokes.ts).
import { computed } from "vue"
import { workspace } from "../state"
import { tintedRing } from "../tokens/app-color"
import { rgba, splitAlpha } from "../tokens/color"
import { QUESTION as Q, questionInks } from "../tokens/question"
import { strokesOf, strokesWidth } from "../tokens/strokes"
import { clampRadius, clampRing } from "./layout"
import { cornerShape, shadowCss, useTheme } from "./theme"

const t = useTheme()
const inks = computed(() => questionInks(splitAlpha(t.value.comp.background).hex))

const style = computed(() => {
  const th = t.value
  const c = th.comp
  // The ring that the window in focus has, in its app's tint.
  const column = workspace.value.columns[workspace.value.focused]
  const color = tintedRing(c.activeColor, column?.windows[column.focused]?.app ?? "", c.ringTint)
  const { hex, alpha } = splitAlpha(color)
  const ring = clampRing(c.ringWidth, th.desktop.layout.gap)
  const shadows: string[] = []
  if (alpha > 0 && ring > 0) {
    shadows.push(`0 0 0 ${ring}px ${color}`)
    if (c.ringGlow > 0) shadows.push(`0 0 12px 1px ${rgba(hex, (alpha / 255) * c.ringGlow * 0.55)}`)
  }
  const shadow = th.r.effects.shadow
  if (shadow && shadow !== "none" && !(shadow === "glow" && alpha === 0)) shadows.push(shadow === "glow" ? shadowCss(shadow, hex, alpha / 255) : shadowCss(shadow))
  return {
    width: `${Q.w}px`,
    height: `${Q.h}px`,
    left: `calc(50% - ${Q.w / 2}px)`,
    top: `calc(50% - ${Q.h / 2}px)`,
    borderRadius: `${clampRadius(c.cornerRadius, Q.w, Q.h)}px`,
    background: inks.value.paper,
    boxShadow: shadows.join(", ") || "none",
    ...cornerShape(th),
  }
})

const keys = (() => {
  let x: number = Q.pad
  return Q.keys.map(([name, does]) => {
    const w = strokesWidth(name) * Q.label.unit + 2 * Q.key.pad
    const key = { name, does, x, w, says: x + w + Q.key.after }
    x = key.says + strokesWidth(does) * Q.label.unit + Q.key.apart
    return key
  })
})()

const lines = computed(() => [
  { text: Q.title, x: Q.pad, type: Q.large, ink: inks.value.strong },
  { text: Q.warning, x: Q.pad, type: Q.small, ink: inks.value.soft },
  ...keys.flatMap((k) => [
    { text: k.name, x: k.x + Q.key.pad, type: Q.label, ink: inks.value.strong },
    { text: k.does, x: k.says, type: Q.label, ink: inks.value.soft },
  ]),
])
</script>

<template>
  <div class="quit" :style="style" data-surface="quit" role="img" :aria-label="`${Q.title} ${Q.warning}`">
    <svg :width="Q.w" :height="Q.h" :viewBox="`0 0 ${Q.w} ${Q.h}`" aria-hidden="true">
      <rect
        v-for="k in keys"
        :key="k.name"
        :x="k.x + 0.5"
        :y="Q.key.top + 0.5"
        :width="k.w - 1"
        :height="Q.key.h - 1"
        :rx="Q.key.radius - 0.5"
        :fill="inks.key"
        :stroke="inks.edge"
      />
      <g
        v-for="l in lines"
        :key="l.text"
        :transform="`translate(${l.x} ${l.type.line}) scale(${l.type.unit})`"
        fill="none"
        :stroke="l.ink"
        :stroke-width="l.type.pen / l.type.unit"
        stroke-linecap="round"
        stroke-linejoin="round"
      >
        <path v-for="(s, i) in strokesOf(l.text)" :key="i" :transform="`translate(${s.x} 0)`" :d="s.path" />
      </g>
    </svg>
  </div>
</template>

<style scoped>
.quit {
  position: absolute;
  z-index: 55;
}
svg {
  display: block;
}
</style>
