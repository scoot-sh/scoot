<script setup lang="ts">
// scootnotify (crates/scootnotify/src/view/layout.rs): one overlay surface
// in the top-right corner, below the bar's exclusive zone, margin 12; cards
// newest first, 8 apart, then a "+N more" pill. A card: border 2 (normal
// `focus`, low `border`, critical `urgent`), content inset border + 10, a
// 48x48 icon slot, summary bold (≤2 lines) → `app · age` in dim → body
// (≤5 lines) → a 6 px square progress bar → up to 4 square-outlined action
// buttons sharing the width. Marks: stripe, dot, badge; shape rounded or
// pill; app-accent hashes the app name to a hue.
import { computed } from "vue"
import { OUTPUTS, state } from "../state"
import { contrastRatio, oklchToHex, rgba } from "../tokens/color"
import { cssEasing } from "./motion"
import { shadowCss, surfaceStyle, useTheme } from "./theme"
import { innerRadius } from "../tokens/lab-ext"
import HeaderStack from "./HeaderStack.vue"

const t = useTheme()
const header = computed(() => t.value.fx("notify-header-card") && t.value.lab["notify-card"] === "header")

interface Card {
  id: string
  app: string
  summary: string
  body?: string
  age: string
  urgency: "low" | "normal" | "critical"
  icon?: "thumb" | "letter"
  progress?: number
  actions?: string[]
}

const CARDS: Card[] = [
  { id: "n1", app: "grim", summary: "Screenshot saved", body: "~/Pictures/2026-11-28-210612.png", age: "now", urgency: "normal", icon: "thumb", actions: ["Open", "Copy path"] },
  { id: "n2", app: "foot", summary: "cargo build finished", body: "<b>scootbar</b> built in 41.2 s with 0 warnings.", age: "12s", urgency: "low", progress: 100 },
  { id: "n3", app: "Firefox", summary: "Downloading scoot-0.9.0.iso", body: "1.2 GB of 1.9 GB · 38 s left", age: "2m", urgency: "normal", icon: "letter", progress: 63 },
  { id: "n4", app: "UPower", summary: "Battery low", body: "10% remaining. Plug in soon, or the session suspends at 5%.", age: "5m", urgency: "critical" },
]

const n = computed(() => t.value.notify)
// state.notifyCount cards; the rest fold into the overflow pill.
const shown = computed(() => CARDS.slice(0, Math.max(1, Math.min(CARDS.length, state.notifyCount))))
const hidden = computed(() => 2 + CARDS.length - shown.value.length)
const PAD = 10
const lineH = computed(() => Math.ceil(n.value.fontSize * 1.18 + 4))

function borderColor(c: Card) {
  const col = n.value.colors
  return c.urgency === "critical" ? col.urgent : c.urgency === "low" ? col.border : col.focus
}

// card.app-accent: a hue from the app name, darkened or lightened until
// the foreground reaches 4.5:1 on it.
function appAccent(app: string): string {
  let h = 0
  for (const ch of app) h = (h * 31 + ch.charCodeAt(0)) >>> 0
  const hue = h % 360
  const fg = n.value.colors.foreground
  const light = contrastRatio(fg, "#000000") > contrastRatio(fg, "#ffffff")
  for (let i = 0; i <= 40; i++) {
    const l = light ? 0.62 - i * 0.012 : 0.62 + i * 0.008
    const c = oklchToHex({ l, c: 0.14, h: hue })
    if (contrastRatio(fg, c) >= 4.5) return c
  }
  return oklchToHex({ l: light ? 0.3 : 0.9, c: 0.1, h: hue })
}

const top = computed(() => {
  const b = t.value.bar
  const bar = state.surfaces.bar && b.edge === "top" ? b.height + b.margin[0] : 0
  return bar + t.value.desktop.notify.marginPx
})

function cardStyle(c: Card, i: number) {
  const nn = n.value
  const pill = nn.shape === "pill"
  const bc = borderColor(c)
  const s: Record<string, string> = {
    width: `${t.value.desktop.notify.widthPx}px`,
    borderRadius: pill ? "36px" : `${nn.radius}px`,
    padding: `${PAD + (pill ? 8 : 0)}px`,
    paddingLeft: `${PAD + (pill ? 8 : 0) + (nn.mark === "stripe" ? 3 : 0)}px`,
    color: nn.colors.foreground,
    "--meta": nn.colors.dim,
    "--line": `${lineH.value}px`,
    "--card-accent": nn.appAccent ? appAccent(c.app) : bc,
    // gap:concentric-radii: the icon sits border + pad inside the card.
    "--icon-radius": t.value.fx("concentric-radii") && t.value.lab.concentric ? `${innerRadius(pill ? 36 : nn.radius, PAD + t.value.desktop.notify.borderPx, 48, 4)}px` : "4px",
    ...surfaceStyle(t.value, {
      fill: nn.colors.surface,
      stops: nn.fillStops,
      opacity: nn.opacity,
      shadow: nn.shadow,
      glowTint: bc,
      border: { width: t.value.desktop.notify.borderPx, color: bc, keep: c.urgency === "critical" },
      surface: "notifications",
    }),
  }
  if (nn.shadow === "glow") s.boxShadow = [shadowCss("glow", bc), s.boxShadow].filter((x) => x && x !== "none").join(", ")
  if (nn.motion !== "none") {
    const from = nn.enter
    s.animation = `card-${from} ${nn.motionMs}ms ${cssEasing(nn.motion === "spring" ? "spring" : "ease-out", nn.bounce)} ${i * 60}ms both`
  }
  return s
}

const titleStyle = computed(() => {
  const nn = n.value
  const w = nn.titleWeight
  return {
    fontWeight: w <= 500 ? 400 : 700,
    // 701-900: bold struck twice 1 px apart (synthetic heavy).
    textShadow: w > 700 ? "1px 0 0 currentColor" : "none",
    letterSpacing: `${nn.titleSpacing}px`,
  }
})
const right = computed(() => t.value.desktop.notify.marginPx)
const thumb = computed(() => (t.value.wallpaperUrl ? `url("${t.value.wallpaperUrl}") 70% 40% / 260%` : t.value.r.palette.accent))
defineExpose({ rgba, OUTPUTS })
</script>

<template>
  <HeaderStack v-if="header" />
  <div v-else class="stack" :style="{ top: `${top}px`, right: `${right}px`, fontSize: `${n.fontSize}px`, fontFamily: 'var(--font-ui)' }" data-surface="notifications">
    <div v-for="(c, i) in shown" :key="c.id" class="card" :class="[c.urgency, `mark-${n.mark}`]" :style="cardStyle(c, i)">
      <i v-if="n.mark === 'stripe'" class="stripe" />
      <div v-if="c.icon || n.mark === 'badge'" class="icon" :class="{ badge: n.mark === 'badge' && !c.icon }">
        <span v-if="c.icon === 'thumb'" class="thumb" :style="{ background: thumb }" />
        <span v-else class="letter" :style="n.mark === 'badge' ? { background: 'var(--card-accent)', color: n.colors.foreground } : { background: n.colors.dim, color: n.colors.background }">{{ c.app[0] }}</span>
      </div>
      <div class="text">
        <div class="summary" :style="titleStyle">{{ c.summary }}</div>
        <div class="meta"><i v-if="n.mark === 'dot'" class="dot" />{{ c.app }} · {{ c.age }}</div>
        <!-- eslint-disable-next-line vue/no-v-html -- fixed sample markup -->
        <div v-if="c.body" class="body" v-html="c.body" />
        <div v-if="c.progress !== undefined" class="progress" :style="{ background: n.colors.dim }"><i :style="{ width: `${c.progress}%`, background: n.colors.selection }" /></div>
        <div v-if="c.actions" class="actions">
          <button v-for="a in c.actions" :key="a" type="button" class="action" :style="{ outlineColor: n.colors.focus, '--hover-bg': n.colors.hover, '--hover-fg': n.colors.background }">{{ a }}</button>
        </div>
      </div>
    </div>
    <div class="more" :style="{ color: n.colors.dim, ...surfaceStyle(t, { fill: n.colors.surface, stops: n.fillStops, opacity: n.opacity, shadow: 'none', glowTint: n.colors.focus, border: { width: t.desktop.notify.borderPx, color: n.colors.border }, surface: 'notifications' }), borderRadius: `${n.shape === 'pill' ? 36 : n.radius}px` }">+{{ hidden }} more</div>
  </div>
</template>

<style scoped>
.stack {
  position: absolute;
  z-index: 35;
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  gap: 8px;
  line-height: var(--line);
}
.card {
  position: relative;
  box-sizing: border-box;
  display: flex;
  gap: 10px;
  overflow: hidden;
}
.stripe {
  position: absolute;
  left: 0;
  top: 0;
  bottom: 0;
  width: 3px;
  background: var(--card-accent);
}
.icon {
  width: 48px;
  height: 48px;
  flex: none;
}
.thumb,
.letter {
  display: grid;
  place-items: center;
  width: 100%;
  height: 100%;
  border-radius: var(--icon-radius);
  font-weight: 700;
  font-size: 1.6em;
}
.text {
  flex: 1;
  min-width: 0;
}
.summary {
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}
.meta {
  color: var(--meta);
  display: flex;
  align-items: center;
  gap: 6px;
}
.dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--card-accent);
}
.body {
  display: -webkit-box;
  -webkit-line-clamp: 5;
  -webkit-box-orient: vertical;
  overflow: hidden;
}
.body :deep(b) {
  font-weight: 700;
}
.progress {
  margin-top: 6px;
  height: 6px;
}
.progress i {
  display: block;
  height: 100%;
}
.actions {
  margin-top: 8px;
  display: flex;
  gap: 8px;
}
.action {
  all: unset;
  flex: 1;
  text-align: center;
  height: calc(var(--line) + 12px);
  line-height: calc(var(--line) + 12px);
  outline: 1px solid;
  outline-offset: -1px;
  transition: background var(--transition);
}
.action:hover {
  background: var(--hover-bg);
  color: var(--hover-fg);
  border-radius: 6px;
  outline-color: transparent !important;
}
.more {
  box-sizing: border-box;
  padding: 2px 14px;
  line-height: calc(var(--line) + 6px);
  height: calc(var(--line) + 10px + 4px);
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
