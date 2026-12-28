<script setup lang="ts">
// scootnotify's notification center (blood/scootnotify/panel.blood, panel_paint.blood): one
// overlay panel that slides out from under the bar's edge (top or bottom),
// right-aligned at the card stack's margin, opened from the bar's bell. It
// holds the history ring grouped by app and carries the Wash card's
// language (inspired by Hokum's calm list, taken further):
//
// - a title row: "Notifications", Clear all, and the do-not-disturb switch;
// - a status line while do-not-disturb is on or quiet hours are set;
// - one block per app, a gap in from the ring and a gap apart, no
//   hairlines: the panel's fill lifted half a hover step, the app's color
//   washed across its left, a lit top edge on dark looks; its glowing 36 px
//   tile at the left; a head line beside the tile (the app, the count from
//   two entries, the chevron, the clear button under the pointer);
// - entries in the text column: the summary, two lines of body, a progress
//   bar, buttons while the notification is open, and a quiet meta line (an
//   unread dot or a critical "!" badge, then the relative time); under the
//   pointer the meta line says "Go to app →" and a dismiss button shows; a
//   critical entry sits on a faint urgent tint;
// - a dismissed row slides out toward the near edge, fading, and once it
//   is half-way out the rows under it close the gap (reduced motion: gone
//   at once).
//
// Three directions are mocked (state.center.variant): "wash" (the native
// choice), "islands" (each group its own floating card, no panel) and
// "rail" (one plain panel, each group joined by a spine in its color).
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch, watchEffect } from "vue"
import { state } from "../state"
import { contrastRatio, luminance, mix, rgba } from "../tokens/color"
import { BATTERY_ICON, bodyLines, cardAccent, centerSideMargin, LADDER, NATIVE_CARD, NATIVE_CENTER as C, nativeColors, oneLine } from "../tokens/notify"
import { washAt, WASH_ALPHA, WASH_REACH_PCT } from "../tokens/surface"
import { cssEasing } from "./motion"
import { cornerShape, surfaceStyle, useTheme } from "./theme"
import { fillOf, frostLayerStyle, useOffsets } from "./frost"
import { injectWallpaper } from "./wallpaper"

const t = useTheme()

interface Entry {
  key: number
  summary: string
  body?: string
  time: string
  unread?: boolean
  /** The `value` hint, 0 to 100. */
  progress?: number
  /** Still open (held by do-not-disturb): its actions can be invoked. */
  actions?: string[]
  critical?: boolean
  /** The source window's column on its workspace (1-based), for the bar minimap's keyboard-focus mark. */
  column?: number
}
interface Group {
  app: string
  entries: Entry[]
  /** The app's own icon (scootnotify finds it in the icon theme or the desktop entry): drawn on the tile in place of the letter while `state.center.icons` is on. */
  icon?: string
}

// Sample history: what scripts/default-desktop-shot.sh CENTER=rich puts in
// the native center (three cards put away, then two more from foot and a
// critical one from Power, the newest, so its group leads), so the two can
// be compared side by side.
const SAMPLE: Group[] = [
  { app: "Power", icon: BATTERY_ICON, entries: [{ key: 7, summary: "Battery low", body: "6% left. Plug in within 10 minutes.", time: "now", critical: true }] },
  {
    app: "foot",
    entries: [
      { key: 6, summary: "cargo clippy", body: "No warnings in 14 crates", time: "now", column: 2 },
      { key: 5, summary: "Tests passed", body: "333 tests run: 333 passed, 0 skipped", time: "now", column: 2 },
      { key: 3, summary: "Compiling scoot", body: "212 of 336 crates", time: "now", progress: 63, column: 2 },
    ],
  },
  { app: "claude", entries: [{ key: 2, summary: "Waiting for your review", body: "3 files changed in crates/scootui", time: "now", column: 4 }] },
  { app: "Firefox", entries: [{ key: 1, summary: "Download complete", body: "scoot-default-desktop.png, 2.4 MB", time: "now", column: 3 }] },
]

/** Entries dismissed in the lab (the dismiss button): they slide out. */
const dismissed = reactive(new Set<number>())
function dismiss(key: number) {
  dismissed.add(key)
}

const n = computed(() => t.value.notify)
const variant = computed(() => state.center.variant)
const col = computed(() => nativeColors(n.value.colors.surface, n.value.colors.foreground, n.value.colors.dim))
const R = computed(() => (n.value.shape === "pill" ? 24 : n.value.radius))
const lineH = computed(() => Math.ceil(n.value.fontSize * 1.18 + 4))
const meta = computed(() => n.value.fontSize * NATIVE_CARD.metaScale)
const light = computed(() => luminance(n.value.colors.surface) >= 0.2)
const groups = computed(() =>
  state.center.empty
    ? []
    : SAMPLE.map((g) => ({ ...g, entries: g.entries.filter((e) => !dismissed.has(e.key)) })).filter((g) => g.entries.length),
)
const unread = computed(() => groups.value.reduce((k, g) => k + g.entries.filter((e) => e.unread).length, 0))
// The focused entry's source, for the bar minimap: native marks the column
// of the window the focused history row came from, so the lab does the
// same from its sample entries' columns.
watchEffect(() => {
  const focus = state.center.focus
  if (!state.surfaces.center || typeof focus !== "number") {
    state.centerSource = null
    return
  }
  const group = groups.value.find((g) => g.entries.some((e) => e.key === focus))
  const entry = group?.entries.find((e) => e.key === focus)
  state.centerSource = group && entry?.column ? { column: entry.column, workspace: state.activeWorkspace, app: group.app } : null
})

function accent(app: string) {
  const nn = n.value
  const own = nn.appAccent ? cardAccent(app, nn.colors.surface, nn.colors.foreground) : null
  if (own) return own
  const fill = nn.colors.accent
  return { fill, ink: contrastRatio(nn.colors.foreground, fill) >= contrastRatio(nn.colors.surface, fill) ? nn.colors.foreground : nn.colors.surface }
}
const urgent = computed(() => {
  const nn = n.value
  const fill = nn.colors.urgent
  return { fill, ink: contrastRatio(nn.colors.foreground, fill) >= contrastRatio(nn.colors.surface, fill) ? nn.colors.foreground : nn.colors.surface }
})

/** A block's fill: the foreground at half the ladder's hover step over the panel (layout.rs block_alpha). */
const BLOCK_ALPHA = Math.floor(LADDER.hover / 2)
/** The block's color over a flat surface (what a leaving row fades toward natively). */
const block = computed(() => mix(n.value.colors.surface, n.value.colors.foreground, BLOCK_ALPHA))
/** layout.rs block_radius: the panel's less half the gap, never under the row radius, never past the panel's. */
const blockRadius = computed(() => Math.min(R.value, Math.max(C.focusRadius, R.value - C.gap / 2)))

// Every fill a group's text sits on (layout.rs group_bases): the block over
// either fill stop, bare and washed where the text column starts, plain,
// hovered and focused, and under the urgent tint for a critical group.
function bases(wash: string | null, critical: boolean) {
  const nn = n.value
  const fg = nn.colors.foreground
  const blockW = C.width - 2 * (C.ring + C.gap)
  const alpha = washAt(C.block.pad + C.entry.indent, blockW)
  const out: string[] = []
  for (const fill of nn.fillStops) {
    const b = mix(fill, fg, BLOCK_ALPHA)
    for (const base of [b, wash ? mix(b, wash, alpha) : b]) {
      for (const step of [0, LADDER.hover, LADDER.selected]) {
        const under = step ? mix(base, fg, step) : base
        out.push(under)
        if (critical) out.push(mix(under, nn.colors.urgent, C.urgentTint))
      }
    }
  }
  return out
}
// layout.rs quiet_ink and the body ink: the first that reads at 4.5:1 on all.
function inks(wash: string | null, critical: boolean) {
  const nn = n.value
  const all = bases(wash, critical)
  const reads = (ink: string) => all.every((b) => contrastRatio(ink, b) >= 4.5)
  const body = col.value.body
  return {
    quiet: [nn.colors.dim, body].find(reads) ?? nn.colors.foreground,
    body: reads(body) ? body : nn.colors.foreground,
  }
}

// The panel opens under the bar's bell (center/anchor.rs): measured from
// the bell module the bar draws; without one (no bar, no bell) it sits in
// its configured corner.
const root = ref<HTMLElement | null>(null)
const underBell = ref<number | null>(null)
function measure() {
  const el = root.value
  const stage = el?.offsetParent as HTMLElement | null
  const bell = state.surfaces.bar ? (stage?.querySelector(".bar .module.bell") as HTMLElement | null) : null
  if (!el || !stage || !bell) {
    underBell.value = null
    return
  }
  const s = stage.getBoundingClientRect()
  const k = s.width / (stage.offsetWidth || 1) || 1
  const b = bell.getBoundingClientRect()
  const center = (b.left + b.width / 2 - s.left) / k
  underBell.value = centerSideMargin(Math.round(center), stage.offsetWidth, t.value.desktop.notify.marginPx, C.width)
}
let observer: ResizeObserver | null = null
onMounted(() => {
  nextTick(measure)
  const stage = root.value?.offsetParent
  if (stage && typeof ResizeObserver !== "undefined") {
    observer = new ResizeObserver(() => measure())
    observer.observe(stage)
  }
})
onBeforeUnmount(() => observer?.disconnect())
watch(
  () => [t.value, state.surfaces.bar, state.center.bell],
  () => nextTick(measure),
  { deep: false },
)

const edge = computed(() => t.value.bar.edge)
const offset = computed(() => {
  const b = t.value.bar
  const bar = state.surfaces.bar ? (edge.value === "top" ? b.height + b.margin[0] : b.height + b.margin[2]) : 0
  return bar + t.value.desktop.notify.marginPx
})
// The panel's fill: `opacity` is the frost's when the panel is frosted (or
// reduced transparency's); an island card keeps the look's own opacity.
const surface = (shadow: string, opacity = n.value.opacity) => {
  const nn = n.value
  return surfaceStyle(t.value, {
    fill: nn.colors.surface,
    stops: nn.fillStops,
    opacity,
    shadow: shadow as typeof nn.shadow,
    glowTint: col.value.hairline,
    border: { width: C.ring, color: col.value.hairline, keep: true },
    surface: "notifications",
  })
}
const easing = computed(() => cssEasing(n.value.motion === "spring" ? "spring" : "ease-out", n.value.bounce))

// The frosted backdrop under the panel (native: the center's kept chrome,
// scootui::frost): the blurred wallpaper where the panel sits, under the
// fill at the tint.
const paint = injectWallpaper()
const fill = computed(() => fillOf(t.value, n.value.frost, n.value.opacity))
const panelEl = ref(new Map<string | number, HTMLElement>())
const offsets = useOffsets(panelEl)
const keepPanel = (el: unknown) => {
  // Also the root the bell anchor measures from.
  root.value = el instanceof HTMLElement ? el : null
  if (el instanceof HTMLElement) panelEl.value.set("panel", el)
  else panelEl.value.delete("panel")
}
const frostStyle = computed(() => {
  const f = fill.value.frost
  const at = offsets.panel
  return variant.value !== "islands" && f && at ? frostLayerStyle(paint.value, f, at) : null
})

const panelStyle = computed(() => {
  const nn = n.value
  const c = col.value
  const fg = nn.colors.foreground
  const s: Record<string, string> = {
    [edge.value === "top" ? "top" : "bottom"]: offset.value + "px",
    right: (underBell.value ?? t.value.desktop.notify.marginPx) + "px",
    width: C.width + "px",
    fontSize: nn.fontSize + "px",
    lineHeight: lineH.value + "px",
    fontFamily: "var(--font-ui)",
    color: c.fg,
    "--meta": meta.value + "px",
    "--meta-line": Math.ceil(meta.value * 1.18 + 4) + "px",
    "--fg": fg,
    "--body": c.body,
    "--hover": c.hover,
    "--row-hover": rgba(fg, LADDER.hover / 255),
    "--row-focus": rgba(fg, LADDER.selected / 255),
    "--block": rgba(fg, BLOCK_ALPHA / 255),
    "--block-solid": block.value,
    "--urgent-tint": rgba(nn.colors.urgent, C.urgentTint / 255),
    "--urgent": urgent.value.fill,
    "--urgent-ink": urgent.value.ink,
    "--accent": nn.colors.accent,
    "--accent-on": contrastRatio(fg, nn.colors.accent) >= contrastRatio(nn.colors.surface, nn.colors.accent) ? fg : nn.colors.surface,
    "--track": mix(nn.colors.surface, fg, 46),
    // render.rs paint_switch: the off knob in the body ink when it reads at 4.5:1 on the track, else the foreground.
    "--knob": contrastRatio(c.body, mix(nn.colors.surface, fg, 46)) >= 4.5 ? c.body : fg,
    "--progress-track": contrastRatio(nn.colors.accent, nn.colors.dim) >= 3 ? nn.colors.dim : mix(nn.colors.surface, fg, 32),
    "--r": R.value + "px",
    "--r-block": blockRadius.value + "px",
    "--r-row": Math.min(C.focusRadius, R.value) + "px",
    "--r-tile": Math.min(C.group.tileRadius, R.value) + "px",
    "--r-btn": Math.min(C.button.radius, R.value) + "px",
    "--gap": C.gap + "px",
    "--title-weight": String(nn.titleWeight),
    "--edge": light.value ? "none" : `inset 0 1px 0 0 ${rgba("#ffffff", 22 / 255)}`,
    "--leave-ms": nn.motion === "none" ? "0ms" : nn.motionMs + "ms",
    "--leave-ease": easing.value,
    "--slide-out": C.leave.slide + "px",
  }
  if (variant.value !== "islands") {
    Object.assign(s, surface(nn.shadow, fill.value.alpha), cornerShape(t.value), {
      borderRadius: R.value + "px",
      padding: `${C.pad}px ${C.gap}px ${C.gap}px`,
    })
    // Frosted: the fill goes over the backdrop, inside the frost layer.
    if (frostStyle.value && s.background) {
      s["--frost-fill"] = s.background
      s.background = "transparent"
    }
  }
  if (nn.motion !== "none") {
    const dy = (edge.value === "top" ? -1 : 1) * C.slide
    s["--slide"] = dy + "px"
    s.animation = "center-in " + nn.motionMs + "ms " + easing.value + " both"
  }
  return s
})
const titleStyle = computed(() =>
  variant.value === "islands"
    ? { ...surface(n.value.shadow), ...cornerShape(t.value), borderRadius: R.value + "px", padding: `6px ${C.gap}px` }
    : { padding: `0 ${C.block.pad}px` },
)
function groupStyle(g: Group) {
  const nn = n.value
  const a = accent(g.app)
  const wash = nn.appAccent ? a.fill : null
  const critical = g.entries.some((e) => e.critical)
  const k = inks(wash, critical)
  const s: Record<string, string> = {
    "--tile": a.fill,
    "--tile-ink": a.ink,
    "--glow": rgba(a.fill, light.value ? 120 / 255 : 191 / 255),
    "--quiet": k.quiet,
    "--body-ink": k.body,
    "--primary": mix(nn.colors.surface, a.fill, LADDER.selected),
    "--wash": wash ? `linear-gradient(90deg, ${rgba(wash, WASH_ALPHA / 255)}, transparent ${WASH_REACH_PCT}%)` : "none",
  }
  if (variant.value === "islands") {
    const own = surface(nn.shadow) as Record<string, string>
    Object.assign(s, own, cornerShape(t.value), { borderRadius: R.value + "px" })
    // The wash over the card's own fill, as on a card in the stack.
    const under = own.background ?? own.backgroundColor
    if (wash && under) s.background = s["--wash"] + ", " + under
  }
  return s
}
/** A group's icon where the lab shows icons (native: found in the theme; a miss is the letter). */
const tileIcon = (g: Group) => (state.center.icons ? g.icon : undefined)
const collapsed = (app: string) => state.center.collapsed.includes(app)
const isFocus = (key: number | string) => state.center.focus === key
const isHover = (key: number, part: "go" | "dismiss") => state.center.hover?.key === key && state.center.hover.part === part
const CHEVRON = "M6 9l6 6 6-6"
const CLOSE = "M6 6 18 18M18 6 6 18"
// The do-not-disturb glyph: a crescent, fill only (scootnotify's center/render.rs twin).
const MOON = "M13.5 2.6C8.4 2.9 4.5 7 4.5 12C4.5 17.2 8.8 21.5 14 21.5C16.9 21.5 19.5 20.1 21.2 18C15.9 18.4 11.5 14.4 11.5 9C11.5 6.5 12.2 4.3 13.5 2.6Z"
const status = computed(() => {
  // Quiet hours (dnd_from/dnd_to) name their end; a manual switch says so.
  if (state.center.dnd) return { text: "Quiet hours until 07:00", held: unread.value }
  return null
})
</script>

<template>
  <div :ref="keepPanel" class="center" :class="[variant, edge]" :style="panelStyle" data-surface="notify-center" role="region" aria-label="Notification center">
    <div v-if="frostStyle" class="frost" aria-hidden="true"><div :style="frostStyle" /><i /></div>
    <header class="title" :style="titleStyle">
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
    <div v-if="!groups.length" class="empty">
      <span>No notifications</span>
    </div>
    <TransitionGroup name="group" tag="div" class="groups">
      <section v-for="g in groups" :key="g.app" class="group" :class="{ collapsed: collapsed(g.app) }" :style="groupStyle(g)">
        <span v-if="tileIcon(g)" class="tile pic" :style="{ background: tileIcon(g) }" />
        <span v-else class="tile">{{ g.app[0]!.toUpperCase() }}</span>
        <div class="head" :class="{ focus: isFocus(g.app) }">
          <span class="app">{{ g.app }}</span>
          <span v-if="g.entries.length > 1" class="n">{{ g.entries.length }}</span>
          <span class="spacer" />
          <span v-if="g.entries.length > 1 || collapsed(g.app)" class="icon chevron" aria-hidden="true">
            <svg viewBox="0 0 24 24" width="12" height="12" :style="{ transform: collapsed(g.app) ? 'rotate(-90deg)' : undefined }"><path :d="CHEVRON" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round" fill="none" /></svg>
          </span>
          <button type="button" class="icon hclear" aria-label="Clear group">
            <svg viewBox="0 0 24 24" width="10" height="10" aria-hidden="true"><path :d="CLOSE" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" fill="none" /></svg>
          </button>
        </div>
        <div v-if="collapsed(g.app)" class="peek">{{ oneLine(g.entries[0]!.summary) }}<template v-if="g.entries.length > 1"> · {{ g.entries.length - 1 }} more</template></div>
        <TransitionGroup v-else name="row" tag="div" class="rows">
          <div
            v-for="e in g.entries"
            :key="e.key"
            class="entry"
            :class="{ focus: isFocus(e.key), critical: e.critical, go: isHover(e.key, 'go'), off: isHover(e.key, 'dismiss') }"
          >
            <div class="summary">{{ oneLine(e.summary) }}</div>
            <div v-if="e.body" class="body">{{ bodyLines(e.body) }}</div>
            <div v-if="e.progress !== undefined" class="progress"><i :style="{ width: `${Math.min(100, e.progress)}%` }" /></div>
            <div v-if="e.actions" class="actions">
              <button v-for="(a, k) in e.actions" :key="a" type="button" class="btn" :class="{ primary: k === 0 }">{{ a }}</button>
            </div>
            <div class="meta">
              <b v-if="e.critical" class="badge">!</b>
              <i v-else-if="e.unread" class="dot" />
              <span class="when">{{ e.time }}</span>
              <span class="goto">Go to {{ g.app }} →</span>
            </div>
            <button type="button" class="dismiss" aria-label="Dismiss" @click="dismiss(e.key)">
              <svg viewBox="0 0 24 24" width="10" height="10" aria-hidden="true"><path :d="CLOSE" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" fill="none" /></svg>
            </button>
          </div>
        </TransitionGroup>
      </section>
    </TransitionGroup>
  </div>
</template>

<style scoped>
/* The frosted backdrop: under everything the panel draws, clipped to its shape. */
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
.frost > i {
  position: absolute;
  inset: 0;
  background: var(--frost-fill);
}
.center:not(.islands) {
  isolation: isolate;
}
.center {
  position: absolute;
  z-index: 36;
  box-sizing: border-box;
  display: flex;
  flex-direction: column;
}
.islands {
  gap: var(--gap);
}
.title {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  min-height: 28px;
}
.name {
  font-weight: 700;
}
.count {
  font-size: var(--meta);
  color: var(--body);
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
  background: var(--knob);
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
.empty {
  height: 72px;
  display: grid;
  place-items: center;
  color: var(--body);
}
.groups {
  display: flex;
  flex-direction: column;
  gap: var(--gap);
  margin-top: var(--gap);
}
.islands .groups {
  margin-top: 0;
}
/* A block: the panel's fill lifted, the app's wash, the lit top edge. */
.group {
  position: relative;
  display: grid;
  grid-template-columns: 36px minmax(0, 1fr);
  column-gap: 14px;
  /* The last entry's own 6 px pad makes the block's 12 below its text. */
  padding: 12px 12px 6px;
  border-radius: var(--r-block);
  background: var(--wash), var(--block);
  box-shadow: var(--edge);
}
.tile {
  grid-row: 1 / span 3;
  width: 36px;
  height: 36px;
  border-radius: var(--r-tile);
  display: grid;
  place-items: center;
  background: var(--tile);
  color: var(--tile-ink);
  font-weight: 700;
  box-shadow: 0 0 16px -4px var(--glow);
}
.head {
  height: 20px;
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: var(--meta);
  margin: 0 -6px;
  padding: 0 6px;
  border-radius: var(--r-row);
}
.head.focus {
  background: var(--row-focus);
}
.n {
  color: var(--quiet);
  font-variant-numeric: tabular-nums;
}
.icon {
  all: unset;
  width: 22px;
  height: 22px;
  display: grid;
  place-items: center;
  color: var(--quiet);
  border-radius: var(--r-tile);
}
.hclear {
  visibility: hidden;
  margin-right: -4px;
}
.head:hover .hclear,
.head.focus .hclear {
  visibility: visible;
}
.icon:hover {
  background: var(--row-hover);
  color: var(--fg);
}
.peek {
  grid-column: 2;
  height: 22px;
  line-height: 22px;
  color: var(--body-ink);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.rows {
  grid-column: 2;
  margin-top: 0;
}
.entry {
  position: relative;
  margin: 0 -6px;
  padding: 6px 6px;
  border-radius: var(--r-row);
}
.entry.critical {
  background: var(--urgent-tint);
}
.entry:hover,
.entry.go,
.entry.off {
  background: var(--row-hover);
}
.entry.critical:hover,
.entry.critical.go,
.entry.critical.off {
  background: linear-gradient(var(--row-hover), var(--row-hover)), var(--urgent-tint);
}
.entry.focus {
  background: var(--row-focus);
}
.summary {
  font-weight: var(--title-weight);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  padding-right: 22px;
}
.body {
  color: var(--body-ink);
  white-space: pre-line;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}
.progress {
  margin-top: 6px;
  height: 6px;
  border-radius: 3px;
  background: var(--progress-track);
  overflow: hidden;
}
.progress i {
  display: block;
  height: 100%;
  border-radius: 3px;
  background: var(--accent);
}
.actions {
  margin-top: 8px;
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
.meta {
  margin-top: 4px;
  min-height: var(--meta-line);
  line-height: var(--meta-line);
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: var(--meta);
  color: var(--quiet);
}
.dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--tile);
}
/* The critical "!" on its disc, parted from the urgent tint by the block's own color. */
.badge {
  width: 16px;
  height: 16px;
  border-radius: 50%;
  display: grid;
  place-items: center;
  background: var(--urgent);
  color: var(--urgent-ink);
  box-shadow: 0 0 0 2px var(--block-solid);
  font-size: 0.8em;
  line-height: 1;
}
.goto {
  display: none;
  color: var(--fg);
}
.entry:not(.off):hover .when,
.entry.go .when {
  display: none;
}
.entry:not(.off):hover .goto,
.entry.go .goto {
  display: inline;
}
.dismiss {
  all: unset;
  position: absolute;
  top: 3px;
  right: 2px;
  width: 22px;
  height: 22px;
  display: grid;
  place-items: center;
  color: var(--quiet);
  border-radius: var(--r-tile);
  visibility: hidden;
}
.entry:hover .dismiss,
.entry.go .dismiss,
.entry.off .dismiss,
.entry.focus .dismiss {
  visibility: visible;
}
.dismiss:hover,
.entry.off .dismiss {
  background: var(--row-hover);
  color: var(--fg);
}

/* Rail: one plain panel, each group joined by a spine in its color. */
.rail .group {
  background: none;
  box-shadow: none;
  padding: 0;
}
.rail .group::before {
  content: "";
  position: absolute;
  left: 17px;
  top: 40px;
  bottom: 4px;
  width: 2px;
  border-radius: 1px;
  background: var(--tile);
  opacity: 0.6;
}

/* Leaving: slide toward the near edge, fading; the rest close the gap once it is half out. */
.row-leave-active,
.group-leave-active {
  transition:
    transform var(--leave-ms) var(--leave-ease),
    opacity var(--leave-ms) var(--leave-ease);
  position: absolute;
  width: 100%;
}
.row-leave-to,
.group-leave-to {
  transform: translateX(var(--slide-out));
  opacity: 0;
}
.row-move,
.group-move {
  transition: transform var(--leave-ms) var(--leave-ease) calc(var(--leave-ms) / 2);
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
