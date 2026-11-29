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
//
// lab.notify-direction (gap:notify-direction) mocks the three directions of
// dev/design/notification-thesis.md: "list" (the quiet list, with the
// app-color wash and relative, de-duplicated times), "deck" (a Sonner-style
// depth stack that fans out on hover; critical cards break out of it), and
// "spatial" (each card names the column its window sits in, and the live
// build card shows that it updates in place).
import { computed } from "vue"
import { OUTPUTS, state } from "../state"
import { contrastRatio, luminance, mix, rgba } from "../tokens/color"
import { cardAccent, NATIVE_CARD as C, nativeColors, primaryFill } from "../tokens/notify"
import { cssEasing } from "./motion"
import NotifyCardBody from "./NotifyCardBody.vue"
import { cornerShape, surfaceStyle, useTheme } from "./theme"

const t = useTheme()
const aspire = computed(() => t.value.fx("notify-header-card") && t.value.lab["notify-card"] === "header")

interface Card {
  id: string
  app: string
  /** The column the sender's window sits in (spatial direction). */
  column?: number
  summary: string
  body?: string
  emoji?: string
  /** Minutes since arrival: the relative label. */
  ago: number
  urgency: "low" | "normal" | "critical"
  image?: boolean
  progress?: number
  /** Updated in place by replaces_id (the live build). */
  live?: boolean
  actions?: string[]
}

// The thesis's samples (dev/design/notification-thesis.md), the same cards
// the native screenshots send: a build updating in place, a compositor
// event, an agent waiting on its column, a critical battery.
const CARDS: Card[] = [
  { id: "build", app: "foot", column: 2, summary: "cargo build --release", body: "Compiling <b>scootnotify</b> · 212 of 336", ago: 0, urgency: "normal", progress: 63, live: true },
  { id: "shot", app: "scoot", column: 3, summary: "Screenshot of column 3 saved", body: "~/Pictures/scoot/column-3.png", ago: 0, urgency: "normal", image: true, actions: ["Open", "Copy path"] },
  { id: "agent", app: "claude", column: 4, summary: "Waiting for your approval", body: "<b>git push</b> to feat/notify-thesis", ago: 2, urgency: "normal", actions: ["Review"] },
  { id: "power", app: "UPower", summary: "Battery at 6%", body: "Suspending at 5%. Plug in now.", ago: 14, urgency: "critical" },
]

/** The relative label of view/clock.rs: "now", "Nm", "Nh". */
function relative(ago: number): string {
  if (ago < 1) return "now"
  if (ago < 60) return `${ago}m`
  return `${Math.floor(ago / 60)}h`
}

const n = computed(() => t.value.notify)
const direction = computed(() => (t.value.fx("notify-direction") ? (t.value.lab["notify-direction"] ?? "list") : "list"))
const deck = computed(() => direction.value === "deck")
const spatial = computed(() => direction.value === "spatial")
const fanned = computed(() => !deck.value || state.notifyFan)
// state.notifyCount cards; the rest fold into the overflow pill.
const shown = computed(() => CARDS.slice(0, Math.max(1, Math.min(CARDS.length, state.notifyCount))))
const hidden = computed(() => 2 + CARDS.length - shown.value.length)
// The deck: critical cards break out and show in full above it; the rest
// collapse behind the newest, at most two sheets deep.
const broken = computed(() => (deck.value ? shown.value.filter((c) => c.urgency === "critical") : []))
const decked = computed(() => (deck.value ? shown.value.filter((c) => c.urgency !== "critical") : shown.value))
/** Each card's time label, blank when the card above shows the same one. */
const times = computed(() => {
  const out: Record<string, string> = {}
  let last = ""
  for (const c of [...broken.value, ...decked.value]) {
    const label = relative(c.ago)
    out[c.id] = aspire.value && label === last ? "" : aspire.value ? label : c.ago < 1 ? "21:06" : c.ago < 60 ? `21:${String(6 - Math.min(6, c.ago)).padStart(2, "0")}` : "20:52"
    last = label
  }
  return out
})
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
    // Contact plus ambient shadow, and the lit top edge on dark looks.
    const extra = [`0 2px 6px ${rgba("#000000", light.value ? 0.08 : 0.28)}`, `0 12px 32px ${rgba("#000000", light.value ? 0.14 : 0.4)}`]
    if (!light.value) extra.unshift(`inset 0 1px 0 0 ${rgba("#ffffff", 0.07)}`)
    if (c.urgency === "critical" && direction.value !== "list") extra.push(`0 0 24px -4px ${rgba(nn.colors.urgent, 0.55)}`)
    s.boxShadow = [s.boxShadow, ...extra].filter((x) => x && x !== "none").join(", ")
    // The app-color wash: the accent at 14 % fading out over the header.
    const wash = rgba(accent(c).fill, light.value ? 0.1 : 0.14)
    s.backgroundImage = `linear-gradient(${wash}, transparent 56px)${s.background?.startsWith("linear") ? ", " + s.background : ""}`
  }
  if (deck.value && !fanned.value && c.urgency !== "critical") {
    const k = decked.value.indexOf(c)
    if (k > 0) {
      // A sheet behind the front card: same box, 9 px lower, 5 % smaller per level.
      s.position = "absolute"
      s.top = "0"
      s.left = "0"
      s.height = "100%"
      s.transform = `translateY(${k * 9}px) scale(${1 - k * 0.05})`
      s.transformOrigin = "50% 100%"
      s.zIndex = String(10 - k)
      s.opacity = k > 2 ? "0" : String(1 - k * 0.12)
    } else {
      s.zIndex = "10"
    }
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
const deckStyle = computed(() => ({
  position: "relative" as const,
  width: "100%",
  display: "flex",
  flexDirection: "column" as const,
  gap: `${C.gap}px`,
  paddingBottom: deck.value && !fanned.value ? `${Math.min(2, decked.value.length - 1) * 9}px` : "0",
  transition: "padding 240ms",
}))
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
    <article v-for="(c, i) in broken" :key="c.id" class="card" :class="[c.urgency, `mark-${n.mark}`]" :style="cardStyle(c, i)">
      <NotifyCardBody :c="c" :time="times[c.id] ?? ''" :aspire="aspire" :spatial="spatial" :emoji="emoji" :thumb="thumb" :track="track" :accent-color="n.colors.accent" :mark="n.mark" />
    </article>
    <div class="deck" :class="{ collapsed: !fanned }" :style="deckStyle" @mouseenter="state.notifyFan = true" @mouseleave="state.notifyFan = false">
    <article v-for="(c, i) in decked" :key="c.id" class="card" :class="[c.urgency, `mark-${n.mark}`]" :style="cardStyle(c, i)">
      <NotifyCardBody :c="c" :time="times[c.id] ?? ''" :aspire="aspire" :spatial="spatial" :emoji="emoji" :thumb="thumb" :track="track" :accent-color="n.colors.accent" :mark="n.mark" :hide="deck && !fanned && i > 0" />
    </article>
    </div>
    <div v-if="shown.length + hidden >= 2" class="pill" :style="pillStyle"><span v-if="hidden || (deck && !fanned && decked.length > 1)" class="more">{{ hidden + (deck && !fanned ? Math.max(0, decked.length - 1) : 0) }} more</span><span v-if="hidden || (deck && !fanned && decked.length > 1)" class="more">·</span><span class="clear">Clear all</span></div>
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
.deck.collapsed > .card {
  transition: transform 240ms, opacity 240ms;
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
