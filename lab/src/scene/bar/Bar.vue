<script setup lang="ts">
// scootbar: one layer-shell surface anchored to the top (or bottom) edge and
// both sides, inset by its margin; three sections (left packed from the
// left, right from the right, center centred); modules as icon + one space
// + text, each padded both sides; `separator` px lines in `dim` from ¼ to ¾
// of the height, centred in each `spacing` gap. A rounded bar starts its
// first module `radius − padding/2` in from the end.
// `bar.shape` (render/shape.rs): `islands` gives each section that shows
// something its own capsule (the bar's fill, radius, shadow), padded
// `radius − padding/2` at both ends, transparent between; `island` packs
// every section into one centred capsule, SECTION_GAP apart. `bar.chrome`:
// `chips` puts each module on a capsule in the ladder's hover step,
// CHIP_INSET in from the bar's edges, corners concentric with the bar's;
// `separators` draws the line in the ladder's hairline, at least 1 px.
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from "vue"
import { focusedWindow, state, focusWorkspace, workspace, type PopupKind } from "../../state"
import { minimap, minimapMark, minimapOutline } from "../layout"
import { useStrip } from "../strip"
import { contrastRatio, rgba, splitAlpha } from "../../tokens/color"
import { cssEasing } from "../motion"
import { surfaceStyle, useTheme } from "../theme"
import Icon from "../Icon.vue"
import BarPopup from "./BarPopup.vue"
import { ALL_MODULES, moduleView, type ModView } from "./modules"
import { appColor } from "../../tokens/app-color"
import { activities, initial, MOST_RINGS, ringRow, type Activity } from "../activities"
import { RING_TRACK_ALPHA } from "../../tokens/notify"
import { LADDER, SECTION_GAP, UNDERLINE, badgeHole, badgeMask, chipInset, chromeSpacing, pillSpan, separatorLine } from "./shape"

const t = useTheme()
const now = ref(new Date())
onMounted(() => setInterval(() => (now.value = new Date()), 30_000))

const clockText = computed(() => {
  if (state.clock) return state.clock
  const d = now.value
  const h = d.getHours() % 12 || 12
  return `${h}:${String(d.getMinutes()).padStart(2, "0")} ${d.getHours() < 12 ? "am" : "pm"}`
})

const layout = computed(() => {
  if (state.barLayout === "all") return ALL_MODULES
  const b = t.value.bar
  // The notification center mock needs its bell: placed first on the right
  // when the example bar has none (scootbar's [bell.notifications]).
  const right = state.center.bell && !b.right.includes("notifications") ? ["notifications", ...b.right] : b.right
  return { left: b.left, center: b.center, right }
})

const sections = computed(() => {
  const sample = {
    title: focusedWindow.value?.title ?? null,
    app: focusedWindow.value?.app ?? null,
    clock: clockText.value,
    look: t.value.r.name,
    volume: state.osdValue,
    showAll: state.barLayout === "all",
    unread: state.center.empty ? 0 : 3,
    dnd: state.center.dnd,
    agent: state.surfaces.agent ? "running the tests" : null,
    activities: activities(),
  }
  const views = (ids: string[]) =>
    ids.map((id) => moduleView(id, t.value.bar, sample, t.value.desktop.bar.networkText)).filter((m): m is ModView => m !== null)
  return { left: views(layout.value.left), center: views(layout.value.center), right: views(layout.value.right) }
})

// bar.shape: one centred capsule, or a capsule per section on a
// transparent bar.
const island = computed(() => t.value.bar.shape === "island")
const islands = computed(() => t.value.bar.shape === "islands")
const chips = computed(() => t.value.bar.chrome === "chips")
/** The spacing laid out between modules: the chrome keeps its gaps open. */
const spacing = computed(() => chromeSpacing(t.value.bar.spacing, t.value.bar.separator, t.value.bar.chrome))
/** The text line's height, as the minimap and the pill rows read it. */
const line = computed(() => Math.ceil(t.value.bar.fontSize * 1.2))
/** One island: whether a section gap (and, with a separator line, a line) comes before `side`. */
function sectionLead(side: "left" | "center" | "right"): boolean {
  if (!island.value || !sections.value[side].length) return false
  const order = ["left", "center", "right"] as const
  return order.slice(0, order.indexOf(side)).some((s) => sections.value[s].length > 0)
}

const surface = computed(() => {
  const b = t.value.bar
  return surfaceStyle(t.value, {
    fill: b.colors.background,
    stops: b.fillStops,
    opacity: b.opacity,
    shadow: b.shadow,
    glowTint: b.colors.accent,
    surface: "bar",
    capsule: b.radius * 2 >= b.height,
  })
})
const sectionStyle = (side: "left" | "center" | "right", count: number): Record<string, string> => {
  // One island pads its two ends only (the capsule's), never a section's.
  if (island.value) return {}
  const pad: Record<string, string> = side === "left" ? { paddingLeft: `${endInset.value}px` } : side === "right" ? { paddingRight: `${endInset.value}px` } : {}
  if (!islands.value) return pad
  if (!count) return { visibility: "hidden" }
  const r = `${t.value.bar.radius}px`
  return { ...surface.value, borderRadius: r, paddingLeft: `${endInset.value}px`, paddingRight: `${endInset.value}px` }
}

const barStyle = computed(() => {
  const b = t.value.bar
  const [mt, mr, mb, ml] = b.margin
  const s: Record<string, string> = {
    height: `${b.height}px`,
    borderRadius: `${b.radius}px`,
    fontSize: `${b.fontSize}px`,
    // scootbar's `bar.font-weight` (fonts.ui-weight): the family's nearest face.
    fontWeight: String(b.fontWeight),
    color: b.colors.foreground,
    "--bar-fg": b.colors.foreground,
    "--bar-bg": b.colors.background,
    "--bar-hover": b.colors.hover,
    "--bar-accent": b.colors.accent,
    "--bar-dim": b.colors.dim,
    "--bar-urgent": b.colors.urgent,
    // The bell badge's ink: the better of the bar's foreground and background on the accent.
    "--bar-accent-on": contrastRatio(b.colors.foreground, b.colors.accent) >= contrastRatio(b.colors.background, b.colors.accent) ? b.colors.foreground : b.colors.background,
    "--pad": `${b.padding}px`,
    "--spacing": `${spacing.value}px`,
    "--section-gap": `${SECTION_GAP}px`,
    // Chips: the ladder's hover step at rest, selected under the pointer.
    "--chip": rgba(b.colors.foreground, LADDER.hover / 255),
    "--chip-hover": rgba(b.colors.foreground, LADDER.selected / 255),
    "--chip-inset": `${chipInset(b.height, line.value)}px`,
    "--chip-radius": `${Math.max(0, b.radius - chipInset(b.height, line.value))}px`,
    ...(islands.value ? {} : surface.value),
  }
  if (b.edge === "top") s.top = `${mt}px`
  else s.bottom = `${mb}px`
  if (island.value) {
    // Centred on the bar between its margins, padded like a rounded bar's ends.
    s.left = `calc(${ml}px + (100% - ${ml + mr}px) / 2)`
    s.transform = "translateX(-50%)"
    s.paddingLeft = `${endInset.value}px`
    s.paddingRight = `${endInset.value}px`
  } else {
    s.left = `${ml}px`
    s.right = `${mr}px`
  }
  return s
})

const endInset = computed(() => {
  const b = t.value.bar
  return b.radius > 0 ? Math.max(0, b.radius - b.padding / 2) : 0
})

// --- workspaces ------------------------------------------------------------
const wsItems = computed(() => state.workspaces.map((_, i) => ({ n: i + 1, active: i === state.activeWorkspace })))
const wsPill = computed(() => {
  const b = t.value.bar
  return { shape: b.ws.pillShape, radius: b.ws.pillRadius, disc: b.ws.disc }
})
// pill.blood rows: the inset, cut back so the pill stays as tall as the line.
const pillRows = computed(() => {
  const b = t.value.bar
  return Math.min(b.ws.pillInset, Math.floor(Math.max(0, b.height - line.value) / 2))
})
const underline = computed(() => t.value.bar.ws.pillShape === "underline")
// The underline sits along the bottom of the pill's rows.
const ulineBottom = computed(() => {
  const b = t.value.bar
  // A chip's margins lift the module off the bar's edges; the rows do not move.
  return pillRows.value - (chips.value ? chipInset(b.height, line.value) : 0)
})

// --- column minimap (native: scootbar's `minimap` module) and agent chip ----
const strip = useStrip(t)
// scootbar's defaults (src/scootbar/minimap.blood): a 56 px
// capsule as tall as the workspaces pill, 3 px padding, 2 px between
// blocks, blocks at least 3 px wide, an overflow dot plus its gap at a
// clipped side, a 5 px outer radius, up to four stacked segments.
const MINI = { width: 56, pad: 3, gap: 2, minBlock: 3, radius: 5, segments: 4 }
/**
 * window_title/mod.rs dot_side and dot_room: a disc half the text size (at
 * least 2 px), then 0.45 em before the title.
 */
function appDot(fill: string) {
  const em = t.value.bar.fontSize
  const side = Math.max(2, Math.round(em * 0.5))
  return { width: `${side}px`, height: `${side}px`, background: fill, marginRight: `${em * 0.45}px` }
}
/** minimap/mod.rs UNFOCUSED_APP_ALPHA: an unfocused column's app color strength, out of 255. */
const UNFOCUSED_APP_ALPHA = 128
const mini = computed(() => {
  const th = t.value
  const ws = workspace.value
  const gap = th.desktop.layout.gap
  let x = 0
  const columns = strip.widths.value.map((width, i) => {
    const model = ws.columns[i]
    const app = model?.windows[model.focused]?.app ?? model?.windows[0]?.app ?? ""
    const column = { x, width, windows: model?.windows.length ?? 1, app }
    x += width + gap
    return column
  })
  const b = th.bar
  // The pill's rows: the inset, cut back so the capsule stays as tall as
  // the text line (as the workspaces pill does).
  const line = Math.ceil(b.fontSize * 1.2)
  const inset = Math.min(b.ws.pillInset, Math.floor(Math.max(0, b.height - line) / 2))
  const h = Math.max(1, b.height - 2 * inset)
  const inner = MINI.width - 2 * MINI.pad
  const plan = minimap(columns, columns.length ? ws.focused : null, ws.view, strip.area.value.w, {
    inner,
    gap: MINI.gap,
    minBlock: MINI.minBlock,
    hint: MINI.minBlock + MINI.gap,
  })
  const innerH = Math.max(1, h - 2 * MINI.pad)
  const radius = Math.min(MINI.radius, Math.floor(h / 2))
  const blockRadius = Math.max(1, radius - MINI.pad)
  // scootbar's `app-colors`: each column in its app's color (the focused
  // one whole, the others at half strength), the accent where no app reads;
  // with `app-colors = false` every column is plain and a mark is the accent.
  const tint = (app: string) => (b.minimapAppColors ? (appColor(app, b.colors.background, b.colors.foreground)?.fill ?? null) : null)
  // The hovered/focused notification's source column, when it is on this
  // workspace's strip: scootnotify sends the bar a window id (and the
  // card's app hue), and a source on another workspace or output marks
  // nothing here. The lab models the card's column directly; the center's
  // focused row wins while the panel is open, as the daemon's does.
  const source = state.surfaces.center && state.centerSource ? state.centerSource : state.notifySource
  const markColumn = minimapMark(source?.column, ws.columns.length, source?.workspace ?? state.activeWorkspace, state.activeWorkspace)
  const markFill = tint(source?.app ?? "") ?? b.colors.accent
  const rects = plan.blocks.flatMap((block) => {
    const focused = block.column === ws.focused
    const color = tint(columns[block.column]!.app)
    const n = Math.max(1, Math.min(columns[block.column]!.windows, MINI.segments, Math.floor((innerH + 1) / 3)))
    const each = Math.floor((innerH - (n - 1)) / n)
    return Array.from({ length: n }, (_, k) => {
      const y = MINI.pad + k * (each + 1)
      const rows = k === n - 1 ? MINI.pad + innerH - y : each
      const marked = block.column === markColumn
      // As native: the focused column keeps its focused fill (including a
      // configured active color); the mark lights another column.
      const fill = focused
        ? (color ?? b.colors.accent)
        : marked
          ? markFill
          : color
            ? rgba(color, UNFOCUSED_APP_ALPHA / 255)
            : rgba(b.colors.foreground, 0.22)
      return { key: `${block.column}-${k}`, x: MINI.pad + block.x, y, w: block.w, h: rows, focused, fill }
    })
  })
  const dot = Math.min(MINI.minBlock, innerH)
  const dots = [
    ...(plan.moreLeft ? [MINI.pad] : []),
    ...(plan.moreRight ? [MINI.pad + inner - dot] : []),
  ].map((dx) => ({ x: dx, y: MINI.pad + Math.floor((innerH - dot) / 2), d: dot }))
  // An empty workspace keeps the capsule's width with no outline.
  const outline = minimapOutline(columns.length)
    ? { x: plan.viewport.from, w: Math.min(MINI.width, plan.viewport.to - plan.viewport.from + 2 * MINI.pad) }
    : null
  return { width: MINI.width, h, radius, blockRadius, rects, dots, outline }
})
// scootbar's agent chip (src/scootbar/agent.blood), in the color scoot's
// `agent` event tells: its alpha goes unread, as natively.
const agentColor = computed(() => splitAlpha(t.value.comp.agentColor).hex)

// scootbar's rings (src/scootbar/painter.blood paint_rings): the value
// clockwise from the top in the app's color, the rest in the foreground at
// the progress ring's track, the app's letter inside.
const ring = computed(() => ringRow(t.value.bar.fontSize, t.value.bar.height))
function ringOf(a: Activity) {
  const c = t.value.bar.colors
  const { side, stroke } = ring.value
  const r = (side - stroke) / 2
  return { r, length: 2 * Math.PI * r, ink: appColor(a.app, c.background, c.foreground)?.fill ?? c.accent, letter: initial(a.app), title: `${a.summary}\n${a.app} ${a.value}%` }
}

// --- popup anchoring ---------------------------------------------------------
const HOST: Record<PopupKind, string[]> = {
  volume: ["volume"],
  network: ["network"],
  power: ["power"],
  looks: ["looks"],
  tray: ["tray"],
  tooltip: ["battery", "volume", "clock"],
}
const barEl = ref<HTMLElement | null>(null)
const modEls = reactive<Record<string, HTMLElement>>({})
const anchor = ref<{ x: number; edgeY: number } | null>(null)

function measure() {
  const bar = barEl.value
  const output = bar?.parentElement
  if (!bar || !output) return
  const oRect = output.getBoundingClientRect()
  const scale = oRect.width / output.offsetWidth || 1
  const host = HOST[state.popup].map((id) => modEls[id]).find(Boolean)
  const bRect = bar.getBoundingClientRect()
  const x = host
    ? (host.getBoundingClientRect().left + host.getBoundingClientRect().width / 2 - oRect.left) / scale
    : (bRect.right - oRect.left) / scale - 80
  const edgeY = t.value.bar.edge === "top" ? (bRect.bottom - oRect.top) / scale : (bRect.top - oRect.top) / scale
  anchor.value = { x, edgeY }
}
// Re-measure on anything that moves a module: popup, layout, output, and
// any look or desktop change (fonts, padding, radius shift the anchor).
// A second pass after layout settles catches web-font metric swaps.
function remeasure() {
  nextTick(() => {
    measure()
    if (typeof requestAnimationFrame !== "undefined") requestAnimationFrame(() => measure())
  })
}
watch(
  () => [state.surfaces.popup, state.popup, state.barLayout, state.output, t.value, sections.value],
  remeasure,
  { immediate: true, deep: true },
)
onMounted(() => nextTick(measure))

function setRef(id: string, el: unknown) {
  if (el instanceof HTMLElement) modEls[id] = el
  else delete modEls[id]
}

function onModule(m: ModView) {
  if (m.kind === "bell") {
    state.surfaces.center = !state.surfaces.center
    return
  }
  if (m.popup) {
    if (state.surfaces.popup && state.popup === m.popup) state.surfaces.popup = false
    else {
      state.popup = m.popup
      state.surfaces.popup = true
    }
  }
}

const iconSize = computed(() => Math.round(t.value.bar.fontSize))
// The badge's cutout: a hole in the bell icon around the badge, so the
// bar's fill or a chip shows through it, as scootbar cuts it.
function bellMask(label: string | number): Record<string, string> {
  const mask = badgeMask(badgeHole(t.value.bar.fontSize, iconSize.value, String(label)))
  return { maskImage: mask, webkitMaskImage: mask }
}
const sepStyle = computed(() => {
  const b = t.value.bar
  const sep = separatorLine(b.separator, b.chrome)
  if (sep.width <= 0) return null
  const color = sep.hairline ? rgba(b.colors.foreground, LADDER.hairline / 255) : b.colors.dim
  return { width: `${Math.min(sep.width, spacing.value)}px`, background: color }
})
// One island draws a line between its sections only for chrome = "separators".
const sectionSepStyle = computed(() => {
  const sep = separatorLine(t.value.bar.separator, t.value.bar.chrome)
  return sepStyle.value && t.value.bar.chrome === "separators" ? { ...sepStyle.value, width: `${sep.width}px` } : null
})
const clockFont = computed(() =>
  t.value.fx("display-font") && t.value.lab["display-font"] ? `"${t.value.lab["display-font"]}", var(--font-ui)` : undefined,
)
const entrance = computed(() => {
  const b = t.value.bar
  return b.motion === "none" ? null : { duration: b.motionMs, easing: cssEasing(b.motion === "spring" ? "spring" : "ease-out", b.bounce) }
})
// `workspaces.item-gap` spaces, clamped as scootbar clamps it (1 to
// MAX_ITEM_GAP, workspaces/mod.rs init).
const wsGap = computed(() => {
  const n = Math.round(t.value.bar.ws.itemGap)
  return " ".repeat(Number.isFinite(n) ? Math.min(8, Math.max(1, n)) : 3)
})
// What the font gives a number and the gap after it, as laid out: measured
// again when a web font arrives. Estimates until then.
const wsInk = reactive({ digit: 0, gap: 0 })
const wsSized = new Map<Element, "digit" | "gap">()
const wsObserver = typeof ResizeObserver === "undefined" ? null : new ResizeObserver((all) => {
  for (const e of all) {
    const key = wsSized.get(e.target)
    if (key) wsInk[key] = e.contentRect.width
  }
})
onBeforeUnmount(() => wsObserver?.disconnect())
function sized(key: "digit" | "gap", el: unknown) {
  for (const [was, k] of wsSized) {
    if (k !== key || was === el) continue
    wsObserver?.unobserve(was)
    wsSized.delete(was)
  }
  if (!(el instanceof HTMLElement) || wsSized.has(el)) return
  wsSized.set(el, key)
  wsObserver?.observe(el)
}
const wsRow = computed(() => {
  const b = t.value.bar
  const gap = wsGap.value.length
  const digit = wsInk.digit || b.fontSize * 0.6
  const space = (wsInk.gap || b.fontSize * 0.3 * gap) / gap
  const count = wsItems.value.length
  const tall = b.height - 2 * pillRows.value
  const wide = wsPill.value.shape === "circle" || wsPill.value.shape === "square"
  // pill.blood Row.room: `disc` widens the module, after its numbers.
  const room = wide && b.ws.disc && b.ws.display !== "dots" ? Math.max(0, tall - digit) : 0
  const width = count * digit + (count - 1) * gap * space + 2 * b.padding + room
  return { digit, space, gap, count, pad: b.padding, width, tall, wide, room }
})
const pillStyle = computed(() => {
  const r = wsRow.value
  const n = state.activeWorkspace
  const s = pillSpan(r, n)
  const from = r.pad + n * (r.digit + r.gap * r.space)
  const round = wsPill.value.shape === "circle" || wsPill.value.shape === "pill"
  return { left: `${s.lo - from}px`, width: `${s.hi - s.lo}px`, height: `${r.tall}px`, background: t.value.bar.ws.activeColor, borderRadius: round ? "999px" : `${wsPill.value.radius}px` }
})
defineExpose({ rgba })
</script>

<template>
  <div ref="barEl" class="bar" :class="{ island, islands, chips, 'has-radius': t.bar.radius > 0 }" :style="barStyle" data-surface="bar">
    <template v-for="side in (['left', 'center', 'right'] as const)" :key="side">
      <span v-if="sectionLead(side)" class="gap section-gap"><i v-if="sectionSepStyle" class="sep" :style="sectionSepStyle" /></span>
      <div class="section" :class="side" :style="sectionStyle(side, sections[side].length)">
        <template v-for="(m, i) in sections[side]" :key="m.id">
          <span v-if="i > 0" class="gap"><i v-if="sepStyle" class="sep" :style="sepStyle" /></span>
          <!-- workspaces -->
          <div
            v-if="m.kind === 'ws'"
            :ref="(el) => setRef(m.id, el)"
            class="module ws" :data-module="m.id"
            :class="[wsPill.shape, { dots: t.bar.ws.display === 'dots', underline }]"
            :style="{ margin: `0 ${t.bar.ws.margin}px`, paddingRight: `${wsRow.pad + wsRow.room}px` }"
          >
            <template v-for="(w, wi) in wsItems" :key="w.n">
            <!-- item-gap is that many spaces of the bar font, as natively
                 (scootbar writes them into the module's text). -->
            <span v-if="wi > 0" :ref="(el) => wi === 1 && sized('gap', el)" class="ws-gap" aria-hidden="true">{{ wsGap }}</span>
            <button
              :ref="(el) => wi === 0 && sized('digit', el)"
              type="button"
              class="ws-item"
              :class="{ active: w.active }"
              :aria-label="`Workspace ${w.n}`"
              :aria-pressed="w.active"
              @click="focusWorkspace(w.n - 1)"
            >
              <span
                v-if="w.active && !underline && t.bar.ws.display !== 'dots'"
                class="ws-pill"
                :style="pillStyle"
              />
              <span v-if="t.bar.ws.display === 'dots'" class="dot" :style="{ background: w.active ? t.bar.ws.activeColor : t.bar.colors.dim }" />
              <span v-else class="num" :style="{ color: underline ? (w.active ? t.bar.colors.foreground : t.bar.ws.inactiveColor) : w.active ? t.bar.colors.background : t.bar.ws.inactiveColor }">{{ w.n }}</span>
              <span v-if="underline && w.active" class="uline" :style="{ bottom: `${ulineBottom}px`, height: `${UNDERLINE}px` }" />
            </button>
            </template>
          </div>
          <!-- an agent at work -->
          <div v-else-if="m.kind === 'agent'" class="module agent" :data-module="m.id" role="img" :aria-label="m.text">
            <span class="agent-chip" :style="{ '--agent': agentColor, maxWidth: `${m.maxWidth}px` }"><i class="agent-dot" /><span class="text">{{ m.text }}</span></span>
          </div>
          <!-- work that goes on -->
          <div v-else-if="m.kind === 'activities'" class="module activities" :data-module="m.id" role="img" :aria-label="m.text" :style="{ '--ring-gap': `${ring.gap}px`, '--ring-letter': `${ring.letter}px`, '--ring-number': `${ring.number}px` }">
            <span v-for="(a, ai) in m.activities!.slice(0, MOST_RINGS)" :key="ai" class="activity" :title="ringOf(a).title" :style="{ width: `${ring.side}px`, height: `${ring.side}px` }">
              <svg :width="ring.side" :height="ring.side" aria-hidden="true">
                <circle :cx="ring.side / 2" :cy="ring.side / 2" :r="ringOf(a).r" fill="none" :stroke="t.bar.colors.foreground" :stroke-opacity="RING_TRACK_ALPHA / 255" :stroke-width="ring.stroke" />
                <circle
                  v-if="a.value > 0"
                  :cx="ring.side / 2"
                  :cy="ring.side / 2"
                  :r="ringOf(a).r"
                  fill="none"
                  :stroke="ringOf(a).ink"
                  :stroke-width="ring.stroke"
                  :stroke-dasharray="`${(ringOf(a).length * a.value) / 100} ${ringOf(a).length}`"
                  :transform="`rotate(-90 ${ring.side / 2} ${ring.side / 2})`"
                />
              </svg>
              <span class="letter">{{ ringOf(a).letter }}</span>
            </span>
            <span v-if="m.activities!.length > MOST_RINGS" class="more">+{{ m.activities!.length - MOST_RINGS }}</span>
          </div>
          <!-- column minimap -->
          <div v-else-if="m.kind === 'minimap'" :ref="(el) => setRef(m.id, el)" class="module minimap" :data-module="m.id" role="group" :aria-label="m.label">
            <svg class="mini" :width="mini.width" :height="mini.h" aria-label="Column minimap">
              <rect
                v-for="r in mini.rects"
                :key="r.key"
                :x="r.x"
                :y="r.y"
                :width="r.w"
                :height="r.h"
                :rx="mini.blockRadius"
                :fill="r.fill"
              />
              <circle v-for="(d, di) in mini.dots" :key="`dot-${di}`" :cx="d.x + d.d / 2" :cy="d.y + d.d / 2" :r="d.d / 2" :fill="t.bar.colors.dim" />
              <rect v-if="mini.outline" :x="mini.outline.x + 0.5" y="0.5" :width="mini.outline.w - 1" :height="mini.h - 1" :rx="mini.radius" fill="none" :stroke="t.bar.colors.dim" />
            </svg>
          </div>
          <!-- tray -->
          <button v-else-if="m.kind === 'tray'" :ref="(el) => setRef(m.id, el)" type="button" class="module tray bound" :data-module="m.id" :aria-label="m.label" @click="onModule(m)">
            <span class="tray-icon" style="background: linear-gradient(135deg, #4cc2ff, #2a6df4)" />
            <span class="tray-icon" style="background: linear-gradient(135deg, #8fd16a, #3c9a3a); border-radius: 50%" />
            <span class="tray-icon" style="background: linear-gradient(135deg, #ffb347, #e8671c)" />
          </button>
          <!-- the bell: an unread badge cut out of the bell's top right -->
          <button v-else-if="m.kind === 'bell'" :ref="(el) => setRef(m.id, el)" type="button" class="module bell bound" :data-module="m.id" :class="[m.cls, { open: state.surfaces.center }]" :aria-label="m.badge ? `${m.label} ${m.badge}` : m.label" @click="onModule(m)">
            <span class="bell-wrap" :style="{ width: iconSize + 'px', height: iconSize + 'px' }">
              <Icon :glyph="m.icon" :size="iconSize" :style="m.badge ? bellMask(m.badge) : undefined" />
              <span v-if="m.badge" class="badge" :class="{ urgent: m.badgeUrgent, quiet: m.cls === 'muted' }">{{ m.badge }}</span>
            </span>
          </button>
          <!-- everything else -->
          <component
            :is="m.binding ? 'button' : 'div'"
            v-else
            :ref="(el: unknown) => setRef(m.id, (el as { $el?: unknown })?.$el ?? el)"
            :type="m.binding ? 'button' : undefined"
            :role="m.binding ? undefined : 'group'"
            class="module"
            :data-module="m.id"
            :class="[m.cls, { bound: m.binding }]"
            :aria-label="m.text ? `${m.label} ${m.text}` : m.label"
            @click="onModule(m)"
          >
            <Icon v-if="m.icon" :glyph="m.icon" :size="iconSize" />
            <span v-if="m.dot" class="app-dot" :style="appDot(m.dot)" />
            <span v-if="m.text" class="text" :class="{ clock: m.id === 'clock' }" :style="{ maxWidth: m.maxWidth ? `${m.maxWidth}px` : undefined, fontFamily: m.id === 'clock' ? clockFont : undefined }">{{ m.text }}</span>
          </component>
        </template>
      </div>
    </template>
  </div>
  <BarPopup v-if="state.surfaces.popup && anchor" :kind="state.popup" :anchor="anchor" :entrance="entrance" />
</template>

<style scoped>
.bar {
  position: absolute;
  display: flex;
  align-items: stretch;
  z-index: 20;
  letter-spacing: var(--tracking);
  font-variant-numeric: var(--numeric);
  white-space: nowrap;
  line-height: 1;
}
.bar.island {
  width: max-content;
}
.section-gap {
  width: var(--section-gap);
}
.section {
  display: flex;
  align-items: stretch;
  min-width: 0;
}
.section.left {
  flex: 1 1 0;
  justify-content: flex-start;
}
.section.center {
  flex: 0 0 auto;
  justify-content: center;
}
.section.right {
  flex: 1 1 0;
  justify-content: flex-end;
}
.island .section {
  flex: 0 0 auto;
}
.bar.islands {
  display: grid;
  grid-template-columns: 1fr auto 1fr;
  background: none;
}
.islands .section {
  flex: none;
}
.islands .section.left {
  justify-self: start;
}
.islands .section.center {
  justify-self: center;
}
.islands .section.right {
  justify-self: end;
}
.gap {
  width: var(--spacing);
  flex: none;
  display: flex;
  align-items: center;
  justify-content: center;
}
.sep {
  display: block;
  height: 50%;
}
.module {
  all: unset;
  display: flex;
  align-items: center;
  gap: 0.6em;
  padding: 0 var(--pad);
  color: var(--bar-fg);
  transition: color var(--transition);
  min-width: 0;
}
.module.warn {
  color: var(--bar-accent);
}
.module.urgent {
  color: var(--bar-urgent);
}
.module.muted {
  color: var(--bar-dim);
}
.module.bound {
  cursor: default;
}
.module.bound:hover {
  color: var(--bar-hover);
}
/* Lab chrome, not scootbar's: keyboard focus on a module or workspace
   button, in the module's own ink (it reads on every bar, as the text
   does). Nothing draws until a key moves focus there. */
.module:focus-visible,
.ws-item:focus-visible {
  outline: 2px solid currentColor;
  outline-offset: -2px;
}
/* bar.chrome = "chips": each module on its own capsule. */
.chips .module {
  margin-block: var(--chip-inset);
  border-radius: var(--chip-radius);
  background: var(--chip);
}
.chips .module.bound:hover,
.chips .module.ws:hover {
  background: var(--chip-hover);
}
.text {
  overflow: hidden;
  text-overflow: ellipsis;
}
.ws {
  gap: 0;
}
.ws-item {
  all: unset;
  position: relative;
  display: grid;
  place-items: center;
  height: 100%;
  width: 1ch;
}
.ws-gap {
  white-space: pre;
}
/* The module also carries the shape name as a class (pill, circle, ...), so
   the inner shape is .ws-pill: a bare .pill matched the module itself and
   pulled a "pill" workspace module out of the bar flow. */
.ws-pill {
  position: absolute;
  top: 50%;
  translate: 0 -50%;
}
.num {
  position: relative;
  transition: color var(--transition);
}
.dot {
  width: 0.55em;
  height: 0.55em;
  border-radius: 50%;
}
/* pill-shape = "underline": as wide as the number plus a quarter of the
   padding each side, along the pill rows' bottom. */
.uline {
  position: absolute;
  left: 50%;
  translate: -50% 0;
  width: calc(1ch + var(--pad) / 2);
  background: var(--bar-accent);
}
.ws:hover .uline {
  background: var(--bar-hover);
}
.tray {
  gap: 0.5em;
}
.minimap {
  display: flex;
  align-items: center;
}
.mini {
  display: block;
  flex: none;
}
/* The chip is its own: `chips` chrome lays none under it. */
.chips .module.agent {
  background: none;
}
.agent-chip {
  box-sizing: border-box;
  min-width: 0;
  align-self: center;
  display: flex;
  align-items: center;
  gap: 0.5em;
  height: 66%;
  padding: 0 0.8em;
  border-radius: 999px;
  background: color-mix(in srgb, var(--agent) 18%, transparent);
  box-shadow: inset 0 0 0 1px color-mix(in srgb, var(--agent) 45%, transparent);
  color: var(--bar-fg);
  font-size: 0.92em;
}
/* Room for a "g": the box cuts what is past it. */
.agent-chip .text {
  line-height: 1.4;
}
.activities {
  display: flex;
  align-items: center;
  gap: var(--ring-gap);
}
.activity {
  position: relative;
  flex: none;
}
.activity svg {
  display: block;
}
.activity .letter {
  position: absolute;
  inset: 0;
  display: grid;
  place-items: center;
  font-size: var(--ring-letter);
}
.activities .more {
  font-size: var(--ring-number);
  font-variant-numeric: tabular-nums;
}
.agent-dot {
  flex: none;
  width: 0.5em;
  height: 0.5em;
  border-radius: 50%;
  background: var(--agent);
  box-shadow: 0 0 0 3px color-mix(in srgb, var(--agent) 30%, transparent);
}
.bell-wrap {
  position: relative;
  display: block;
}
.app-dot {
  flex: none;
  border-radius: 50%;
  align-self: center;
}
.badge {
  position: absolute;
  left: 52%;
  top: -22%;
  min-width: 0.62em;
  height: 1.02em;
  padding: 0 0.2em;
  border-radius: 999px;
  box-sizing: content-box;
  display: grid;
  place-items: center;
  font-size: 0.72em;
  line-height: 1;
  font-weight: 700;
  font-variant-numeric: tabular-nums;
  background: var(--bar-accent);
  color: var(--bar-accent-on);
}
.badge.urgent {
  background: var(--bar-urgent);
}
.badge.quiet {
  background: var(--bar-dim);
}
.tray-icon {
  width: 1em;
  height: 1em;
  border-radius: 3px;
}
</style>
