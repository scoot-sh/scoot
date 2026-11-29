<script setup lang="ts">
// scootnotify (crates/scootnotify/src/view/layout.rs, render.rs): one
// overlay surface in the corner, below the bar, margin 12; cards newest
// first, 12 apart, and under a stack of two or more a "N more · Clear all"
// pill on the anchored side. The card is the Wash card (NATIVE_CARD in
// tokens/notify.ts; dev/design/notification-thesis.md): no header row and
// no rule; a 36 px app tile with a soft halo of the app's color at the left,
// the app's color washed faintly into the fill, the summary at 550 over the
// body, a rounded progress bar, quiet buttons, and a meta line last
// ("app · now"). Under the pointer the card lifts, the meta line reads
// "Go to app ›" and a close button shows in the top-right corner.
//
// lab.notify-direction: "deck" draws scootnotify's opt-in `stack = "deck"`
// (native); "tether" adds a column map under each card (gap:notify-tether,
// not native). Native but not mocked here: the exit motions (a dismissed
// card slides to the edge, an expired one glides up toward the bar).
import { computed } from "vue"
import { OUTPUTS, state } from "../state"
import { contrastRatio, luminance, mix, rgba } from "../tokens/color"
import { cardAccent, NATIVE_CARD as C, nativeColors, primaryFill } from "../tokens/notify"
import { cssEasing } from "./motion"
import NotifyCardBody from "./NotifyCardBody.vue"
import { cornerShape, surfaceStyle, useTheme } from "./theme"

const t = useTheme()

interface Card {
  id: string
  app: string
  /** The column the sender's window sits in (tether). */
  column?: number
  summary: string
  body?: string
  emoji?: string
  /** Minutes since arrival: the relative label. */
  ago: number
  urgency: "low" | "normal" | "critical"
  image?: boolean
  progress?: number
  actions?: string[]
}

// The thesis's samples, the same cards the native screenshots send: a build
// updating in place, a compositor event, an agent waiting on its column, a
// critical battery.
const CARDS: Card[] = [
  { id: "build", app: "foot", column: 2, summary: "cargo build --release", body: "Compiling <b>scootnotify</b> · 212 of 336", ago: 0, urgency: "normal", progress: 63 },
  { id: "shot", app: "scoot", column: 3, summary: "Screenshot of column 3 saved", body: "~/Pictures/scoot/column-3.png", ago: 0, urgency: "normal", image: true, actions: ["Open", "Copy path"] },
  { id: "agent", app: "claude", column: 4, summary: "Waiting for your approval", body: "<b>git push</b> to feat/notify-thesis", ago: 2, urgency: "normal", actions: ["Review"] },
  { id: "power", app: "UPower", summary: "Battery at 6%", body: "Suspending at 5%. Plug in now.", ago: 14, urgency: "critical" },
]

/** The relative label of view/clock.rs: "now", "Nm", then the clock time. */
function relative(ago: number): string {
  if (ago < 1) return "now"
  if (ago < 60) return `${ago}m`
  return "20:52"
}

const n = computed(() => t.value.notify)
const direction = computed(() => t.value.lab["notify-direction"] ?? "wash")
const deck = computed(() => direction.value === "deck")
const tether = computed(() => direction.value === "tether" && t.value.fx("notify-tether"))
const fanned = computed(() => !deck.value || state.notifyFan)
// state.notifyCount cards; the rest fold into the overflow pill.
const shown = computed(() => CARDS.slice(0, Math.max(1, Math.min(CARDS.length, state.notifyCount))))
const hidden = computed(() => 2 + CARDS.length - shown.value.length)
// The deck: critical cards break out and show in full above it; the rest
// collapse behind the newest, at most two sheets deep.
const broken = computed(() => (deck.value ? shown.value.filter((c) => c.urgency === "critical") : []))
const decked = computed(() => (deck.value ? shown.value.filter((c) => c.urgency !== "critical") : shown.value))
/** Each card's time, blank when the card above says the same (dedupe_times). */
const times = computed(() => {
  const out: Record<string, string> = {}
  let last = ""
  for (const c of [...broken.value, ...decked.value]) {
    const label = relative(c.ago)
    out[c.id] = label === last ? "" : label
    last = label
  }
  return out
})
const lineH = computed(() => Math.ceil(n.value.fontSize * 1.18 + 4))
const meta = computed(() => n.value.fontSize * C.metaScale)
const col = computed(() => nativeColors(n.value.colors.surface, n.value.colors.foreground, n.value.colors.dim))
const R = computed(() => (n.value.shape === "pill" ? 36 : n.value.radius))
const inner = (r: number) => `${Math.min(r, R.value)}px`
const light = computed(() => luminance(n.value.colors.surface) > 0.2)
const emoji = computed(() => t.value.fx("color-emoji") && !!t.value.lab["color-emoji"])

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
    "--fg": c.fg,
    "--meta": `${meta.value}px`,
    "--body": c.body,
    "--faint": c.faint,
    "--hair": c.hairline,
    "--hover": c.hover,
    "--title-weight": "550",
    "--r-tile": inner(C.tileRadius),
    "--r-btn": inner(C.button.radius),
  }
})

/** The pointer is on this card (the lab's stand-in: state.notifyHover). */
const hoveredId = computed(() => (state.notifyHover >= 0 ? (shown.value[state.notifyHover]?.id ?? null) : null))

function cardStyle(c: Card, i: number) {
  const nn = n.value
  const ring = c.urgency === "critical" ? nn.colors.urgent : col.value.hairline
  const a = accent(c)
  const s: Record<string, string> = {
    borderRadius: `${R.value}px`,
    padding: `${C.pad}px`,
    "--accent-fill": a.fill,
    "--accent-ink": a.ink,
    "--glow": rgba(a.fill, light.value ? 120 / 255 : 191 / 255),
    "--primary": primaryFill(nn.colors.surface, a.fill),
    "--primary-hover": primaryFill(nn.colors.surface, a.fill, true),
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
  // The wash: the app's color across the card's left (WASH_ALPHA at the
  // edge, gone WASH_REACH_PCT across) over the look's fill; the fill lifted
  // (half a hover step of the foreground) under the pointer.
  const lifted = hoveredId.value === c.id
  const lift = (x: string) => (lifted ? mix(x, nn.colors.foreground, 10) : x)
  const [topStop, bottomStop] = nn.fillStops
  const fill = `linear-gradient(${rgba(lift(topStop), nn.opacity)}, ${rgba(lift(bottomStop), nn.opacity)})`
  const wash = nn.appAccent ? `linear-gradient(90deg, ${rgba(a.fill, C.wash / 255)}, transparent ${C.washReach}%), ` : ""
  s.background = wash + fill
  // Contact plus ambient shadow, and the lit top edge on dark looks.
  const extra = []
  if (!light.value) extra.push(`inset 0 1px 0 0 ${rgba("#ffffff", 22 / 255)}`)
  if (nn.shadow === "soft" || nn.shadow === "deep") extra.push(`0 1px 3px ${rgba("#000000", 56 / 255)}`)
  s.boxShadow = [s.boxShadow, ...extra].filter((x) => x && x !== "none").join(", ")
  if (deck.value && !fanned.value && c.urgency !== "critical") {
    const k = decked.value.indexOf(c)
    if (k > 0) {
      // A sheet: the card's own edge, 9 px lower and 8 px narrower a side per level.
      s.position = "absolute"
      s.top = "0"
      s.left = `${8 * k}px`
      s.right = `${8 * k}px`
      s.height = "100%"
      s.transform = `translateY(${k * 9}px)`
      s.zIndex = String(10 - k)
      s.opacity = k > 2 ? "0" : "1"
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
      <NotifyCardBody :c="c" :time="times[c.id] ?? ''" :emoji="emoji" :thumb="thumb" :track="track" :accent-color="n.colors.accent" :mark="n.mark" :hovered="hoveredId === c.id" />
    </article>
    <div class="deck" :class="{ collapsed: !fanned }" :style="deckStyle" @mouseenter="state.notifyFan = true" @mouseleave="state.notifyFan = false">
      <article v-for="(c, i) in decked" :key="c.id" class="card" :class="[c.urgency, `mark-${n.mark}`]" :style="cardStyle(c, i)">
        <NotifyCardBody :c="c" :time="times[c.id] ?? ''" :emoji="emoji" :thumb="thumb" :track="track" :accent-color="n.colors.accent" :mark="n.mark" :hovered="hoveredId === c.id" :hide="deck && !fanned && i > 0" />
        <div v-if="tether && c.column" class="tether" aria-hidden="true"><i v-for="k in 5" :key="k" :class="{ on: k === c.column }" /><em>Go to column {{ c.column }} ›</em></div>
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
.card {
  cursor: pointer;
  transition: filter 0.15s ease;
}
@media (prefers-reduced-motion: reduce) {
  .card {
    transition: none;
  }
}
.tether {
  display: flex;
  gap: 4px;
  align-items: center;
  margin: 12px 0 0 50px;
  font-size: var(--meta);
  color: var(--body);
}
.tether i {
  width: 22px;
  height: 14px;
  border-radius: 4px;
  background: var(--hair);
}
.tether i.on {
  background: var(--accent-fill);
}
.tether em {
  font-style: normal;
  margin-left: 8px;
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
