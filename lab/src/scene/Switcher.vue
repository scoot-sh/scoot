<script setup lang="ts">
// The window switcher, held open (Alt+Tab past its 130 ms show delay):
// scootlaunch --switcher (src/scootlaunch/switcher.blood), with
// the geometry of switcher/model.rs (tokens/switcher.ts is the twin).
// Centered on the output; the launcher's panel chrome (fill, 2 px `focus`
// border, radius, shadow); one 180x174 card per window, most recent first,
// the previous window selected. A card: the window itself, small (its
// mocked app at the size it has on its workspace), with the icon tile in the
// app's color on a corner (letter from the app's name), the title at the launcher's font size
// cut with an ellipsis, and the position strip (workspace number in `dim`,
// one bar per column, the window's own in its app color). The selected card:
// the panel lifted 20/255 toward the ink, the app wash (cardWash), and a
// 2 px ring in the window's focus-ring color (tintedRing, as Window.vue).
import { computed } from "vue"
import { OUTPUTS, state } from "../state"
import { mix, rgba } from "../tokens/color"
import { appVars, clientOf } from "./client"
import { columnWidths, placeWindows, subjectSide, useStrip, type PlacedWindow } from "./strip"
import { appColor, tintedRing } from "../tokens/app-color"
import { ROW_RADIUS, WASH_REACH_PCT } from "../tokens/surface"
import {
  BAR_GAP,
  BAR_H,
  BAR_W,
  CARD_H,
  CARD_W,
  GAP,
  ICON,
  ICON_INSET,
  PAD,
  RING,
  SHOT_H,
  SHOT_LINE,
  SHOT_RADIUS,
  SHOT_W,
  TITLE_INSET,
  bars,
  cardWash,
  fit,
  fitted,
  lifted,
  panelSize,
  switcherCards,
  windowRange,
} from "../tokens/switcher"
import { surfaceStyle, useTheme } from "./theme"

const t = useTheme()

/** Every window, most recent first (switcherCards). */
const cards = computed(() => switcherCards(state.workspaces, state.activeWorkspace))

const selected = computed(() => Math.min(state.switcherSelected, Math.max(0, cards.value.length - 1)))
const range = computed(() => windowRange(cards.value.length, selected.value, fit(OUTPUTS[state.output].w)))
const shown = computed(() => cards.value.slice(range.value[0], range.value[1]).map((c, i) => ({ ...c, index: range.value[0] + i })))

/** Every window where its workspace has it: what its picture is of. */
const { area } = useStrip(t)
const placed = computed(() => {
  const all = new Map<string, PlacedWindow>()
  for (const ws of state.workspaces) {
    for (const w of placeWindows(ws, area.value, columnWidths(ws, area.value, t.value), t.value.desktop.layout.gap, subjectSide(t.value))) all.set(w.key, w)
  }
  return all
})

function shotOf(id: string) {
  const w = placed.value.get(id)
  if (!w) return null
  const size = fitted(w.rect.w, w.rect.h)
  return {
    model: w.model,
    focused: w.focused,
    w: w.rect.w,
    h: w.rect.h,
    frame: { width: `${size.w}px`, height: `${size.h}px`, borderRadius: `${SHOT_RADIUS}px` },
    page: { width: `${w.rect.w}px`, height: `${w.rect.h}px`, transform: `scale(${size.w / w.rect.w}, ${size.h / w.rect.h})`, ...appVars(t.value, null) },
    line: { borderRadius: `${SHOT_RADIUS}px`, boxShadow: `inset 0 0 0 1px ${rgba(t.value.launch.colors.foreground, SHOT_LINE / 255)}` },
  }
}

const panel = computed(() => {
  const l = t.value.launch
  const out = OUTPUTS[state.output]
  const size = panelSize(shown.value.length)
  return {
    left: `${Math.round((out.w - size.w) / 2)}px`,
    top: `${Math.round((out.h - size.h) / 2)}px`,
    width: `${size.w}px`,
    height: `${size.h}px`,
    padding: `${PAD}px`,
    gap: `${GAP}px`,
    borderRadius: `${l.radius}px`,
    fontFamily: `${l.font === t.value.r.fonts.ui ? "var(--font-ui)" : `"${l.font}", var(--font-ui)`}`,
    fontSize: `${l.fontSize}px`,
    // scootlaunch's `font-weight` (fonts.ui-weight), as on the launcher
    // panel: the title, the workspace number and the tile letter draw at it.
    fontWeight: String(l.fontWeight),
    color: l.colors.foreground,
    ...surfaceStyle(t.value, {
      fill: l.colors.surface,
      stops: l.fillStops,
      opacity: l.opacity,
      shadow: l.shadow,
      glowTint: l.colors.focus,
      border: { width: 2, color: l.colors.focus },
      surface: "launcher",
    }),
  }
})

const colorOf = (app: string) => {
  const l = t.value.launch
  return l.appAccent ? appColor(app, l.colors.surface, l.colors.foreground) : null
}

function cardStyle(card: { app: string; index: number }) {
  const l = t.value.launch
  const style: Record<string, string> = { width: `${CARD_W}px`, height: `${CARD_H}px`, borderRadius: `${ROW_RADIUS}px` }
  if (card.index !== selected.value) return style
  const base = lifted(l.colors.surface, l.colors.foreground)
  const wash = cardWash(colorOf(card.app), base, l.colors.foreground, CARD_W, TITLE_INSET)
  const c = t.value.comp
  style.background = `${wash ? `linear-gradient(90deg, ${rgba(wash.color, wash.alpha / 255)}, transparent ${WASH_REACH_PCT}%), ` : ""}${base}`
  style.boxShadow = `inset 0 0 0 ${RING}px ${tintedRing(c.activeColor, card.app, c.ringTint)}`
  return style
}

function tileStyle(app: string) {
  const l = t.value.launch
  const c = colorOf(app)
  return {
    width: `${ICON}px`,
    height: `${ICON}px`,
    left: `${ICON_INSET}px`,
    bottom: `${ICON_INSET}px`,
    borderRadius: `${Math.floor(ICON / 5)}px`,
    fontSize: `${Math.round(ICON * 0.72)}px`,
    background: c ? c.fill : l.colors.accent,
    color: c ? c.ink : l.colors.background,
  }
}

function strip(card: { app: string; column: number | null; columns: number }) {
  const l = t.value.launch
  const b = bars(card.column, card.columns)
  const lit = colorOf(card.app)?.fill ?? l.colors.focus
  const quiet = mix(l.colors.surface, l.colors.dim, 140)
  return Array.from({ length: b.count }, (_, i) => ({ background: i === b.lit ? lit : quiet }))
}

/** The floating dot: as tall as a bar, centred over the bars, 2 px above them, in the lit bar's color. */
function floatDot(app: string) {
  return {
    width: `${BAR_H}px`,
    height: `${BAR_H}px`,
    borderRadius: `${BAR_H / 2}px`,
    top: `${-(BAR_H + 2)}px`,
    left: `calc(50% - ${Math.floor(BAR_H / 2)}px)`,
    background: colorOf(app)?.fill ?? t.value.launch.colors.focus,
  }
}

/** The tile letter: the first letter or digit of the app's name, uppercased (icons.rs tile_letter). */
const letter = (app: string) => (app.match(/[\p{L}\p{N}]/u)?.[0] ?? "?").toUpperCase()
</script>

<template>
  <div class="switcher" data-surface="switcher" :style="panel">
    <div v-for="card in shown" :key="card.id" class="card" :style="cardStyle(card)">
      <div class="shot" :style="{ width: `${SHOT_W}px`, height: `${SHOT_H}px`, marginTop: `${TITLE_INSET}px` }">
        <div v-for="shot in [shotOf(card.id)]" :key="card.id" class="picture" :style="shot?.frame">
          <div v-if="shot" class="page" :style="shot.page" inert aria-hidden="true">
            <component :is="clientOf(shot.model.kind)" :kind="shot.model.kind" :focused="shot.focused" :w="shot.w" :h="shot.h" :title="shot.model.title" />
          </div>
          <div v-if="shot" class="line" :style="shot.line" />
          <span class="tile" :style="tileStyle(card.app)">{{ letter(card.app) }}</span>
        </div>
      </div>
      <span class="title" :style="{ padding: `0 ${TITLE_INSET}px` }">{{ card.title }}</span>
      <span class="where">
        <span class="ws" :style="{ color: t.launch.colors.dim }">{{ card.workspace + 1 }}</span>
        <span class="bars" :style="{ gap: `${BAR_GAP}px` }">
          <i v-for="(bar, i) in strip(card)" :key="i" :style="{ ...bar, width: `${BAR_W}px`, height: `${BAR_H}px`, borderRadius: `${BAR_H / 2}px` }" />
          <!-- A floating window has no column: a small dot above the strip's middle says it floats over it (paint.rs). -->
          <b v-if="card.floating" class="float-dot" :style="floatDot(card.app)" />
        </span>
      </span>
    </div>
  </div>
</template>

<style scoped>
.switcher {
  position: absolute;
  box-sizing: border-box;
  display: flex;
  align-items: flex-start;
}
.card {
  flex: none;
  box-sizing: border-box;
  display: flex;
  flex-direction: column;
  align-items: center;
}
.shot {
  flex: none;
  display: grid;
  place-items: center;
}
.picture {
  position: relative;
  overflow: hidden;
}
.page {
  isolation: isolate;
  position: absolute;
  left: 0;
  top: 0;
  transform-origin: 0 0;
}
.line {
  position: absolute;
  inset: 0;
}
.tile {
  position: absolute;
  display: grid;
  place-items: center;
  flex: none;
  line-height: 1;
}
.title {
  margin-top: 10px;
  max-width: 100%;
  box-sizing: border-box;
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
  line-height: 1.5;
}
.where {
  margin-top: 6px;
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 0.85em;
}
.bars {
  position: relative;
  display: flex;
  align-items: center;
}
.float-dot {
  position: absolute;
  display: block;
}
.bars i {
  display: block;
}
</style>
