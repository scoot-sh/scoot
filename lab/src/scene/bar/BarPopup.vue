<script setup lang="ts">
// scootbar popups (crates/scootui/src/popup/*): an xdg_popup centred under
// its module, touching the bar. Rows are 1.9 em, at least 13 em wide, the
// frame 1 px of `dim`, the inside the bar background at the bar's opacity,
// padding = the bar's padding with half a padding above the first and below
// the last row. Hovered button row = `dim` fill; selected button text =
// accent. Slider: `dim` rail, accent fill, `fg` knob ⌀ 3/5 row. Entrance:
// slides 12 px from the bar on the bar's motion curve; no exit animation.
// Tooltips: rows 1.4 em, no shadow, opaque.
import { computed, nextTick, onMounted, ref, watch } from "vue"
import { Listbox, ListboxItem } from "@ui-sdk/vue/listbox"
import { Slider, SliderControl, SliderIndicator, SliderThumb, SliderTrack } from "@ui-sdk/vue/slider"
import { applyPreset, state, type PopupKind } from "../../state"
import { PRESETS } from "../../tokens/presets"
import { rgba } from "../../tokens/color"
import { OUTPUTS } from "../../state"
import { surfaceStyle, useTheme } from "../theme"

const props = defineProps<{ kind: PopupKind; anchor: { x: number; edgeY: number }; entrance: { duration: number; easing: string } | null }>()
const t = useTheme()

const em = computed(() => t.value.bar.fontSize)
const tooltip = computed(() => props.kind === "tooltip")
const rowH = computed(() => Math.round(em.value * (tooltip.value ? 1.4 : 1.9)))
const pad = computed(() => t.value.bar.padding)

const armed = ref<string | null>("reboot")
const network = [
  { value: "home", label: "▂▄▆█  HomeNet" },
  { value: "cafe", label: "▂▄▆_  Café Lumen" },
  { value: "neighbor", label: "▂▄__  NETGEAR-5G" },
  { value: "guest", label: "▂___  guest" },
]
const power = computed(() => [
  { value: "lock", label: "Lock" },
  { value: "logout", label: armed.value === "logout" ? "Log out? Click again" : "Log out" },
  { value: "suspend", label: armed.value === "suspend" ? "Suspend? Click again" : "Suspend" },
  { value: "reboot", label: armed.value === "reboot" ? "Restart? Click again" : "Restart" },
  { value: "poweroff", label: armed.value === "poweroff" ? "Shut down? Click again" : "Shut down" },
])
const looks = computed(() => PRESETS.map((p) => ({ value: p.name, label: `${p.name === t.value.r.name ? "● " : "  "}${p.name}` })))
const tray = [
  { value: "show", label: "[x] Show notifications" },
  { value: "sync", label: "( ) Pause syncing" },
  { value: "open", label: "Open window" },
  { value: "prefs", label: "Preferences…" },
  { value: "quit", label: "Quit" },
]

const rows = computed(() => {
  switch (props.kind) {
    case "network":
      return network
    case "power":
      return power.value
    case "looks":
      return looks.value
    case "tray":
      return tray
    default:
      return []
  }
})
const selected = ref<string | null>(null)
const listValue = computed({
  get: () => (props.kind === "looks" ? t.value.r.name : props.kind === "network" ? "home" : selected.value),
  set: (v: string | null) => {
    if (v === null) return
    if (props.kind === "looks") applyPreset(v)
    else if (props.kind === "power") armed.value = armed.value === v ? null : v === "lock" ? null : v
    else selected.value = v
  },
})

// The popup is as wide as its longest label plus padding (at least 13 em,
// labels capped at 40 em): let the browser measure, then centre it.
const el = ref<HTMLElement | null>(null)
const measured = ref(0)
const measure = () => nextTick(() => (measured.value = el.value?.offsetWidth ?? 0))
onMounted(measure)
watch(() => [props.kind, rows.value, em.value, pad.value], measure)
const width = computed(() => measured.value || 13 * em.value)
const count = computed(() => (props.kind === "volume" ? 3 : props.kind === "tooltip" ? 1 : rows.value.length))
const height = computed(() => count.value * rowH.value + pad.value + 2)

const style = computed(() => {
  const b = t.value.bar
  const out = OUTPUTS[state.output]
  const x = Math.max(4, Math.min(out.w - width.value - 4, Math.round(props.anchor.x - width.value / 2)))
  const top = b.edge === "top"
  const s: Record<string, string> = {
    left: `${x}px`,
    minWidth: tooltip.value ? "0" : `${13 * em.value}px`,
    maxWidth: `${40 * em.value + 2 * pad.value + 2}px`,
    height: `${height.value}px`,
    fontSize: `${em.value}px`,
    // Popups, menus and tooltips draw with the bar's own text (scootbar's
    // one Text), so at its weight (`bar.font-weight`, fonts.ui-weight).
    fontWeight: String(b.fontWeight),
    color: b.colors.foreground,
    borderRadius: `${tooltip.value ? Math.min(b.popupRadius, 6) : b.popupRadius}px`,
    padding: `${pad.value / 2}px 0`,
    "--padx": `${pad.value}px`,
    "--row": `${rowH.value}px`,
    "--hover": b.colors.dim,
    "--sel": b.colors.accent,
    "--fg": b.colors.foreground,
    ...(tooltip.value
      ? { background: b.colors.background, border: `1px solid ${b.colors.dim}` }
      : surfaceStyle(t.value, {
          fill: b.colors.background,
          stops: b.fillStops,
          opacity: b.opacity,
          shadow: b.shadow,
          glowTint: b.colors.accent,
          border: { width: 1, color: b.colors.dim },
          surface: "popups",
        })),
  }
  if (top) s.top = `${props.anchor.edgeY}px`
  else s.bottom = `${out.h - props.anchor.edgeY}px`
  if (props.entrance && !tooltip.value) {
    s.animation = `popup-in-${top ? "down" : "up"} ${props.entrance.duration}ms ${props.entrance.easing} both`
  }
  return s
})

const knob = computed(() => Math.round((rowH.value * 3) / 5))
const volume = computed({ get: () => state.osdValue, set: (v: number) => (state.osdValue = Math.round(v)) })
const railBg = computed(() => rgba(t.value.bar.colors.dim, 1))
</script>

<template>
  <div ref="el" class="popup" :class="{ tooltip }" :style="style" data-surface="popups" :data-popup="kind">
    <template v-if="kind === 'volume'">
      <div class="row text">Built-in Audio · {{ state.osdValue }}%</div>
      <div class="row">
        <Slider v-model="volume" :min="0" :max="100" :step="5" class="slider" :style="{ '--knob': `${knob}px`, '--rail': `${Math.max(2, Math.round(knob / 3))}px`, '--rail-bg': railBg }">
          <SliderControl class="control">
            <SliderTrack class="track">
              <SliderIndicator class="fill" />
              <SliderThumb aria-label="Volume" class="knob" />
            </SliderTrack>
          </SliderControl>
        </Slider>
      </div>
      <button type="button" class="row button">Mute</button>
    </template>
    <div v-else-if="tooltip" class="row text">Discharging 80%</div>
    <Listbox v-else v-model="listValue" :aria-label="`${kind} menu`" class="list" virtual-focus>
      <ListboxItem v-for="r in rows" :key="r.value" :value="r.value" class="row button item">{{ r.label }}</ListboxItem>
    </Listbox>
  </div>
</template>

<style scoped>
.popup {
  position: absolute;
  z-index: 50;
  box-sizing: border-box;
  font-family: var(--font-ui);
  white-space: pre;
  line-height: 1;
  width: max-content;
}
.row {
  all: unset;
  box-sizing: border-box;
  display: flex;
  align-items: center;
  height: var(--row);
  width: 100%;
  overflow: hidden;
  text-overflow: ellipsis;
}
.list {
  outline: none;
}
.row {
  padding-inline: var(--padx);
}
.item,
.button {
  transition: background var(--transition);
}
.item[data-highlighted],
.button:hover {
  background: var(--hover);
}
.item[data-selected] {
  color: var(--sel);
}
.slider {
  width: 100%;
}
.control {
  height: var(--knob);
  display: flex;
  align-items: center;
}
.track {
  position: relative;
  width: 100%;
  height: var(--rail);
  border-radius: 999px;
  background: var(--rail-bg);
}
.fill {
  position: absolute;
  height: 100%;
  border-radius: 999px;
  background: var(--sel);
}
.knob {
  position: absolute;
  top: 50%;
  width: var(--knob);
  height: var(--knob);
  border-radius: 50%;
  background: var(--fg);
  translate: -50% -50%;
  outline: none;
}
/* Lab chrome (LAB_APPROXIMATIONS keyboard-focus): a ring in the fill's
   accent while the knob has keyboard focus (its input is hidden inside). */
.knob:has(:focus-visible) {
  outline: 2px solid var(--sel);
  outline-offset: 1px;
}
</style>

<style>
@keyframes popup-in-down {
  from {
    transform: translateY(-12px);
  }
}
@keyframes popup-in-up {
  from {
    transform: translateY(12px);
  }
}
</style>
