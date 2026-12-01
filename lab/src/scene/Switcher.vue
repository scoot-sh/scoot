<script setup lang="ts">
// The window switcher, held open (Alt+Tab past its 130 ms show delay):
// scootlaunch --switcher (crates/scootlaunch/src/switcher/paint.rs), with
// the geometry of switcher/model.rs (tokens/switcher.ts is the twin).
// Centered on the output; the launcher's panel chrome (fill, 2 px `focus`
// border, radius, shadow); one 136x136 card per window, most recent first,
// the previous window selected. A card: the 56 px icon tile in the app's
// color (letter from the app's name), the title at the launcher's font size
// cut with an ellipsis, and the position strip (workspace number in `dim`,
// one bar per column, the window's own in its app color). The selected card:
// the panel lifted 20/255 toward the ink, the app wash (cardWash), and a
// 2 px ring in the window's focus-ring color (tintedRing, as Window.vue).
import { computed } from "vue"
import { OUTPUTS, state } from "../state"
import { mix, rgba } from "../tokens/color"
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
  ICON_TOP,
  PAD,
  RING,
  TITLE_INSET,
  bars,
  cardWash,
  fit,
  lifted,
  panelSize,
  windowRange,
} from "../tokens/switcher"
import { surfaceStyle, useTheme } from "./theme"

const t = useTheme()

/** Every window, most recent first: the active workspace's focused window, the rest of its strip, then the other workspaces'. */
const cards = computed(() => {
  const out: { id: string; app: string; title: string; workspace: number; column: number; columns: number }[] = []
  const order = [state.activeWorkspace, ...state.workspaces.map((_, i) => i).filter((i) => i !== state.activeWorkspace)]
  for (const wi of order) {
    const ws = state.workspaces[wi]!
    const cols = ws.columns.map((c, ci) => ({ c, ci }))
    const first = wi === state.activeWorkspace ? [cols[ws.focused], ...cols.filter((x) => x.ci !== ws.focused)] : cols
    for (const entry of first) {
      if (!entry) continue
      for (const w of entry.c.windows) out.push({ id: w.id, app: w.app, title: w.title, workspace: wi, column: entry.ci, columns: ws.columns.length })
    }
  }
  return out
})

const selected = computed(() => Math.min(state.switcherSelected, Math.max(0, cards.value.length - 1)))
const range = computed(() => windowRange(cards.value.length, selected.value, fit(OUTPUTS[state.output].w)))
const shown = computed(() => cards.value.slice(range.value[0], range.value[1]).map((c, i) => ({ ...c, index: range.value[0] + i })))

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
    marginTop: `${ICON_TOP}px`,
    borderRadius: `${Math.floor(ICON / 5)}px`,
    fontSize: `${Math.round(ICON * 0.72)}px`,
    background: c ? c.fill : l.colors.accent,
    color: c ? c.ink : l.colors.background,
  }
}

function strip(card: { app: string; column: number; columns: number }) {
  const l = t.value.launch
  const b = bars(card.column, card.columns)
  const lit = colorOf(card.app)?.fill ?? l.colors.focus
  const quiet = mix(l.colors.surface, l.colors.dim, 140)
  return Array.from({ length: b.count }, (_, i) => ({ background: i === b.lit ? lit : quiet }))
}

/** The tile letter: the first letter or digit of the app's name, uppercased (icons.rs tile_letter). */
const letter = (app: string) => (app.match(/[\p{L}\p{N}]/u)?.[0] ?? "?").toUpperCase()
</script>

<template>
  <div class="switcher" data-surface="switcher" :style="panel">
    <div v-for="card in shown" :key="card.id" class="card" :style="cardStyle(card)">
      <span class="tile" :style="tileStyle(card.app)">{{ letter(card.app) }}</span>
      <span class="title" :style="{ padding: `0 ${TITLE_INSET}px` }">{{ card.title }}</span>
      <span class="where">
        <span class="ws" :style="{ color: t.launch.colors.dim }">{{ card.workspace + 1 }}</span>
        <span class="bars" :style="{ gap: `${BAR_GAP}px` }">
          <i v-for="(bar, i) in strip(card)" :key="i" :style="{ ...bar, width: `${BAR_W}px`, height: `${BAR_H}px`, borderRadius: `${BAR_H / 2}px` }" />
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
.tile {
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
  display: flex;
  align-items: center;
}
.bars i {
  display: block;
}
</style>
