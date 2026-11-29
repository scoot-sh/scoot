<script setup lang="ts">
// scootnotify (crates/scootnotify/src/view/layout.rs, render.rs): one
// overlay surface in the corner, below the bar, margin 12; cards newest
// first, 10 apart, and under a stack of two or more a "N more · Clear all"
// pill on the anchored side. A card (NATIVE_CARD in tokens/notify.ts): a
// 1 px ring in the ladder's hairline (critical: urgent), a header row (a
// 20 px app tile in the app's OKLCH accent, the app name, the absolute time,
// a close glyph), a hairline rule, the summary in bold over the body, a
// rounded progress bar, then quiet buttons (the first filled with the app
// accent at the ladder's selected step, the rest unfilled).
//
// Aspirational (gap:notify-header-card, lab.notify-card = "header") adds
// what scootnotify does not draw yet: a 550 title (gap:font-weights), a
// 44 px image at the right, a lit top edge and a second shadow layer, and
// color emoji (gap:color-emoji).
import { computed } from "vue"
import { OUTPUTS, state } from "../state"
import { contrastRatio, luminance, mix, rgba } from "../tokens/color"
import { cardAccent, NATIVE_CARD as C, nativeColors, primaryFill } from "../tokens/notify"
import { cssEasing } from "./motion"
import { cornerShape, surfaceStyle, useTheme } from "./theme"

const t = useTheme()
const aspire = computed(() => t.value.fx("notify-header-card") && t.value.lab["notify-card"] === "header")

interface Card {
  id: string
  app: string
  summary: string
  body?: string
  emoji?: string
  time: string
  urgency: "low" | "normal" | "critical"
  image?: boolean
  progress?: number
  actions?: string[]
}

// The same three cards the native screenshots send (dev/design/scootnotify.md).
const CARDS: Card[] = [
  { id: "n1", app: "Screenshot", summary: "Screenshot saved", body: "2026-11-28-210612.png in Pictures", time: "21:06", urgency: "normal", image: true, actions: ["Open", "Copy path"] },
  { id: "n2", app: "foot", summary: "cargo build", body: "Compiling <b>scootbar</b>, 212 of 336 crates", emoji: "☕", time: "21:05", urgency: "low", progress: 63 },
  { id: "n3", app: "UPower", summary: "Battery low", body: "10% remaining. Plug in soon, or the session suspends at 5%.", time: "21:01", urgency: "critical" },
]

const CLOSE = "M5 5 19 19M19 5 5 19"

const n = computed(() => t.value.notify)
// state.notifyCount cards; the rest fold into the overflow pill.
const shown = computed(() => CARDS.slice(0, Math.max(1, Math.min(CARDS.length, state.notifyCount))))
const hidden = computed(() => 2 + CARDS.length - shown.value.length)
const lineH = computed(() => Math.ceil(n.value.fontSize * 1.18 + 4))
const meta = computed(() => n.value.fontSize * C.metaScale)
const col = computed(() => nativeColors(n.value.colors.surface, n.value.colors.foreground, n.value.colors.dim))
const R = computed(() => (n.value.shape === "pill" ? 36 : n.value.radius))
const inner = (r: number) => `${Math.min(r, R.value)}px`
const light = computed(() => luminance(n.value.colors.surface) > 0.4)
const weight = computed(() => (aspire.value && t.value.fx("font-weights") ? 550 : 700))
const emoji = computed(() => aspire.value && t.value.fx("color-emoji") && !!t.value.lab["color-emoji"])

function accent(c: Card) {
  const nn = n.value
  if (c.urgency === "critical") {
    const fill = nn.colors.urgent
    return { fill, ink: contrastRatio(nn.colors.foreground, fill) >= contrastRatio(nn.colors.surface, fill) ? nn.colors.foreground : nn.colors.surface }
  }
  const own = nn.appAccent ? cardAccent(c.app, nn.colors.surface, nn.colors.foreground) : null
  if (own) return own
  // card.app-accent off: the look's accent, and the better of foreground and
  // the card surface on it (Accent::on, look/style.rs), as the native card.
  const fill = nn.colors.accent
  return { fill, ink: contrastRatio(nn.colors.foreground, fill) >= contrastRatio(nn.colors.surface, fill) ? nn.colors.foreground : nn.colors.surface }
}

const top = computed(() => {
  const b = t.value.bar
  const bar = state.surfaces.bar && b.edge === "top" ? b.height + b.margin[0] : 0
  return bar + t.value.desktop.notify.marginPx
})

const stackStyle = computed(() => {
  const c = col.value
  return {
    top: `${top.value}px`,
    right: `${t.value.desktop.notify.marginPx}px`,
    width: `${t.value.desktop.notify.widthPx}px`,
    gap: `${C.gap}px`,
    fontSize: `${n.value.fontSize}px`,
    lineHeight: `${lineH.value}px`,
    fontFamily: "var(--font-ui)",
    color: c.fg,
    "--meta": `${meta.value}px`,
    "--body": c.body,
    "--faint": c.faint,
    "--hair": c.hairline,
    "--hover": c.hover,
    "--title-weight": String(weight.value),
    "--r-tile": inner(C.tileRadius),
    "--r-btn": inner(C.button.radius),
  }
})

function cardStyle(c: Card, i: number) {
  const nn = n.value
  const ring = c.urgency === "critical" ? nn.colors.urgent : col.value.hairline
  const s: Record<string, string> = {
    borderRadius: `${R.value}px`,
    padding: `${C.pad}px`,
    "--accent-fill": accent(c).fill,
    "--accent-ink": accent(c).ink,
    "--primary": primaryFill(nn.colors.surface, accent(c).fill),
    "--primary-hover": primaryFill(nn.colors.surface, accent(c).fill, true),
    ...surfaceStyle(t.value, {
      fill: nn.colors.surface,
      stops: nn.fillStops,
      opacity: nn.opacity,
      shadow: nn.shadow,
      glowTint: ring,
      border: { width: C.ring, color: ring, keep: true },
      surface: "notifications",
    }),
    ...cornerShape(t.value),
  }
  if (aspire.value) {
    const extra = [`0 12px 32px ${rgba("#000000", light.value ? 0.14 : 0.4)}`]
    if (!light.value) extra.unshift(`inset 0 1px 0 0 ${rgba("#ffffff", 0.06)}`)
    s.boxShadow = [s.boxShadow, ...extra].filter((x) => x && x !== "none").join(", ")
  }
  if (nn.motion !== "none") {
    s.animation = `card-${nn.enter} ${nn.motionMs}ms ${cssEasing(nn.motion === "spring" ? "spring" : "ease-out", nn.bounce)} ${i * 60}ms both`
  }
  return s
}

// Look::progress_track: dim, unless the accent sits under 3:1 on it.
const track = computed(() => {
  const k = n.value.colors
  return contrastRatio(k.accent, k.dim) >= 3 ? k.dim : mix(k.surface, k.foreground, 32)
})
const thumb = computed(() => (t.value.wallpaperUrl ? `url("${t.value.wallpaperUrl}") 70% 60% / 600%` : t.value.r.palette.accent))
const pillStyle = computed(() => ({
  ...surfaceStyle(t.value, { fill: n.value.colors.surface, stops: n.value.fillStops, opacity: n.value.opacity, shadow: "none", glowTint: col.value.hairline, border: { width: C.ring, color: col.value.hairline, keep: true }, surface: "notifications", capsule: true }),
  height: `${C.pill.height}px`,
  padding: `0 ${C.pill.padX}px`,
  borderRadius: `${C.pill.height / 2}px`,
}))
defineExpose({ OUTPUTS })
</script>

<template>
  <div class="stack" :style="stackStyle" data-surface="notifications">
    <article v-for="(c, i) in shown" :key="c.id" class="card" :class="[c.urgency, `mark-${n.mark}`]" :style="cardStyle(c, i)">
      <i v-if="n.mark === 'stripe'" class="stripe" />
      <header class="head">
        <span class="tile">{{ c.urgency === "critical" ? "!" : c.app[0]!.toUpperCase() }}</span>
        <i v-if="n.mark === 'dot'" class="dot" />
        <span class="app">{{ c.app }}</span>
        <span class="time">{{ c.time }}</span>
        <button type="button" class="close" aria-label="Dismiss">
          <svg viewBox="0 0 24 24" :width="C.closeGlyph" :height="C.closeGlyph" aria-hidden="true"><path :d="CLOSE" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" fill="none" /></svg>
        </button>
      </header>
      <i class="rule" />
      <div class="content">
        <div class="text">
          <div class="summary">{{ c.summary }}</div>
          <!-- eslint-disable-next-line vue/no-v-html -- fixed sample markup -->
          <div v-if="c.body" class="body"><span v-html="c.body" /><template v-if="c.emoji && emoji">&nbsp;{{ c.emoji }}</template></div>
        </div>
        <span v-if="c.image && aspire" class="image" :style="{ background: thumb }" />
      </div>
      <div v-if="c.progress !== undefined" class="progress" :style="{ background: track }"><i :style="{ width: `${c.progress}%`, background: n.colors.accent }" /></div>
      <div v-if="c.actions" class="actions">
        <button v-for="(a, k) in c.actions" :key="a" type="button" class="btn" :class="{ primary: k === 0 }">{{ a }}</button>
      </div>
    </article>
    <div v-if="shown.length + hidden >= 2" class="pill" :style="pillStyle"><span v-if="hidden" class="more">{{ hidden }} more</span><span v-if="hidden" class="more">·</span><span class="clear">Clear all</span></div>
  </div>
</template>

<style scoped>
.stack {
  position: absolute;
  z-index: 35;
  display: flex;
  flex-direction: column;
  align-items: flex-end;
}
.card {
  position: relative;
  box-sizing: border-box;
  width: 100%;
  display: flex;
  flex-direction: column;
  overflow: hidden;
}
.stripe {
  position: absolute;
  left: 0;
  top: 0;
  bottom: 0;
  width: 3px;
  background: var(--accent-fill);
}
.head {
  height: 20px;
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: var(--meta);
  line-height: 20px;
}
.tile {
  width: 20px;
  height: 20px;
  flex: none;
  border-radius: var(--r-tile);
  display: grid;
  place-items: center;
  background: var(--accent-fill);
  color: var(--accent-ink);
  font-weight: 700;
}
.dot {
  width: 8px;
  height: 8px;
  margin-right: -2px;
  border-radius: 50%;
  background: var(--accent-fill);
}
.app {
  flex: 1;
  min-width: 0;
  color: var(--body);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.time {
  color: var(--faint);
  font-variant-numeric: tabular-nums;
}
.close {
  all: unset;
  width: 22px;
  height: 22px;
  margin-right: -4px;
  display: grid;
  place-items: center;
  color: var(--faint);
  border-radius: var(--r-tile);
}
.close:hover {
  background: var(--hover);
  color: inherit;
}
.rule {
  display: block;
  height: 1px;
  margin: 6px 0 8px;
  background: var(--hair);
}
.content {
  display: flex;
  gap: 10px;
  align-items: flex-start;
}
.text {
  flex: 1;
  min-width: 0;
}
.summary {
  font-weight: var(--title-weight);
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}
.body {
  color: var(--body);
  display: -webkit-box;
  -webkit-line-clamp: 5;
  -webkit-box-orient: vertical;
  overflow: hidden;
}
.body :deep(b) {
  font-weight: 700;
}
.image {
  width: 44px;
  height: 44px;
  flex: none;
  border-radius: 8px;
}
.progress {
  margin-top: 6px;
  height: 6px;
  border-radius: 3px;
  overflow: hidden;
}
.progress i {
  display: block;
  height: 100%;
  border-radius: 3px;
}
.actions {
  margin-top: 10px;
  display: flex;
  gap: 6px;
}
.btn {
  all: unset;
  height: 26px;
  line-height: 26px;
  padding: 0 12px;
  border-radius: var(--r-btn);
  font-size: calc(var(--meta) * 12 / 11);
}
.btn.primary {
  background: var(--primary);
}
.btn:hover {
  background: var(--hover);
}
.btn.primary:hover {
  background: var(--primary-hover);
}
.pill {
  box-sizing: border-box;
  display: flex;
  align-items: center;
  gap: 5px;
  font-size: var(--meta);
}
.more {
  color: var(--faint);
}
</style>

<style>
@keyframes card-slide {
  from {
    transform: translateX(40px);
    opacity: 0;
  }
}
@keyframes card-fade {
  from {
    opacity: 0;
  }
}
@keyframes card-scale {
  from {
    transform: scale(0.88);
    opacity: 0;
  }
}
@keyframes card-drop {
  from {
    transform: translateY(-24px);
    opacity: 0;
  }
}
</style>
