<script setup lang="ts">
// The big clock and its date (brief §1.2). Inter Display Light on dark
// looks, a step heavier (400) on light ones where dark ink thins on paper;
// tracking −0.02 em; tabular digits, so it never jitters. The colon is
// `foreground` at 70 %, raised to the digits' middle. 24 h shows "14:07";
// 12 h shows "2:07" with no AM/PM in the hero (the date anchors the day).
// Minutes only: one wakeup a minute, never seconds.
//
// `kicker` (editorial): the date above in small caps, 13 px 600 +0.08 em,
// at full `foreground` (the brief's 80 % measured 3.8-4.2:1 on afterglow's
// solved scrim; the caps and tracking already set it apart). `above` and `below` (centered): the date over or under it at
// 14 % of the clock, weight 500. `inline` (outputs under 720 px): one line, "14:07 · Tue 1 Dec".
//
// The lab draws Inter Light (Inter Display is not bundled; its tighter
// display spacing is approximated by −0.03 em) and raises the colon with
// Inter's `case` feature; natively the colon is placed by hand
// (gap:auth-clock).
import { computed, onBeforeUnmount, onMounted, ref, watch } from "vue"
import { datePx, KICKER } from "../../tokens/auth"
import { useAuthTheme } from "./theme"

const props = withDefaults(
  defineProps<{
    /** A fixed moment (screenshots), or null for the live minute tick. */
    now?: Date | null
    hour12?: boolean
    /** The clock's px before the text scale (clockPx of the output's height). */
    size: number
    layout?: "kicker" | "above" | "below" | "inline"
    align?: "left" | "center" | "right"
    locale?: string
  }>(),
  { now: null, hour12: false, layout: "kicker", align: "left", locale: "en-US" },
)
const emit = defineEmits<{ box: [rect: { w: number; h: number }] }>()
const a = useAuthTheme()

const live = ref(new Date())
let tick: ReturnType<typeof setTimeout> | null = null
function arm() {
  if (tick) clearTimeout(tick)
  tick = null
  if (props.now) return
  live.value = new Date()
  // To the next minute boundary, a little after it.
  const wait = 60_000 - (live.value.getTime() % 60_000) + 50
  tick = setTimeout(arm, wait)
}
watch(() => props.now, arm, { immediate: true })
onBeforeUnmount(() => tick && clearTimeout(tick))

const at = computed(() => (props.now && !Number.isNaN(props.now.getTime()) ? props.now : live.value))
const parts = computed(() => {
  const d = at.value
  const h = d.getHours()
  const hh = props.hour12 ? String(h % 12 || 12) : String(h).padStart(2, "0")
  return { hh, mm: String(d.getMinutes()).padStart(2, "0") }
})
const date = computed(() => {
  const d = at.value
  try {
    if (props.layout === "inline") return new Intl.DateTimeFormat(props.locale, { weekday: "short", day: "numeric", month: "short" }).format(d)
    return new Intl.DateTimeFormat(props.locale, { weekday: "long", month: "long", day: "numeric" }).format(d)
  } catch {
    return d.toDateString()
  }
})

const px = computed(() => Math.round(props.size * a.value.k))
const clockStyle = computed(() => ({
  fontSize: `${px.value}px`,
  fontWeight: a.value.dark ? 300 : 400,
  fontFamily: a.value.display,
  color: a.value.fg,
}))
const kickerStyle = computed(() => ({
  fontSize: `${a.value.px(KICKER)}px`,
  color: a.value.fg,
  marginBottom: `${Math.round(px.value * 0.02)}px`,
}))
const dateStyle = computed(() => ({
  // Never under 12 px, however small the clock.
  fontSize: `${Math.max(12, Math.round(datePx(props.size) * a.value.k))}px`,
  color: a.value.fg,
  [props.layout === "above" ? "marginBottom" : "marginTop"]: `${Math.round(px.value * (props.layout === "above" ? 0.1 : 0.04))}px`,
}))

const time = ref<HTMLElement | null>(null)
let ro: ResizeObserver | null = null
onMounted(() => {
  if (typeof ResizeObserver === "undefined" || !time.value) return
  ro = new ResizeObserver(([e]) => e && emit("box", { w: e.contentRect.width, h: e.contentRect.height }))
  ro.observe(time.value)
})
onBeforeUnmount(() => ro?.disconnect())
</script>

<template>
  <div class="clock" :class="[layout, align]" role="timer" aria-live="off" :aria-label="`${parts.hh}:${parts.mm}, ${date}`">
    <div v-if="layout === 'above'" class="date" :style="dateStyle" data-ink :data-ink-color="a.fg">{{ date }}</div>
    <div v-if="layout === 'kicker'" class="kicker" :style="kickerStyle" data-ink :data-ink-color="a.fg" >{{ date }}</div>
    <div ref="time" class="time" :style="clockStyle" data-ink :data-ink-color="a.fg" data-ink-large>
      <span>{{ parts.hh }}</span><span class="colon">:</span><span>{{ parts.mm }}</span>
      <template v-if="layout === 'inline'"><span class="sep" :style="{ fontSize: '0.36em' }">&nbsp;·&nbsp;</span><span class="inline-date" :style="{ fontSize: '0.36em' }">{{ date }}</span></template>
    </div>
    <div v-if="layout === 'below'" class="date" :style="dateStyle" data-ink :data-ink-color="a.fg">{{ date }}</div>
  </div>
</template>

<style scoped>
.clock {
  display: flex;
  flex-direction: column;
}
.clock.left {
  align-items: flex-start;
}
.clock.center {
  align-items: center;
}
.clock.right {
  align-items: flex-end;
}
.kicker {
  font-weight: 600;
  letter-spacing: 0.08em;
  text-transform: uppercase;
  line-height: 1.2;
}
.time {
  line-height: 0.92;
  letter-spacing: -0.03em;
  font-variant-numeric: tabular-nums;
  font-feature-settings: "tnum" 1;
  white-space: nowrap;
  /* The glyphs' left bearing at display size: pull the 1 or 2 onto the column. */
  margin-left: -0.045em;
}
.colon {
  opacity: 0.7;
  /* The light weight's dots on every look: at display size a regular
     colon's dots outweigh the digits' strokes. */
  font-weight: 300;
  font-feature-settings: "tnum" 1, "case" 1;
  margin: 0 0.01em;
}
.sep,
.inline-date {
  font-weight: 500;
  letter-spacing: 0;
}
.date {
  font-weight: 500;
  line-height: 1.2;
}
</style>
