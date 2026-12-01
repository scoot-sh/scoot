<script setup lang="ts">
// The look picker (`scootlaunch --looks`, Super+Shift+P): the twin of
// crates/scootlaunch/src/looks/. A pane hanging from the top of the usable
// area, the desktop's gap in from each edge, over the frosted backdrop; a
// column per look, its wallpapers under it; the focus previewed live on the
// desktop behind. Opened with Alt+Shift+P in the lab, or lab.setPicker.
//
// Its colors are the launcher's (the active look's launch.toml): surface,
// foreground, dim, accent and radius, measured into the picker's inks
// (inks.ts), and the launcher's shadow.
import { computed } from "vue"
import { OUTPUTS, state } from "../../state"
import { contrastRatio, rgba } from "../../tokens/color"
import { GAP } from "../../tokens/surface"
import { shadowCss, useTheme } from "../theme"
import { geometry } from "./geometry"
import { HAIRLINE_ALPHA, LIFT_ALPHA, pickerInks } from "./inks"
import { clampIndex, filtered } from "./model"
import PickerColumns from "./PickerColumns.vue"

const t = useTheme()
const out = computed(() => OUTPUTS[state.output])
// The usable area: the output minus the bar's exclusive zone.
const zone = computed(() => {
  const b = t.value.bar
  const ex = state.surfaces.bar ? b.height + (b.edge === "top" ? b.margin[0] : b.margin[2]) : 0
  const top = state.surfaces.bar && b.edge === "top" ? ex : 0
  const bottom = state.surfaces.bar && b.edge === "bottom" ? ex : 0
  return { y: top, h: out.value.h - top - bottom }
})
const chrome = computed(() => {
  const c = t.value.launch.colors
  return { surface: c.surface, foreground: c.foreground, dim: c.dim, accent: c.accent, radius: Math.min(t.value.launch.radius, 24) }
})
const inks = computed(() => pickerInks(chrome.value))
const g = computed(() => {
  const list = filtered(state.picker.query)
  return geometry({
    paneWidth: out.value.w - 2 * GAP,
    aspect: [out.value.w, out.value.h],
    maxHeight: zone.value.h - 2 * GAP,
    shown: list.length,
    focus: clampIndex(state.picker.focus, list.length),
    wallpapers: list.length ? filtered("").length : 0,
    wall: state.picker.wallpaper,
  })
})
const pane = computed(() => ({ x: GAP, y: zone.value.y + GAP }))
const vars = computed(() => {
  const c = chrome.value
  const accentOn = contrastRatio(c.foreground, c.accent) >= contrastRatio(c.surface, c.accent) ? c.foreground : c.surface
  return {
    "--pk-fg": c.foreground,
    "--pk-quiet": inks.value.quiet,
    "--pk-accent": c.accent,
    "--pk-accent-on": accentOn,
    "--pk-surface": c.surface,
    "--pk-hair": rgba(c.foreground, HAIRLINE_ALPHA / 255),
    "--pk-lift": rgba(c.foreground, LIFT_ALPHA / 255),
    "--pk-field": inks.value.field,
    "--pk-sel": inks.value.sel,
    "--pk-r": `${c.radius}px`,
    "--pk-r-in": `${Math.max(6, c.radius - 8)}px`,
    "--pk-shadow": shadowCss(t.value.launch.shadow),
    // scootlaunch's `font-weight` (fonts.ui-weight), as on the launcher
    // panel: plain text draws at it, the bold labels at 700.
    "font-weight": String(t.value.launch.fontWeight),
  } as Record<string, string>
})
</script>

<template>
  <div class="picker" :style="vars" data-surface="picker" role="dialog" aria-label="Choose a look">
    <PickerColumns :g="g" :pane="pane" :tint="inks.tint" :rin="Math.max(6, chrome.radius - 8)" />
  </div>
</template>

<style scoped>
.picker {
  position: absolute;
  inset: 0;
  z-index: 42;
  font-family: var(--font-ui);
  color: var(--pk-fg);
  pointer-events: none;
}
.picker > :deep(*) {
  pointer-events: auto;
}
</style>
