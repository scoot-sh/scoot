<script setup lang="ts">
// The volume/brightness toast: a short, input-transparent popup that
// emerges from the module it is about (crates/scootbar/src/daemon/popup/
// toast.rs). Native draws the module's value as a popup surface: the
// bar's fill at its opacity, `popup-radius`, the 1 px `dim` frame, a
// 1.9 em text row and the same slider row a module's popup uses, sliding
// 12 px out of the module's edge on the bar's motion and back at the
// deadline. With the module not placed it enters from the bar's right
// end; with no bar the profile falls back to wob, which this lab does
// not mock.
import { computed, nextTick, onMounted, ref, watch } from "vue"
import { OUTPUTS, state } from "../state"
import { surfaceStyle, useTheme } from "./theme"
import { cssEasing } from "./motion"

const t = useTheme()
const muted = computed(() => state.osdValue === 0)
// The popup paint's slider is the theme's accent and its knob the
// foreground; a muted or over-amplified value is said in the line, never
// by a color alone (the bar's own `muted` class does not reach a popup).
const barColor = computed(() => t.value.bar.colors.accent)

const em = computed(() => t.value.bar.fontSize)
const pad = computed(() => t.value.bar.padding)
const rowH = computed(() => Math.round(em.value * 1.9))
const width = computed(() => 14 * em.value)
const view = computed(() => OUTPUTS[state.output])
const text = computed(() => `Volume  ${state.osdValue}%${muted.value ? "  (muted)" : ""}`)

// The module's own rect, measured on the bar in this output. `volume`
// is the default source; a bar without it (the absent-module fallback)
// lands on the bar's right end, exactly as native anchors the usual
// corner. Re-measured whenever the bar, the layout or the look moves.
const root = ref<HTMLElement | null>(null)
const at = ref<{ left: number; top: number } | null>(null)
function measure() {
  const el = root.value
  const output = el?.parentElement
  const bar = output?.querySelector<HTMLElement>('[data-surface="bar"]')
  if (!el || !output || !bar) return
  const oRect = output.getBoundingClientRect()
  const scale = oRect.width / output.offsetWidth || 1
  const module =
    output.querySelector<HTMLElement>('[data-module="volume"]') ??
    output.querySelector<HTMLElement>('[data-module="brightness"]')
  const bRect = bar.getBoundingClientRect()
  const center = module
    ? (module.getBoundingClientRect().left + module.getBoundingClientRect().width / 2 - oRect.left) / scale
    : (bRect.right - oRect.left) / scale - 24
  const left = Math.max(4, Math.min(view.value.w - width.value - 4, Math.round(center - width.value / 2)))
  const top = Math.round((bRect.bottom - oRect.top) / scale)
  at.value = { left, top }
}
function remeasure() {
  nextTick(() => {
    measure()
    if (typeof requestAnimationFrame !== "undefined") requestAnimationFrame(measure)
  })
}
onMounted(remeasure)
watch(() => [state.output, state.barLayout, t.value, state.osdValue], remeasure, { deep: true, immediate: true })

// The entrance: 12 px toward the bar, on the bar's motion curve.
const motion = computed(() => {
  const b = t.value.bar
  return b.motion === "none" ? null : { duration: b.motionMs, easing: cssEasing("spring", b.bounce) }
})
const shown = ref(false)
onMounted(() => requestAnimationFrame(() => (shown.value = true)))

const style = computed(() => {
  const b = t.value.bar
  const s: Record<string, string> = {
    left: `${at.value?.left ?? 0}px`,
    top: `${at.value?.top ?? 0}px`,
    width: `${width.value}px`,
    height: `${2 * rowH.value + pad.value + 2}px`,
    fontSize: `${em.value}px`,
    fontWeight: String(b.fontWeight),
    color: b.colors.foreground,
    borderRadius: `${b.popupRadius}px`,
    "--row": `${rowH.value}px`,
    "--padx": `${pad.value}px`,
    "--rail": b.colors.dim,
    "--fill": b.colors.foreground,
    ...surfaceStyle(t.value, {
      fill: b.colors.background,
      stops: b.fillStops,
      opacity: b.opacity,
      shadow: b.shadow,
      glowTint: b.colors.accent,
      border: { width: 1, color: b.colors.dim },
      surface: "popups",
    }),
  }
  if (motion.value) {
    s.transition = `transform ${motion.value.duration}ms ${motion.value.easing}`
    s.transform = shown.value ? "translateY(0)" : "translateY(-12px)"
  }
  return s
})
</script>

<template>
  <div ref="root" class="toast" :style="style" data-surface="osd" role="meter" :aria-valuenow="state.osdValue" aria-label="Volume">
    <div class="row text">{{ text }}</div>
    <div class="row slider">
      <div class="track">
        <div class="fill" :style="{ width: `${Math.min(100, Math.max(0, state.osdValue))}%`, background: barColor }" />
        <div class="knob" :style="{ left: `${Math.min(100, Math.max(0, state.osdValue))}%` }" />
      </div>
    </div>
  </div>
</template>

<style scoped>
.toast {
  position: absolute;
  box-sizing: border-box;
  z-index: 45;
  overflow: hidden;
  will-change: transform;
}
.row {
  height: var(--row);
  display: flex;
  align-items: center;
  padding: 0 var(--padx);
}
.text {
  white-space: nowrap;
}
.track {
  position: relative;
  width: 100%;
  height: calc(var(--row) / 2);
  background: var(--rail);
  border-radius: 999px;
}
.fill {
  position: absolute;
  inset: 0 auto 0 0;
  border-radius: 999px;
}
.knob {
  position: absolute;
  top: 50%;
  width: calc(var(--row) * 0.6);
  height: calc(var(--row) * 0.6);
  translate: -50% -50%;
  border-radius: 50%;
  background: var(--fill);
}
</style>
