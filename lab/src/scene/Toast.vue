<script setup lang="ts">
// scoot's own brief confirmation (crates/scootnotify/src/toast.rs): one
// line on a corner, the same Wash fill, ring, radius and shadow as a
// notification card, but no tile, no header, no meta, no buttons and no
// history. The source colors a dot and a faint wash; a value toast adds a
// thin bar. It takes no input and never enters the center.
//
// The native surface slides in by moving its layer margin; the lab shows
// it where it rests. Fixed 14 em wide like the bar toast (the native
// layout grows to the text up to 420 px, ellipsizing past it).
import { computed } from "vue"
import { state } from "../state"
import { rgba } from "../tokens/color"
import { NATIVE_CARD as C, cardAccent, nativeColors } from "../tokens/notify"
import { surfaceStyle, useTheme } from "./theme"

const t = useTheme()
const n = computed(() => t.value.notify)
const toast = computed(() => state.toast)
const col = computed(() => nativeColors(n.value.colors.surface, n.value.colors.foreground, n.value.colors.dim))
const accent = computed(
  () => cardAccent(toast.value.source, n.value.colors.surface, n.value.colors.foreground)?.fill ?? n.value.colors.accent,
)
const em = computed(() => n.value.fontSize)
const line = computed(() => Math.ceil(em.value * 1.18 + 4))
const pad = C.pad
const dot = 10
const gap = 10
const margin = 12
const hasBar = computed(() => toast.value.value != null)
const width = computed(() => 14 * em.value)
const height = computed(() => 2 * pad + line.value + (hasBar.value ? 8 + 4 : 0))
const fillPct = computed(() => {
  const value = toast.value.value
  if (value == null) return 0
  return Math.min(100, Math.max(0, value))
})
const radius = computed(() => n.value.radius)
const style = computed(() => {
  const s: Record<string, string> = {
    ...surfaceStyle(t.value, {
      fill: n.value.colors.surface,
      stops: n.value.fillStops,
      opacity: n.value.opacity,
      shadow: n.value.shadow,
      glowTint: col.value.hairline,
      border: { width: C.ring, color: col.value.hairline, keep: true },
      surface: "notifications",
    }),
    width: `${width.value}px`,
    height: `${height.value}px`,
    borderRadius: `${radius.value}px`,
    // Native draws the toast flat (no frosted backdrop), whatever the look's
    // cards do.
    backdropFilter: "none",
    webkitBackdropFilter: "none",
  }
  // The corner, the stack's margin in. A bar reserves its edge, and a
  // layer surface anchors to the free area, so the toast sits below a top
  // bar (above a bottom one) exactly as scootnotify's stack does.
  const bar = t.value.bar
  const barRoom = state.surfaces.bar && bar.edge === "top" ? bar.height + bar.margin[0] : 0
  const bottomRoom = state.surfaces.bar && bar.edge === "bottom" ? bar.height + bar.margin[0] : 0
  if (toast.value.position.startsWith("top")) s.top = `${barRoom + margin}px`
  else s.bottom = `${bottomRoom + margin}px`
  if (toast.value.position.endsWith("right")) s.right = `${margin}px`
  else s.left = `${margin}px`
  return s
})
</script>

<template>
  <div class="toast" :style="style" data-surface="toast" role="status" :aria-label="toast.message">
    <div
      v-if="n.appAccent"
      class="wash"
      :style="{ background: `linear-gradient(90deg, ${rgba(accent, C.wash / 255)}, transparent ${C.washReach}%)` }"
    />
    <div class="row">
      <div class="dot" :style="{ width: `${dot}px`, height: `${dot}px`, background: accent }" />
      <div class="line" :style="{ color: col.fg, fontWeight: String(n.titleWeight) }">{{ toast.message }}</div>
    </div>
    <div v-if="hasBar" class="bar" :style="{ background: col.faint }">
      <div class="fill" :style="{ width: `${fillPct}%`, background: toast.muted ? col.faint : accent }" />
    </div>
  </div>
</template>

<style scoped>
.toast {
  position: absolute;
  z-index: 46;
  box-sizing: border-box;
  overflow: hidden;
  padding: v-bind("`${pad}px`");
  display: flex;
  flex-direction: column;
  gap: v-bind("`${hasBar ? 8 : 0}px`");
  font-size: v-bind("`${em}px`");
}
.wash {
  position: absolute;
  inset: 0;
  pointer-events: none;
}
.row {
  position: relative;
  display: flex;
  align-items: center;
  gap: v-bind("`${gap}px`");
  height: v-bind("`${line}px`");
}
.dot {
  flex: none;
  border-radius: 50%;
}
.line {
  min-width: 0;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  line-height: v-bind("`${line}px`");
}
.bar {
  position: relative;
  height: 4px;
  border-radius: 2px;
  overflow: hidden;
}
.fill {
  position: absolute;
  inset: 0 auto 0 0;
  border-radius: 2px;
}
</style>
