<script setup lang="ts">
// scootlaunch's apps panel (src/scootlaunch/layout.blood):
// width = width_em·em, rows shown (min 3), the top kept where a full-height
// panel's top would be; border 2 px `focus`; pad = max(round(.75em),
// ceil(.3·radius)); gap = round(.4em); row = ceil(1.75em); icon =
// round(1.2em); icon gap = round(.5em); highlight radius = min(radius,
// row/2); lead = max(round(.6em), ceil(radius/2)). Selected row =
// `selection` fill with `selection-text`; matches in `match` (contrast rule
// on the selected row); letter tiles where an app has no icon, in the app's
// own color (app-color.ts, the twin of scoot-look app_color.rs) with the
// app's wash across the selected row (look.rs Look::row_wash), both behind
// `app-accent` (default on). Opens by scaling from 0.96 with a fade on the
// look's motion. A typed sum is answered in a first row of its own; open
// windows, and lock, log out and the like, are found after the programs, and files last.
// After a colon emoji are found and nothing else.
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue"
import { Command, CommandEmpty, CommandInput, CommandItem, CommandItemText, CommandList } from "@ui-sdk/vue/command"
import { OUTPUTS, openTerminal, state } from "../state"
import { rgba } from "../tokens/color"
import { launcherSelection } from "./drawn"
import { emojiFor, isEmojiText } from "./emoji"
import { filesFor } from "./files"
import { SESSION, finds, holds } from "./session-rows"
import { sum } from "./sum"
import { cssEasing } from "./motion"
import { cornerShape, surfaceStyle, useTheme } from "./theme"
import { innerRadius } from "../tokens/lab-ext"
import { appColor, rowWash } from "../tokens/app-color"
import { WASH_REACH_PCT } from "../tokens/surface"

const t = useTheme()

const APPS = [
  "Foot",
  "Firefox",
  "Files",
  "Helix",
  "btop",
  "Calculator",
  "Calendar",
  "Camera",
  "Characters",
  "Clocks",
  "Color Picker",
  "Disk Usage",
  "Document Viewer",
  "Image Viewer",
  "Music",
  "Settings",
  "Text Editor",
  "Videos",
  "Weather",
  "Zed",
]

const L = computed(() => {
  const em = t.value.launch.fontSize
  const radius = t.value.launch.radius
  const border = 2
  const pad = Math.max(Math.round(0.75 * em), Math.ceil(0.3 * radius))
  const gap = Math.round(0.4 * em)
  const row = Math.ceil(1.75 * em)
  const icon = Math.min(Math.round(1.2 * em), row - 4)
  const iconGap = Math.round(0.5 * em)
  // gap:concentric-radii: field and rows sit border + pad inside the panel,
  // so their radius is the panel's minus that inset (scootlaunch today:
  // min(radius, row/2)).
  const concentric = t.value.fx("concentric-radii") && !!t.value.lab.concentric
  const hlRadius = concentric ? innerRadius(radius, border + pad, row, 4) : Math.min(radius, Math.floor(row / 2))
  const tileRadius = concentric ? innerRadius(hlRadius, Math.floor((row - icon) / 2), icon, 3) : 3
  const lead = Math.max(Math.round(0.6 * em), Math.ceil(radius / 2))
  const rows = t.value.desktop.launcher.rows
  const width = t.value.desktop.launcher.widthEm * em
  // gap:spotlight-launcher: a field 1.7 rows tall with 1.4x text.
  const spotlight = t.value.fx("spotlight-launcher") && t.value.lab["launcher-style"] === "spotlight"
  const field = spotlight ? Math.round(row * 1.7) : row
  const fullH = 2 * (border + pad) + field + row * rows + gap
  return { em, radius, border, pad, gap, row, field, spotlight, icon, iconGap, hlRadius, tileRadius, lead, rows, width, fullH }
})

const query = computed({ get: () => state.launcherQuery, set: (v: string) => (state.launcherQuery = v) })
const answer = computed(() => sum(state.launcherQuery))
const matches = computed(() => {
  const q = state.launcherQuery.toLowerCase()
  if (!q) return APPS.length
  if (isEmojiText(q)) return emoji.value.length
  return (answer.value ? 1 : 0) + APPS.filter((a) => finds(q, a)).length + windows.value.length + session.value.length + files.value.length
})
// Found only once something is typed, windows by title.
const windows = computed(() => {
  const q = state.launcherQuery
  if (!q || isEmojiText(q)) return []
  const all = state.workspaces.flatMap((w) => w.columns.flatMap((c) => c.windows))
  return all.filter((w) => holds(q, w.title, w.app)).sort((a, b) => a.title.localeCompare(b.title))
})
const session = computed(() => (state.launcherQuery && !isEmojiText(state.launcherQuery) ? SESSION.filter((s) => holds(state.launcherQuery, s.name, ...s.words)) : []))
const files = computed(() => (isEmojiText(state.launcherQuery) ? [] : filesFor(state.launcherQuery)))
const emoji = computed(() => emojiFor(state.launcherQuery))
const apps = computed(() => (isEmojiText(state.launcherQuery) ? [] : APPS))
// What ends the session or stops the machine waits 5 s for a second Return.
const armed = ref("")
let forget: ReturnType<typeof setTimeout> | undefined
watch(
  () => state.launcherQuery,
  () => (armed.value = ""),
)
const shown = computed(() => Math.max(3, Math.min(L.value.rows, matches.value)))

const panel = computed(() => {
  const l = L.value
  const s = t.value.launch
  const out = OUTPUTS[state.output]
  const h = 2 * (l.border + l.pad) + l.field + l.row * shown.value + l.gap
  const style: Record<string, string> = {
    left: `${Math.round((out.w - l.width) / 2)}px`,
    // Spotlight sits in the upper third; scootlaunch centers the full-height panel.
    top: `${l.spotlight ? Math.round(out.h * 0.2) : Math.round((out.h - l.fullH) / 2)}px`,
    "--field-h": `${l.field}px`,
    // scoot's shape language: inputs and status are capsules, content is a
    // rounded rect, so the Spotlight-style field is a capsule like the bar.
    "--field-shape": l.spotlight ? "round" : "var(--row-shape)",
    "--field-radius": l.spotlight ? `${Math.floor(l.field / 2)}px` : `${l.hlRadius}px`,
    "--field-size": l.spotlight ? "1.4em" : "1em",
    width: `${l.width}px`,
    height: `${h + (hints.value ? 30 : 0)}px`,
    borderRadius: `${l.radius}px`,
    padding: `${l.pad}px`,
    paddingBottom: `${l.pad + (hints.value ? 30 : 0)}px`,
    fontSize: `${l.em}px`,
    // scootlaunch's `font-weight` (fonts.ui-weight): the family's nearest face.
    fontWeight: String(t.value.launch.fontWeight),
    fontFamily: `${s.font === t.value.r.fonts.ui ? "var(--font-ui)" : `"${s.font}", var(--font-ui)`}`,
    color: s.colors.foreground,
    "--row": `${l.row}px`,
    "--gap": `${l.gap}px`,
    "--icon": `${l.icon}px`,
    "--icon-gap": `${l.iconGap}px`,
    "--hl-radius": `${l.hlRadius}px`,
    "--tile-radius": `${l.tileRadius}px`,
    // A filled field (gap:surface-levels) reads as an input without the ring.
    "--field-ring": t.value.fx("surface-levels") && t.value.lab["surface-2"] ? "0 0 0 0 transparent" : `0 0 0 2px ${s.colors.accent}`,
    "--lead": `${l.lead}px`,
    "--sel": s.colors.selection,
    "--sel-text": s.colors["selection-text"],
    "--match": s.colors.match,
    "--match-sel": selMatch.value.color,
    "--match-sel-bg": selMatch.value.bg,
    "--l-accent": s.colors.accent,
    "--l-bg": s.colors.background,
    "--l-dim": s.colors.dim,
    "--field": t.value.fx("surface-levels") && t.value.lab["surface-2"] ? t.value.lab["surface-2"] : "transparent",
    ...surfaceStyle(t.value, {
      fill: s.colors.surface,
      stops: s.fillStops,
      opacity: s.opacity,
      shadow: s.shadow,
      glowTint: s.colors.focus,
      border: { width: l.border, color: s.colors.focus },
      surface: "launcher",
    }),
  }
  if (s.motion !== "none") {
    style.animation = `launch-open ${s.motionMs}ms ${cssEasing(s.motion === "spring" ? "spring" : "ease-out", s.bounce)} both`
  }
  return style
})

// The selected row and its match ink (drawn.ts, which critique() scores
// too): native, `selection` with `selection-text`; under gap:alpha-states a
// foreground wash, with whichever text reaches 4.5:1 on the washed row.
const selection = computed(() => launcherSelection(t.value))
const selMatch = computed(() => selection.value.match)

const alphaSel = computed(() => {
  const th = t.value
  const a = th.fx("alpha-states") ? th.lab["state-alpha"] : undefined
  return a ? { "--sel": rgba(th.launch.colors.foreground, a), "--sel-text": selection.value.row.text } : {}
})

// Rows and field follow the panel's corner profile (gap:continuous-corners).
const rowShape = computed(() => ({ "--row-shape": cornerShape(t.value).cornerShape ?? "round" }))

// The app's own color (native, `app-accent`): the tile in it with its
// ink, and the app's wash across the selected row, as across its
// notification cards. The wash's strength is lowered until the row's ink
// still reads where the text begins (look.rs row_wash).
const colorOf = (app: string) => {
  const l = t.value.launch
  return l.appAccent ? appColor(app, l.colors.surface, l.colors.foreground) : null
}
const tileStyle = (app: string) => {
  const c = colorOf(app)
  return c ? { background: c.fill, color: c.ink } : undefined
}
const rowStyle = (app: string) => {
  const l = t.value.launch
  const textX = L.value.lead + L.value.icon + L.value.iconGap
  const wash = rowWash(colorOf(app), l.colors.selection, l.colors["selection-text"], L.value.width - 2 * (L.value.border + L.value.pad), textX)
  return wash ? { "--wash": `linear-gradient(90deg, ${rgba(wash.color, wash.alpha / 255)}, transparent ${WASH_REACH_PCT}%)` } : undefined
}

const scrim = computed(() => (t.value.fx("launcher-scrim") ? (t.value.lab.scrim ?? 0) : 0))
const hints = computed(() => t.value.fx("launcher-hints") && !!t.value.lab["launcher-hints"])

const input = ref<HTMLInputElement | null>(null)
// Focus goes back where it was (a Surface toggle, say) once the launcher
// closes, unless something else has taken it since.
let before: HTMLElement | null = null
onMounted(() => {
  before = document.activeElement instanceof HTMLElement ? document.activeElement : null
  nextTick(() => input.value?.focus({ preventScroll: true }))
})
onBeforeUnmount(() => {
  clearTimeout(forget)
  const now = document.activeElement
  if (before?.isConnected && (!now || now === document.body || now === input.value)) before.focus({ preventScroll: true })
})

function run(value: string) {
  const row = session.value.find((s) => s.name === value)
  if (row?.twice && armed.value !== value) {
    armed.value = value
    clearTimeout(forget)
    forget = setTimeout(() => (armed.value = ""), 5000)
    return
  }
  if (row?.name === "Lock") state.surfaces.lock = true
  const at = value.startsWith("win:") ? value.slice(4) : ""
  state.workspaces.forEach((w, i) =>
    w.columns.forEach((c, j) =>
      c.windows.forEach((win, k) => {
        if (win.id === at) [state.activeWorkspace, w.focused, c.focused] = [i, j, k]
      }),
    ),
  )
  state.surfaces.launcher = false
  state.launcherQuery = ""
  if (value === "Foot") openTerminal()
}
function close() {
  state.surfaces.launcher = false
  state.launcherQuery = ""
}
// scootlaunch holds the keyboard while it is open: Tab and Shift+Tab move
// the selection, as ArrowDown and ArrowUp do, and focus stays in the field
// (Esc closes). The field is never left without its focus.
function tabMoves(e: KeyboardEvent) {
  if (e.key !== "Tab" || e.ctrlKey || e.altKey || e.metaKey) return
  e.preventDefault()
  e.stopPropagation()
  e.target?.dispatchEvent(new KeyboardEvent("keydown", { key: e.shiftKey ? "ArrowUp" : "ArrowDown", bubbles: true, cancelable: true }))
}
</script>

<template>
  <div v-if="scrim" class="scrim" :style="{ background: `rgb(0 0 0 / ${scrim})` }" />
  <div class="launcher" :style="[panel, alphaSel, rowShape]" data-surface="launcher" @keydown.esc.stop="close">
    <Command v-model:query="query" class="cmd" auto-highlight loop @action="run">
      <div class="field">
        <svg v-if="L.spotlight" class="glass" viewBox="0 0 24 24" aria-hidden="true"><path d="M10 3a7 7 0 1 0 4.2 12.6l5.1 5.1 1.4-1.4-5.1-5.1A7 7 0 0 0 10 3Zm0 2a5 5 0 1 1 0 10 5 5 0 0 1 0-10Z" fill="currentColor" /></svg>
        <CommandInput
          :ref="(el: unknown) => (input = ((el as { $el?: HTMLInputElement })?.$el ?? el) as HTMLInputElement)"
          aria-label="Search applications"
          placeholder="Type to search"
          class="input"
          spellcheck="false"
          @keydown="tabMoves"
        />
      </div>
      <CommandList class="list">
        <CommandItem v-if="answer" :key="query" value="answer" :keywords="[query]" class="row">
          <span class="tile">=</span>
          <CommandItemText class="name">{{ answer }}</CommandItemText>
          <span class="kind">Enter copies</span>
        </CommandItem>
        <CommandItem v-for="app in apps" :key="app" :value="app" class="row" :class="{ own: !!tileStyle(app) }" :style="rowStyle(app)">
          <span class="tile" :style="tileStyle(app)">{{ app[0]!.toUpperCase() }}</span>
          <CommandItemText class="name">{{ app }}</CommandItemText>
          <span v-if="hints" class="kind">{{ app === "Foot" ? "Terminal" : "Application" }}</span>
        </CommandItem>
        <CommandItem v-for="w in windows" :key="w.id" :value="`win:${w.id}`" :keywords="[query]" class="row" :class="{ own: !!tileStyle(w.app) }" :style="rowStyle(w.app)">
          <span class="tile" :style="tileStyle(w.app)">{{ w.title[0]!.toUpperCase() }}</span>
          <CommandItemText class="name">{{ w.title }}</CommandItemText>
          <span class="kind">Window</span>
        </CommandItem>
        <CommandItem v-for="s in session" :key="s.name" :value="s.name" :keywords="[query]" class="row">
          <span class="tile">{{ s.name[0] }}</span>
          <CommandItemText class="name">{{ armed === s.name ? `${s.name}? Enter again` : s.name }}</CommandItemText>
          <span v-if="armed !== s.name" class="kind">{{ s.aside }}</span>
        </CommandItem>
        <CommandItem v-for="f in files" :key="`${f.folder}/${f.name}`" :value="`file:${f.folder}/${f.name}`" :keywords="[query]" class="row">
          <span class="tile">{{ f.name[0]!.toUpperCase() }}</span>
          <CommandItemText class="name">{{ f.name }}</CommandItemText>
          <span class="kind">{{ f.folder }}</span>
        </CommandItem>
        <CommandItem v-for="e in emoji" :key="e.emoji" :value="`emoji:${e.emoji}`" :keywords="[query]" class="row">
          <span class="emoji">{{ e.emoji }}</span>
          <CommandItemText class="name">{{ e.name }}</CommandItemText>
          <span class="kind chosen">Enter copies</span>
        </CommandItem>
      </CommandList>
      <CommandEmpty class="empty">{{ isEmojiText(query) ? "No emoji" : "No applications" }}</CommandEmpty>
    </Command>
    <div v-if="hints" class="hints">
      <span><kbd>↵</kbd> Open</span><span><kbd>Ctrl</kbd><kbd>↵</kbd> Run typed</span><span><kbd>Esc</kbd> Close</span>
    </div>
  </div>
</template>

<style scoped>
.scrim {
  position: absolute;
  inset: 0;
  z-index: 39;
}
.launcher {
  position: absolute;
  z-index: 40;
  box-sizing: border-box;
  overflow: hidden;
  line-height: 1;
  letter-spacing: var(--tracking);
}
.cmd {
  display: flex;
  flex-direction: column;
  height: 100%;
}
.glass {
  width: 1.3em;
  height: 1.3em;
  margin-left: var(--lead);
  margin-right: -0.4em;
  color: var(--l-dim);
  flex: none;
}
.field {
  font-size: var(--field-size);
  height: var(--field-h);
  flex: none;
  margin-bottom: var(--gap);
  border-radius: var(--field-radius);
  /* Always on, as natively: scootlaunch holds the keyboard while open, so
     its entry ring never depends on where the page's focus is. */
  box-shadow: var(--field-ring);
  background: var(--field);
  display: flex;
  align-items: center;
}
.input {
  all: unset;
  flex: 1;
  height: 100%;
  padding: 0 var(--lead);
  color: inherit;
  caret-color: var(--l-accent);
  font: inherit;
}
.input::placeholder {
  color: var(--l-dim);
  opacity: 1;
}
.list {
  flex: 1;
  overflow: hidden;
}
.row,
.tile {
  corner-shape: var(--row-shape);
}
.field {
  corner-shape: var(--field-shape);
}
.row {
  height: var(--row);
  display: flex;
  align-items: center;
  gap: var(--icon-gap);
  padding: 0 var(--lead);
  border-radius: var(--hl-radius);
  white-space: nowrap;
  transition: background var(--transition);
}
.row[data-highlighted] {
  background: var(--wash, linear-gradient(transparent, transparent)), var(--sel);
  color: var(--sel-text);
}
.tile {
  width: var(--icon);
  height: var(--icon);
  flex: none;
  display: grid;
  place-items: center;
  border-radius: var(--tile-radius);
  background: var(--l-accent);
  color: var(--l-bg);
  font-size: 0.72em;
  font-weight: 700;
}
/* As wide as the tile would be. */
.emoji {
  width: var(--icon);
  flex: none;
  text-align: center;
  font-size: calc(var(--icon) * 0.8);
  line-height: 1;
}
.row[data-highlighted]:not(.own) .tile {
  background: var(--sel-text);
  color: var(--sel);
}
.name {
  flex: 1;
  min-width: 0;
}
.kind {
  color: var(--l-dim);
  font-size: 0.85em;
  /* On the line of the name, as natively. */
  position: relative;
  top: 0.05em;
}
.row[data-highlighted] .kind {
  color: inherit;
}
/* Every row would say the same. */
.row:not([data-highlighted]) .chosen {
  display: none;
}
.name :deep(mark) {
  background: transparent;
  color: var(--match);
}
.row[data-highlighted] .name :deep(mark) {
  color: var(--match-sel);
  background: var(--match-sel-bg);
}
.empty {
  position: absolute;
  top: calc(var(--field-h) + var(--row) * 0.6 + var(--gap));
  left: 0;
  right: 0;
  padding: 0 calc(var(--lead) * 2);
  color: var(--l-dim);
}
.hints {
  position: absolute;
  bottom: 0;
  left: 0;
  right: 0;
  display: flex;
  gap: 18px;
  justify-content: flex-end;
  padding: 7px 14px;
  font-size: 0.82em;
  color: var(--l-dim);
  background: color-mix(in srgb, currentColor 4%, transparent);
  border-top: 1px solid color-mix(in srgb, currentColor 10%, transparent);
}
kbd {
  font: inherit;
  padding: 1px 5px;
  margin-right: 4px;
  border-radius: 4px;
  border: 1px solid color-mix(in srgb, currentColor 35%, transparent);
}
</style>

<style>
@keyframes launch-open {
  from {
    opacity: 0;
    transform: scale(0.96);
  }
}
</style>
