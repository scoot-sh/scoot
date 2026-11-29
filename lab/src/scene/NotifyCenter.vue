<script setup lang="ts">
// scootnotify's notification center (crates/scootnotify/src/center/): one
// overlay panel that slides out from under the bar's edge (top or bottom),
// right-aligned at the card stack's margin, opened from the bar's bell. It
// holds the history ring grouped by app, newest group first:
//
// - a title row: "Notifications", Clear all, and the do-not-disturb switch;
// - a status line while do-not-disturb is on or quiet hours are set;
// - one group per app: the card's header anatomy (the 20 px tile in the app's
//   OKLCH accent, the app name, a count, a chevron, a clear button), then its
//   entries hanging under the app name: an unread dot, the summary in bold
//   with the time, the body in two lines, and quiet buttons for the actions
//   of a notification that is still open (one held by do-not-disturb);
// - a collapsed group shows its newest summary on one line.
//
// "sheet" (the native choice) draws the groups as sections of one surface;
// "cards" draws each group as its own card, for comparison.
import { computed } from "vue"
import { state } from "../state"
import { contrastRatio, mix } from "../tokens/color"
import { cardAccent, NATIVE_CARD, NATIVE_CENTER as C, nativeColors, primaryFill } from "../tokens/notify"
import { rgba } from "../tokens/color"
import { washAt, WASH_ALPHA, WASH_REACH_PCT } from "../tokens/surface"
import { cssEasing } from "./motion"
import { cornerShape, surfaceStyle, useTheme } from "./theme"

const t = useTheme()

interface Entry {
  key: number
  summary: string
  body?: string
  time: string
  unread?: boolean
  /** Still open (held by do-not-disturb): its actions can be invoked. */
  actions?: string[]
  urgency?: "low" | "normal" | "critical"
}
interface Group {
  app: string
  entries: Entry[]
}

// Sample history: the same apps the card screenshots use, plus a chat app
// whose messages were held while quiet hours ran.
const GROUPS: Group[] = [
  {
    app: "Signal",
    entries: [
      { key: 9, summary: "Maya Chen", body: "Are we still on for the review at 10? I moved it to the small room.", time: "07:42", unread: true, actions: ["Reply", "Mark read"] },
      { key: 8, summary: "Maya Chen", body: "Pushed the fixtures, CI should be green now.", time: "07:31", unread: true, actions: ["Reply", "Mark read"] },
    ],
  },
  {
    app: "foot",
    entries: [
      { key: 7, summary: "cargo nextest finished", body: "1,214 passed, 0 failed in 38.2 s", time: "07:12", unread: true },
      { key: 5, summary: "cargo build", body: "Finished dev profile in 2m 02s", time: "06:58" },
    ],
  },
  {
    app: "Calendar",
    entries: [
      { key: 6, summary: "Design review in 15 minutes", body: "Small room · Maya, Theo, Ana", time: "07:05" },
      { key: 4, summary: "Standup moved to 09:30", time: "06:40" },
      { key: 3, summary: "Focus block ends", time: "06:30" },
    ],
  },
  {
    app: "Screenshot",
    entries: [{ key: 2, summary: "Screenshot saved", body: "2026-11-29-065012.png in Pictures", time: "06:50" }],
  },
]

const n = computed(() => t.value.notify)
const variant = computed(() => state.center.variant)
const col = computed(() => nativeColors(n.value.colors.surface, n.value.colors.foreground, n.value.colors.dim))
const R = computed(() => (n.value.shape === "pill" ? 24 : n.value.radius))
const lineH = computed(() => Math.ceil(n.value.fontSize * 1.18 + 4))
const meta = computed(() => n.value.fontSize * NATIVE_CARD.metaScale)
const groups = computed(() => (state.center.empty ? [] : GROUPS))
const unread = computed(() => groups.value.reduce((k, g) => k + g.entries.filter((e) => e.unread).length, 0))

function accent(app: string) {
  const nn = n.value
  const own = nn.appAccent ? cardAccent(app, nn.colors.surface, nn.colors.foreground) : null
  if (own) return own
  const fill = nn.colors.accent
  return { fill, ink: contrastRatio(nn.colors.foreground, fill) >= contrastRatio(nn.colors.surface, fill) ? nn.colors.foreground : nn.colors.surface }
}
// The focused row: the keyboard's place (scootnotify keeps one), drawn at the
// ladder's selected step with a hairline ring.
const focusFill = computed(() => mix(n.value.colors.surface, n.value.colors.foreground, 46))

const edge = computed(() => t.value.bar.edge)
const offset = computed(() => {
  const b = t.value.bar
  const bar = state.surfaces.bar ? (edge.value === "top" ? b.height + b.margin[0] : b.height + b.margin[2]) : 0
  return bar + t.value.desktop.notify.marginPx
})

const panelStyle = computed(() => {
  const nn = n.value
  const c = col.value
  const s: Record<string, string> = {
    [edge.value === "top" ? "top" : "bottom"]: offset.value + "px",
    right: t.value.desktop.notify.marginPx + "px",
    width: C.width + "px",
    fontSize: nn.fontSize + "px",
    lineHeight: lineH.value + "px",
    fontFamily: "var(--font-ui)",
    color: c.fg,
    "--meta": meta.value + "px",
    "--body": c.body,
    "--faint": c.faint,
    "--hair": c.hairline,
    "--hover": c.hover,
    "--focus": focusFill.value,
    "--accent": nn.colors.accent,
    "--accent-on": contrastRatio(nn.colors.foreground, nn.colors.accent) >= contrastRatio(nn.colors.surface, nn.colors.accent) ? nn.colors.foreground : nn.colors.surface,
    "--track": mix(nn.colors.surface, nn.colors.foreground, 46),
    "--r": R.value + "px",
    "--r-in": Math.max(4, Math.min(C.focusRadius, R.value - 4)) + "px",
    "--r-tile": Math.min(C.group.tileRadius, R.value) + "px",
    "--r-btn": Math.min(C.button.radius, R.value) + "px",
    "--pad": C.pad + "px",
    "--title-weight": String(nn.titleWeight),
  }
  if (variant.value === "sheet") {
    Object.assign(
      s,
      surfaceStyle(t.value, {
        fill: nn.colors.surface,
        stops: nn.fillStops,
        opacity: nn.opacity,
        shadow: nn.shadow,
        glowTint: c.hairline,
        border: { width: C.ring, color: c.hairline, keep: true },
        surface: "notifications",
      }),
      cornerShape(t.value),
      { borderRadius: R.value + "px", padding: C.pad + "px" },
    )
  }
  if (nn.motion !== "none") {
    const dy = (edge.value === "top" ? -1 : 1) * C.slide
    s["--slide"] = dy + "px"
    s.animation = "center-in " + nn.motionMs + "ms " + cssEasing(nn.motion === "spring" ? "spring" : "ease-out", nn.bounce) + " both"
  }
  return s
})
const cardStyle = computed(() => {
  const nn = n.value
  if (variant.value !== "cards") return {}
  return {
    ...surfaceStyle(t.value, {
      fill: nn.colors.surface,
      stops: nn.fillStops,
      opacity: nn.opacity,
      shadow: nn.shadow,
      glowTint: col.value.hairline,
      border: { width: C.ring, color: col.value.hairline, keep: true },
      surface: "notifications",
    }),
    ...cornerShape(t.value),
    borderRadius: R.value + "px",
    padding: "10px " + C.pad + "px",
  }
})
// The app's wash across a group's header row, as across its cards
// (center/layout.rs GroupRow::wash), and the count's ink under it
// (header_ink: dim, else the body ink, else the foreground, the first that
// reads at 4.5:1 on the plain, hovered and focused row). The lab measures
// the count's ink where the name starts, the wash's strongest point under
// any header text; native measures it at the count itself (fidelity.ts,
// LAB_APPROXIMATIONS).
function headerInk(wash: string | null) {
  const nn = n.value
  const c = col.value
  const alpha = washAt(C.focusInset + C.entry.indent, C.width - 2 * C.ring - 2 * C.pad + 2 * C.focusInset)
  const bases = [nn.colors.surface, c.hover, focusFill.value].map((b) => (wash ? mix(b, wash, alpha) : b))
  const reads = (ink: string) => bases.every((b) => contrastRatio(ink, b) >= 4.5)
  return [nn.colors.dim, c.body].find(reads) ?? nn.colors.foreground
}
const groupStyle = (app: string) => {
  const wash = n.value.appAccent ? accent(app).fill : null
  return {
    "--tile": accent(app).fill,
    "--tile-ink": accent(app).ink,
    "--primary": primaryFill(n.value.colors.surface, accent(app).fill),
    "--count": headerInk(wash),
    // The peek line sits under the header, never under the wash.
    "--peek": headerInk(null),
    ...(wash ? { "--wash": `linear-gradient(90deg, ${rgba(wash, WASH_ALPHA / 255)}, transparent ${WASH_REACH_PCT}%)` } : {}),
  }
}
const collapsed = (app: string) => state.center.collapsed.includes(app)
const isFocus = (key: number | string) => state.center.focus === key
const CHEVRON = "M6 9l6 6 6-6"
const CLOSE = "M6 6 18 18M18 6 6 18"
// The do-not-disturb glyph: a crescent, fill only (scootnotify's center/icons.rs twin).
const MOON = "M13.5 2.6C8.4 2.9 4.5 7 4.5 12C4.5 17.2 8.8 21.5 14 21.5C16.9 21.5 19.5 20.1 21.2 18C15.9 18.4 11.5 14.4 11.5 9C11.5 6.5 12.2 4.3 13.5 2.6Z"
const status = computed(() => {
  // Quiet hours (dnd_from/dnd_to) name their end; a manual switch says so.
  if (state.center.dnd) return { text: "Quiet hours until 07:00", held: unread.value }
  return null
})
</script>

<template>
  <div class="center" :class="[variant, edge]" :style="panelStyle" data-surface="notify-center" aria-label="Notification center">
    <header class="title" :style="cardStyle">
      <span class="name">Notifications</span>
      <span v-if="unread" class="count">{{ unread }} new</span>
      <span class="spacer" />
      <button v-if="groups.length" type="button" class="quiet" :class="{ focus: isFocus('clear') }">Clear all</button>
      <button type="button" class="switch" :class="{ on: state.center.dnd }" role="switch" :aria-checked="state.center.dnd" aria-label="Do not disturb">
        <i class="knob"><svg viewBox="0 0 24 24" width="10" height="10" aria-hidden="true"><path :d="MOON" fill="currentColor" /></svg></i>
      </button>
      <div v-if="status" class="status">
        <svg viewBox="0 0 24 24" :width="meta" :height="meta" aria-hidden="true"><path :d="MOON" fill="currentColor" /></svg>
        <span>{{ status.text }}</span>
        <template v-if="status.held"><span class="dotsep">·</span><span>{{ status.held }} held</span></template>
      </div>
    </header>
    <i v-if="variant === 'sheet'" class="rule" />
    <div v-if="!groups.length" class="empty">
      <span>No notifications</span>
    </div>
    <section v-for="g in groups" :key="g.app" class="group" :class="{ collapsed: collapsed(g.app) }" :style="{ ...groupStyle(g.app), ...cardStyle }">
      <div class="ghead" :class="{ focus: isFocus(g.app) }">
        <span class="tile">{{ g.app[0]!.toUpperCase() }}</span>
        <span class="app">{{ g.app }}</span>
        <span class="n">{{ g.entries.length }}</span>
        <span class="spacer" />
        <button type="button" class="icon" :aria-label="collapsed(g.app) ? 'Expand' : 'Collapse'">
          <svg viewBox="0 0 24 24" width="12" height="12" :style="{ transform: collapsed(g.app) ? 'rotate(-90deg)' : undefined }" aria-hidden="true"><path :d="CHEVRON" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" fill="none" /></svg>
        </button>
        <button type="button" class="icon" aria-label="Clear group">
          <svg viewBox="0 0 24 24" width="10" height="10" aria-hidden="true"><path :d="CLOSE" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" fill="none" /></svg>
        </button>
      </div>
      <div v-if="collapsed(g.app)" class="peek">{{ g.entries[0]!.summary }}<template v-if="g.entries.length > 1"> · {{ g.entries.length - 1 }} more</template></div>
      <template v-else>
        <div v-for="e in g.entries" :key="e.key" class="entry" :class="{ focus: isFocus(e.key) }">
          <i v-if="e.unread" class="dot" />
          <div class="line">
            <span class="summary">{{ e.summary }}</span>
            <span class="time">{{ e.time }}</span>
          </div>
          <div v-if="e.body" class="body">{{ e.body }}</div>
          <div v-if="e.actions" class="actions">
            <button v-for="(a, k) in e.actions" :key="a" type="button" class="btn" :class="{ primary: k === 0 }">{{ a }}</button>
          </div>
        </div>
      </template>
    </section>
  </div>
</template>

<style scoped>
.center {
  position: absolute;
  z-index: 36;
  box-sizing: border-box;
  display: flex;
  flex-direction: column;
}
.center.cards {
  gap: 8px;
}
.title {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  min-height: 28px;
}
.name {
  font-weight: var(--title-weight);
}
.count {
  font-size: var(--meta);
  color: var(--faint);
  font-variant-numeric: tabular-nums;
}
.spacer {
  flex: 1;
}
.quiet {
  all: unset;
  height: 24px;
  line-height: 24px;
  padding: 0 10px;
  border-radius: var(--r-btn);
  font-size: calc(var(--meta) * 12 / 11);
  color: var(--body);
}
.quiet:hover,
.quiet.focus {
  background: var(--hover);
  color: inherit;
}
.switch {
  all: unset;
  position: relative;
  width: 34px;
  height: 20px;
  border-radius: 10px;
  background: var(--track);
  flex: none;
}
.switch .knob {
  position: absolute;
  top: 3px;
  left: 3px;
  width: 14px;
  height: 14px;
  border-radius: 50%;
  background: var(--body);
  color: var(--track);
  display: grid;
  place-items: center;
}
.switch.on {
  background: var(--accent);
}
.switch.on .knob {
  left: 17px;
  background: var(--accent-on);
  color: var(--accent);
}
.status {
  flex-basis: 100%;
  display: flex;
  align-items: center;
  gap: 5px;
  height: 18px;
  font-size: var(--meta);
  color: var(--body);
  line-height: 18px;
  white-space: nowrap;
}
.sched,
.dotsep {
  color: var(--faint);
}
.rule {
  display: block;
  height: 1px;
  margin: 8px 0 6px;
  background: var(--hair);
}
.empty {
  height: 72px;
  display: grid;
  place-items: center;
  color: var(--faint);
}
.group + .group {
  margin-top: 6px;
}
.sheet .group + .group {
  padding-top: 6px;
  border-top: 1px solid var(--hair);
}
.cards .group + .group {
  margin-top: 0;
}
.ghead {
  background-image: var(--wash, none);
  height: 28px;
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: var(--meta);
  margin: 0 -6px;
  padding: 0 6px;
  border-radius: var(--r-in);
}
.tile {
  width: 20px;
  height: 20px;
  flex: none;
  border-radius: var(--r-tile);
  display: grid;
  place-items: center;
  background: var(--tile);
  color: var(--tile-ink);
  font-weight: 700;
}
.app {
  color: inherit;
}
.n {
  color: var(--count);
  font-variant-numeric: tabular-nums;
}
.icon {
  all: unset;
  width: 22px;
  height: 22px;
  display: grid;
  place-items: center;
  color: var(--faint);
  border-radius: var(--r-tile);
}
.icon:hover {
  background: var(--hover);
  color: inherit;
}
.peek {
  padding-left: 28px;
  height: 22px;
  line-height: 18px;
  color: var(--peek);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.entry {
  position: relative;
  margin: 0 -6px;
  padding: 6px 6px 6px 34px;
  border-radius: var(--r-in);
}
.entry.focus,
.ghead.focus {
  background-color: var(--focus);
  box-shadow: inset 0 0 0 1px var(--hair);
}
.dot {
  position: absolute;
  left: 13px;
  top: 14px;
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--tile);
}
.line {
  display: flex;
  gap: 8px;
}
.summary {
  flex: 1;
  min-width: 0;
  font-weight: var(--title-weight);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.time {
  font-size: var(--meta);
  color: var(--faint);
  font-variant-numeric: tabular-nums;
}
.body {
  color: var(--body);
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}
.actions {
  margin-top: 6px;
  display: flex;
  gap: 6px;
}
.btn {
  all: unset;
  height: 24px;
  line-height: 24px;
  padding: 0 10px;
  border-radius: var(--r-btn);
  font-size: calc(var(--meta) * 12 / 11);
}
.btn.primary {
  background: var(--primary);
}
.btn:hover {
  background: var(--hover);
}
</style>

<style>
@keyframes center-in {
  from {
    transform: translateY(var(--slide));
    opacity: 0;
  }
}
</style>
