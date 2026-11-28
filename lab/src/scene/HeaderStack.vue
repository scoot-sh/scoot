<script setup lang="ts">
// gap:notify-header-card: Hokum's header-first card (spec in
// src/tokens/notify.ts). Header row (20 px icon, app name, absolute time,
// close), 13/20 title over a muted body, optional 44 px image at the right,
// quiet buttons, a rounded progress bar, a 1 px fg@8% hairline (critical:
// 1 px urgent and a warning tile), one shadow layer, an OKLCH per-app
// accent, and an "N more · Clear all" pill. Every color is opaque, resolved
// over the card fill. Weight 550 needs gap:font-weights (else Bold); emoji
// need gap:color-emoji (else dropped).
import { computed } from "vue"
import { state, workspace } from "../state"
import { luminance, rgba } from "../tokens/color"
import { appAccent, cardColors, deepAccent, HEADER_CARD as C } from "../tokens/notify"
import { cssEasing } from "./motion"
import { cornerShape, useTheme } from "./theme"

const t = useTheme()

interface Card {
  id: string
  app: string
  title: string
  body?: string
  emoji?: string
  time: string
  urgency: "low" | "normal" | "critical"
  image?: boolean
  progress?: number
  actions?: string[]
}

// Three cards and the overflow pill: the stack stays a corner, not a column.
const CARDS: Card[] = [
  { id: "h1", app: "Screenshot", title: "Screenshot saved", body: "2026-11-28-210612.png in Pictures", time: "9:06 PM", urgency: "normal", image: true, actions: ["Open", "Copy path"] },
  { id: "h2", app: "foot", title: "cargo build", body: "Compiling <b>scootbar</b>, 212 of 336 crates", emoji: "☕", time: "9:05 PM", urgency: "low", progress: 63 },
  { id: "h4", app: "UPower", title: "Battery low", body: "10% remaining. Plug in soon, or the session suspends at 5%.", time: "9:01 PM", urgency: "critical" },
]

const CLOSE = "M6.4 5 5 6.4 10.6 12 5 17.6 6.4 19 12 13.4 17.6 19 19 17.6 13.4 12 19 6.4 17.6 5 12 10.6Z"
const WARN = "M12 2.5 1 21.5h22L12 2.5Zm-1.2 7h2.4v6h-2.4v-6Zm0 8h2.4v2.4h-2.4v-2.4Z"

const n = computed(() => t.value.notify)
// state.notifyCount cards; the rest fold into the overflow pill.
const shown = computed(() => CARDS.slice(0, Math.max(1, Math.min(CARDS.length, state.notifyCount))))
const hidden = computed(() => 3 + CARDS.length - shown.value.length)
const fill = computed(() => {
  const th = t.value
  return th.fx("surface-levels") && th.lab["surface-2"] ? th.lab["surface-2"] : n.value.colors.surface
})
const col = computed(() => cardColors(fill.value, n.value.colors.foreground, n.value.colors.dim))
const light = computed(() => luminance(fill.value) > 0.4)
const weight = computed(() => (t.value.fx("font-weights") ? 550 : 700))
const emoji = computed(() => t.value.fx("color-emoji") && !!t.value.lab["color-emoji"])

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
    width: `${C.width}px`,
    gap: `${C.spacing}px`,
    fontFamily: "var(--font-ui)",
    letterSpacing: "var(--tracking)",
    fontVariantNumeric: "var(--numeric)",
    "--fill": c.fill,
    "--fg": c.fg,
    "--muted": c.muted,
    "--faint": c.faint,
    "--hair": c.hairline,
    "--track": c.track,
    "--hover": rgba(c.fg, light.value ? 0.04 : 0.06),
    "--title-weight": String(weight.value),
    "--meta-weight": t.value.fx("font-weights") ? "550" : "400",
    "--r-icon": inner(C.iconRadius),
    "--r-btn": inner(C.button.radius),
    "--r-img": inner(C.imageRadius),
    "--r-pill": R.value === 0 ? "0px" : "999px",
  }
})

// The card follows the look's notification radius (20 on the flagships,
// square on a square look); nested radii never exceed it.
const R = computed(() => Math.min(C.radius, n.value.radius))
const inner = (r: number) => `${Math.min(r, R.value)}px`

function cardStyle(card: Card, i: number) {
  const th = t.value
  const shadows = [
    card.urgency === "critical" ? `0 0 0 1px ${n.value.colors.urgent}` : `0 0 0 1px ${col.value.hairline}`,
    `0 12px 32px ${rgba("#000000", light.value ? 0.14 : 0.4)}`,
  ]
  if (th.fx("top-highlight") && th.lab.highlight && !light.value) shadows.unshift(`inset 0 1px 0 0 ${rgba(col.value.fg, 0.06)}`)
  const s: Record<string, string> = {
    borderRadius: `${R.value}px`,
    padding: `${C.padding}px`,
    boxShadow: shadows.join(", "),
    ...cornerShape(th),
  }
  if (n.value.motion !== "none") {
    s.animation = `hcard-in ${C.enter.ms}ms ${cssEasing("spring", C.enter.bounce)} ${i * 50}ms both`
  }
  return s
}

function badge(card: Card) {
  if (card.urgency === "critical") return { background: n.value.colors.urgent }
  return { background: deepAccent(appAccent(card.app)) }
}

// gap:notify-origin: which column holds the sender's window (matched by
// app id over scoot's IPC in real scoot; by window app/title here).
const origin = computed(() => (t.value.fx("notify-origin") && t.value.lab["notify-origin"] ? workspace.value.columns : null))
function senderColumn(app: string): number {
  const cols = workspace.value.columns
  const a = app.toLowerCase()
  return cols.findIndex((c) => c.windows.some((w) => w.app.toLowerCase() === a || (a === "foot" && w.kind === "terminal")))
}

const thumb = computed(() => (t.value.wallpaperUrl ? `url("${t.value.wallpaperUrl}") 70% 60% / 600%` : t.value.r.palette.accent))
</script>

<template>
  <div class="hstack" :style="stackStyle" data-surface="notifications">
    <article v-for="(c, i) in shown" :key="c.id" class="hcard" :class="c.urgency" :style="cardStyle(c, i)">
      <header class="head">
        <span class="badge" :style="badge(c)">
          <svg v-if="c.urgency === 'critical'" viewBox="0 0 24 24" width="12" height="12" aria-hidden="true"><path :d="WARN" fill="#fff" fill-rule="evenodd" /></svg>
          <template v-else>{{ c.app[0]!.toUpperCase() }}</template>
        </span>
        <span class="app">{{ c.app }}</span>
        <svg v-if="origin && senderColumn(c.app) >= 0" class="origin" :width="origin.length * 6 - 2" height="10" :aria-label="`From column ${senderColumn(c.app) + 1}`">
          <rect v-for="(_, ci) in origin" :key="ci" :x="ci * 6" y="0" width="4" height="10" rx="1" :fill="ci === senderColumn(c.app) ? deepAccent(appAccent(c.app)) : col.track" />
        </svg>
        <span class="time">{{ c.time }}</span>
        <button type="button" class="close" aria-label="Dismiss">
          <svg viewBox="0 0 24 24" :width="C.closeGlyph" :height="C.closeGlyph" aria-hidden="true"><path :d="CLOSE" fill="currentColor" /></svg>
        </button>
      </header>
      <div class="content">
        <div class="text">
          <div class="title">{{ c.title }}</div>
          <!-- eslint-disable-next-line vue/no-v-html -- fixed sample markup -->
          <div v-if="c.body" class="body"><span v-html="c.body" /><template v-if="c.emoji && emoji">&nbsp;{{ c.emoji }}</template></div>
          <div v-if="c.progress !== undefined" class="progress"><i :style="{ width: `${c.progress}%` }" /></div>
        </div>
        <span v-if="c.image" class="image" :style="{ background: thumb }" />
      </div>
      <div v-if="c.actions" class="actions">
        <button v-for="(a, k) in c.actions" :key="a" type="button" class="btn" :class="{ primary: k === 0 }">{{ a }}</button>
      </div>
    </article>
    <div class="pill" :style="cornerShape(t)"><span class="more">{{ hidden }} more</span><span class="sep">·</span><span class="clear">Clear all</span></div>
  </div>
</template>

<style scoped>
.hstack {
  position: absolute;
  z-index: 35;
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  color: var(--fg);
}
.hcard {
  box-sizing: border-box;
  width: 100%;
  background: var(--fill);
  display: flex;
  flex-direction: column;
  gap: 8px;
}
.head {
  height: 20px;
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 11px;
  line-height: 16px;
}
.badge {
  width: 20px;
  height: 20px;
  flex: none;
  border-radius: var(--r-icon);
  display: grid;
  place-items: center;
  color: #fff;
  font-size: 11px;
  font-weight: 700;
  letter-spacing: 0;
}
.app {
  flex: 1;
  min-width: 0;
  color: var(--muted);
  font-weight: var(--meta-weight);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.time {
  color: var(--faint);
}
.origin {
  flex: none;
}
.close {
  all: unset;
  width: 22px;
  height: 22px;
  margin-right: -4px;
  display: grid;
  place-items: center;
  color: var(--faint);
  border-radius: var(--r-icon);
}
.close:hover {
  background: var(--hover);
}
.content {
  display: flex;
  gap: 10px;
  align-items: flex-start;
}
.text {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 2px;
  font-size: 13px;
  line-height: 20px;
}
.title {
  font-weight: var(--title-weight);
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}
.body {
  color: var(--muted);
  display: -webkit-box;
  -webkit-line-clamp: 6;
  -webkit-box-orient: vertical;
  overflow: hidden;
}
.body :deep(b) {
  color: var(--fg);
  font-weight: var(--title-weight);
}
.progress {
  margin-top: 6px;
  height: 6px;
  border-radius: 3px;
  background: var(--track);
  overflow: hidden;
}
.progress i {
  display: block;
  height: 100%;
  border-radius: 3px;
  background: var(--muted);
}
.image {
  width: 44px;
  height: 44px;
  flex: none;
  border-radius: var(--r-img);
}
.actions {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
}
.btn {
  all: unset;
  height: 26px;
  line-height: 26px;
  padding: 0 10px;
  border-radius: var(--r-btn);
  font-size: 12px;
  font-weight: var(--title-weight);
  color: var(--muted);
}
.btn.primary {
  background: var(--hair);
  color: var(--fg);
}
.btn:hover {
  background: var(--hover);
}
.pill {
  height: 28px;
  box-sizing: border-box;
  padding: 0 12px;
  border-radius: var(--r-pill);
  background: var(--fill);
  box-shadow: 0 0 0 1px var(--hair);
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 11px;
  line-height: 16px;
}
.more,
.sep {
  color: var(--muted);
}
</style>

<style>
@keyframes hcard-in {
  from {
    opacity: 0;
    transform: translateX(48px) scale(0.97);
  }
}
</style>
