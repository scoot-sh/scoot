<script setup lang="ts">
// scootnotify (crates/scootnotify/src/view/layout.rs, render.rs): one
// overlay surface in the corner, below the bar, margin 12; cards newest
// first, 12 apart, and under a stack of two or more a "N more · Clear all"
// pill on the anchored side. The card is the Wash card (NATIVE_CARD in
// tokens/notify.ts; https://linear.app/yackey-labs/document/notifications-in-scoot-design-thesis-4743ed8309d9): no header row and
// no rule; a 36 px app tile with a soft halo of the app's color at the left,
// the app's color washed faintly into the fill, the summary at title.weight (600) over the
// body, quiet buttons, and a meta line last ("app · now"). A non-critical
// card whose latest update carries a value is the one-row capsule: a 24 px
// tile, one summary line and a progress ring, with the buttons, the close
// and the tether where the card keeps them. Under the pointer the card
// lifts, the meta line reads "Go to app →" and a close button shows in the
// top-right corner.
//
// lab.notify-direction: "deck" draws scootnotify's opt-in `stack = "deck"`,
// and "tether" names the native column map the hovered card carries (both
// native). Native but not mocked here: the exit motions (a dismissed card
// slides to the edge, an expired one glides up toward the bar).
import { computed, ref, watchEffect } from "vue"
import { OUTPUTS, state } from "../state"
import { contrastRatio, luminance, mix, rgba } from "../tokens/color"
import { cardAccent, LADDER, NATIVE_CARD as C, nativeColors, primaryFill } from "../tokens/notify"
import { tetherPlan } from "./layout"
import { cssEasing } from "./motion"
import NotifyCardBody from "./NotifyCardBody.vue"
import { cornerShape, surfaceStyle, useTheme } from "./theme"
import { fillOf, frostLayerStyle, useOffsets } from "./frost"
import { frostWorstFill } from "../tokens/resolve"
/** The wash's strength where card text begins (scootnotify wash_at at the text column, about 40/255). */
const WASH_AT_TEXT = 40
import { injectWallpaper } from "./wallpaper"

const t = useTheme()

interface Card {
  id: string
  app: string
  /** The column the sender's window sits in (tether), its workspace and the tiled columns there. */
  column?: number
  columns?: number
  workspace?: number
  summary: string
  body?: string
  emoji?: string
  /** Minutes since arrival: the relative label. */
  ago: number
  urgency: "low" | "normal" | "critical"
  image?: boolean
  /** The app sent an icon (the tile shows it, not the letter). */
  icon?: string
  progress?: number
  actions?: string[]
}

// The battery icon UPower sends in the samples (the native shots send the
// same drawing as a PNG, scratch battery-icon.py).
const BATTERY_ICON = `url("data:image/svg+xml,${encodeURIComponent("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 36 36'><rect width='36' height='36' rx='9' fill='#2f9e5b'/><rect x='7' y='12' width='19' height='12' rx='2.5' fill='none' stroke='#fff' stroke-width='2'/><rect x='27' y='15.5' width='2.5' height='5' rx='1' fill='#fff'/><rect x='9.5' y='14.5' width='3.5' height='7' rx='1' fill='#ff5a4e'/></svg>")}") center / cover`

// The thesis's samples, in the order the native screenshots send them: an
// agent waiting, a compositor event, a build in a terminal (all within a few
// seconds, so one "now"); then the build turns into its result in place and
// a critical battery warning with an icon arrives.
const AGENT: Card = { id: "agent", app: "claude", column: 4, columns: 4, summary: "Waiting for your approval", body: "<b>git push</b> to feat/notify-thesis", ago: 0, urgency: "normal", actions: ["Review"] }
const SHOT: Card = { id: "shot", app: "scoot", column: 3, columns: 4, workspace: 3, summary: "Screenshot of column 3 saved", body: "~/Pictures/scoot/column-3.png", ago: 0, urgency: "normal", image: true, actions: ["Open", "Copy path"] }
const BUILD: Card = { id: "build", app: "foot", column: 2, columns: 3, summary: "cargo build --release", body: "Compiling <b>scootnotify</b> · 212 of 336", ago: 0, urgency: "normal", progress: 63 }
const DONE: Card = { id: "build", app: "foot", column: 2, columns: 3, summary: "Build finished", body: "scootnotify · 0 warnings · 1m 12s", ago: 0, urgency: "normal" }
const POWER: Card = { id: "power", app: "UPower", summary: "Battery at 6%", body: "Suspending at 5%. Plug in now.", ago: 0, urgency: "critical", icon: BATTERY_ICON }

/** The live cards, newest first, after the first `count` sample events. */
function liveAfter(count: number): Card[] {
  const live: Card[] = []
  if (count >= 1) live.unshift(AGENT)
  if (count >= 2) live.unshift(SHOT)
  if (count >= 3) live.unshift(BUILD)
  if (count >= 4) {
    // A replace keeps its place (the morph); the critical goes on top.
    live[live.indexOf(BUILD)] = DONE
    live.unshift(POWER)
  }
  return live
}

/** The relative label of view/clock.rs: "now", "Nm", then the clock time. */
function relative(ago: number): string {
  if (ago < 1) return "now"
  if (ago < 60) return `${ago}m`
  return "20:52"
}

const n = computed(() => t.value.notify)
const direction = computed(() => t.value.lab["notify-direction"] ?? "wash")
const deck = computed(() => direction.value === "deck")
const fanned = computed(() => !deck.value || state.notifyFan)
// state.notifyCount sample events; past the three shown (the default
// max_visible), the rest fold into the overflow pill, as the native stack.
const live = computed(() => liveAfter(Math.max(1, state.notifyCount)))
const shown = computed(() => live.value.slice(0, 3))
const hidden = computed(() => live.value.length - shown.value.length)
// The card under the pointer (or keyboard focus) feeds the bar minimap's
// source mark: its column on this workspace and the app color the mark
// carries, as scootnotify sends them to the bar.
watchEffect(() => {
  const card = state.surfaces.notifications && state.notifyHover >= 0 ? shown.value[state.notifyHover] : undefined
  state.notifySource = card?.column ? { column: card.column, workspace: card.workspace ?? state.activeWorkspace, app: card.app } : null
})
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
const col = computed(() => {
  const nn = n.value
  const c = nativeColors(nn.colors.surface, nn.colors.foreground, nn.colors.dim)
  // Frosted (scootnotify Inks::of): the body is dim only where it reads
  // 4.5:1 on the card's fill, plain and lifted, at the tint over the worst
  // wallpaper, washed at the text column; else the foreground.
  if (nn.frost && c.body === nn.colors.dim) {
    const tint = Math.round(nn.frost.tint * 255)
    const fills = [nn.colors.surface, mix(nn.colors.surface, nn.colors.foreground, 10)].map((f) => frostWorstFill(f, nn.colors.foreground, tint))
    const washed = fills.map((f) => mix(f, accent({ app: "foot" } as Card).fill, WASH_AT_TEXT))
    if (![...fills, ...washed].every((f) => contrastRatio(nn.colors.dim, f) >= 4.5)) c.body = nn.colors.foreground
  }
  return c
})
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
    // A tether cell that is not the source: the bar minimap's unfocused
    // block, the ladder's pressed step over the card surface.
    "--tether": mix(c.surface, c.fg, LADDER.pressed),
    "--hover": c.hover,
    "--title-weight": String(n.value.titleWeight),
    "--badge": `${C.badge.size}px`,
    "--badge-out": `${-C.badge.overlap}px`,
    "--r-tile": inner(C.tileRadius),
    "--r-btn": inner(C.button.radius),
  }
})

// The frosted backdrop (native: scootui::frost through view/under.rs): each
// card's blurred wallpaper sits where the card sits on the output, under
// the fill at the tint.
const paint = injectWallpaper()
const fill = computed(() => fillOf(t.value, n.value.frost, n.value.opacity))
const cardEls = ref(new Map<string | number, HTMLElement>())
const offsets = useOffsets(cardEls)
const frostStyle = (key: string | number) => {
  const f = fill.value.frost
  const at = offsets[key]
  return f && at ? frostLayerStyle(paint.value, f, at) : null
}
const keep = (key: string | number) => (el: unknown) => {
  if (el instanceof HTMLElement) cardEls.value.set(key, el)
  else cardEls.value.delete(key)
}

/** The pointer is on this card (the lab's stand-in: state.notifyHover). */
const hoveredId = computed(() => (state.notifyHover >= 0 ? (shown.value[state.notifyHover]?.id ?? null) : null))

/**
 * The hovered card's tether: the source workspace's columns under that card
 * alone, the source lit, with a hint dot at each clipped side. The native
 * row is inside the card body, so a click on it is the card's own go.
 */
const tether = computed(() => {
  const card = shown.value.find((c) => c.id === hoveredId.value)
  if (!card || !card.column || !card.columns) return null
  // The card's content box less the tile column and, when present, the
  // image's own column: the native row's width.
  const image = card.image ? C.image.size + C.image.gap : 0
  const available = Math.max(0, t.value.desktop.notify.widthPx - 2 * (C.ring + C.pad) - (C.tile + C.tileGap) - image)
  const plan = tetherPlan(card.columns, card.column, available)
  if (!plan.count) return null
  return {
    card: card.id,
    cells: Array.from({ length: plan.count }, () => plan.cell),
    lit: card.column - 1 - plan.first,
    moreLeft: plan.moreLeft,
    moreRight: plan.moreRight,
  }
})
// Keyboard focus does what the pointer does (lab chrome): focus inside a
// card rests the pointer on it, and focus inside the deck fans it out.
const leaving = (e: FocusEvent) => !(e.currentTarget as HTMLElement).contains(e.relatedTarget as Node | null)
function onCardFocus(id: Card["id"]) {
  state.notifyHover = shown.value.findIndex((c) => c.id === id)
}
function onCardBlur(e: FocusEvent) {
  if (leaving(e)) state.notifyHover = -1
}
function onDeckBlur(e: FocusEvent) {
  if (leaving(e)) state.notifyFan = false
}

function cardStyle(c: Card, i: number) {
  const nn = n.value
  const ring = c.urgency === "critical" ? nn.colors.urgent : col.value.hairline
  const a = accent(c)
  // A value hint (not critical) draws the one-row capsule; its radius is
  // the shared card radius cut back to half its height, as native does.
  const capsule = c.progress !== undefined && c.urgency !== "critical"
  const tetherH = tether.value?.card === c.id ? 12 + 14 : 0
  const capsuleH =
    2 * C.ring +
    2 * C.capsule.padY +
    C.capsule.tile +
    (c.actions ? C.button.above + C.button.height : 0) +
    tetherH
  const s: Record<string, string> = {
    borderRadius: `${capsule ? Math.min(R.value, capsuleH / 2) : R.value}px`,
    padding: capsule ? `${C.capsule.padY}px ${C.pad}px` : `${C.pad}px`,
    "--accent-fill": a.fill,
    "--accent-ink": a.ink,
    "--card-fill": nn.fillStops[0],
    "--glow": rgba(a.fill, light.value ? 120 / 255 : 191 / 255),
    "--primary": primaryFill(nn.colors.surface, a.fill),
    "--primary-hover": primaryFill(nn.colors.surface, a.fill, true),
    ...surfaceStyle(t.value, {
      fill: nn.colors.surface,
      stops: nn.fillStops,
      opacity: fill.value.alpha,
      shadow: nn.shadow,
      glowTint: ring,
      border: { width: C.ring, color: ring, keep: true },
      surface: "notifications",
    }),
    ...cornerShape(t.value, capsule),
  }
  // The wash: the app's color across the card's left (WASH_ALPHA at the
  // edge, gone WASH_REACH_PCT across) over the look's fill; the fill lifted
  // (half a hover step of the foreground) under the pointer.
  const lifted = hoveredId.value === c.id
  const lift = (x: string) => (lifted ? mix(x, nn.colors.foreground, 10) : x)
  const [topStop, bottomStop] = nn.fillStops
  const alpha = fill.value.alpha
  const surface = `linear-gradient(${rgba(lift(topStop), alpha)}, ${rgba(lift(bottomStop), alpha)})`
  const wash = nn.appAccent ? `linear-gradient(90deg, ${rgba(a.fill, C.wash / 255)}, transparent ${C.washReach}%), ` : ""
  s.background = wash + surface
  // Frosted: the fill goes over the backdrop, inside the card's frost layer.
  if (fill.value.frost && offsets[c.id]) {
    s["--frost-fill"] = s.background
    s.background = "transparent"
  }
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
const pillStyle = computed(() => {
  const s: Record<string, string> = {
    ...surfaceStyle(t.value, { fill: n.value.colors.surface, stops: n.value.fillStops, opacity: fill.value.alpha, shadow: "none", glowTint: col.value.hairline, border: { width: C.ring, color: col.value.hairline, keep: true }, surface: "notifications", capsule: true }),
    height: `${C.pill.height}px`,
    padding: `0 ${C.pill.padX}px`,
    borderRadius: `${C.pill.height / 2}px`,
  }
  if (fill.value.frost && offsets.pill && s.background) {
    s["--frost-fill"] = s.background
    s.background = "transparent"
  }
  return s
})
defineExpose({ OUTPUTS })
</script>

<template>
  <div class="stack" :style="stackStyle" data-surface="notifications">
    <article v-for="(c, i) in broken" :key="c.id" :ref="keep(c.id)" class="card" :class="[c.urgency, `mark-${n.mark}`]" :style="cardStyle(c, i)" @focusin="onCardFocus(c.id)" @focusout="onCardBlur">
      <div v-if="frostStyle(c.id)" class="frost" aria-hidden="true"><div :style="frostStyle(c.id)!" /><i /></div>
      <NotifyCardBody :c="c" :time="times[c.id] ?? ''" :emoji="emoji" :thumb="thumb" :track="track" :accent-color="n.colors.accent" :mark="n.mark" :hovered="hoveredId === c.id" />
      <div v-if="tether?.card === c.id" class="tether" aria-hidden="true">
        <i v-if="tether?.moreLeft" class="hint" />
        <i v-for="(w, k) in tether?.cells ?? []" :key="k" :class="{ on: k === tether?.lit }" :style="{ width: `${w}px` }" />
        <i v-if="tether?.moreRight" class="hint" />
      </div>
    </article>
    <div class="deck" :class="{ collapsed: !fanned }" :style="deckStyle" @mouseenter="state.notifyFan = true" @mouseleave="state.notifyFan = false" @focusin="state.notifyFan = true" @focusout="onDeckBlur">
      <article v-for="(c, i) in decked" :key="c.id" :ref="keep(c.id)" class="card" :class="[c.urgency, `mark-${n.mark}`]" :style="cardStyle(c, i)" @focusin="onCardFocus(c.id)" @focusout="onCardBlur">
        <div v-if="frostStyle(c.id)" class="frost" aria-hidden="true"><div :style="frostStyle(c.id)!" /><i /></div>
        <NotifyCardBody :c="c" :time="times[c.id] ?? ''" :emoji="emoji" :thumb="thumb" :track="track" :accent-color="n.colors.accent" :mark="n.mark" :hovered="hoveredId === c.id" :hide="deck && !fanned && i > 0" />
        <div v-if="tether?.card === c.id" class="tether" aria-hidden="true">
          <i v-if="tether?.moreLeft" class="hint" />
          <i v-for="(w, k) in tether?.cells ?? []" :key="k" :class="{ on: k === tether?.lit }" :style="{ width: `${w}px` }" />
          <i v-if="tether?.moreRight" class="hint" />
        </div>
      </article>
    </div>
    <div v-if="shown.length + hidden >= 2" :ref="keep('pill')" class="pill" :style="pillStyle"><div v-if="frostStyle('pill')" class="frost" aria-hidden="true"><div :style="frostStyle('pill')!" /><i /></div><span v-if="hidden || (deck && !fanned && decked.length > 1)" class="more">{{ hidden + (deck && !fanned ? Math.max(0, decked.length - 1) : 0) }} more</span><span v-if="hidden || (deck && !fanned && decked.length > 1)" class="more">·</span><span class="clear">Clear all</span></div>
  </div>
</template>

<style scoped>
/* The frosted backdrop: under everything the card draws, clipped to its shape. */
.frost {
  position: absolute;
  inset: 0;
  border-radius: inherit;
  overflow: hidden;
  z-index: -1;
  pointer-events: none;
}
.frost > div {
  position: absolute;
}
/* The fill at the tint, over the backdrop. */
.frost > i {
  position: absolute;
  inset: 0;
  background: var(--frost-fill);
}
.card,
.pill {
  isolation: isolate;
}
.pill {
  position: relative;
  overflow: hidden;
}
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
}
.tether i {
  flex: none;
  height: 14px;
  border-radius: 4px;
  background: var(--tether);
}
.tether i.on {
  background: var(--accent-fill);
}
.tether i.hint {
  width: 3px;
  height: 3px;
  border-radius: 1.5px;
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
