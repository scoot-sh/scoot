<script setup lang="ts">
// The pane: the twin of crates/scootlaunch/src/looks/paint.rs, at the
// positions geometry.ts (geometry.rs) gives. A header (title, count, the
// filter field, the key hints), then one column per shown look: its
// miniature, its name (Current on the look the picker opened on), two lines
// of description, and its first wallpapers (the focused column's scrolled
// to its focused wallpaper). The focused column carries a lift and a 2 px
// accent ring; its focused wallpaper row the selected fill.
//
// For assistive tech the strip is a listbox of looks (lab chrome, nothing
// drawn): it takes focus when the picker opens, names the focused look with
// aria-activedescendant, and a status line says which wallpaper it wears.
// The keys stay the picker's own (control.ts pickerKey), as natively.
import { computed, onBeforeUnmount, onMounted, ref, useId } from "vue"
import { state } from "../../state"
import { PAD } from "../../tokens/surface"
import Backdrop from "./Backdrop.vue"
import LookThumb from "./LookThumb.vue"
import { focusLook, focusWallpaper, keepPicker } from "./control"
import {
  BODY_PX,
  CHIP_GAP,
  CHIP_H,
  CHIP_LABEL_GAP,
  CHIP_PAD,
  CHIP_RADIUS,
  COL_PAD,
  COUNT_X,
  HEAD_H,
  HINT_GAP,
  HINTS,
  KBD_PX,
  LINE_H,
  MINI_H,
  MINI_W,
  NAME_H,
  NAME_PX,
  ROW_H,
  TITLE_PX,
  columnX,
  descY,
  field,
  nameY,
  rowY,
  thumbY,
  type Geometry,
} from "./geometry"
import { allLooks, clampIndex, filtered, wallpapersFor } from "./model"

const props = defineProps<{ g: Geometry; pane: { x: number; y: number }; tint: number; rin: number }>()
const looks = computed(() => filtered(state.picker.query))
const focus = computed(() => clampIndex(state.picker.focus, looks.value.length))
const original = computed(() => state.picker.original?.look ?? null)
const count = computed(() => {
  const n = looks.value.length
  const at = n ? focus.value + 1 : 0
  return n < allLooks().length ? `${at} / ${n} of ${allLooks().length}` : `${at} / ${n}`
})
const rowsOf = (i: number) => {
  const l = looks.value[i]!
  const walls = wallpapersFor(l)
  const first = i === focus.value ? props.g.firstRow : 0
  return walls.slice(first, first + props.g.rows).map((w, r) => ({ w, k: first + r, r }))
}
const f = computed(() => field(props.g))
const uid = useId()
const optionId = (i: number) => `${uid}-look-${i}`
const wallTitle = computed(() => {
  const l = looks.value[focus.value]
  if (!l) return ""
  const w = wallpapersFor(l)[clampIndex(state.picker.wallpaper, wallpapersFor(l).length)]
  return !w || state.picker.wallpaper === 0 ? "Own wallpaper" : w.title
})
/** The status line: the focused look's name comes from the listbox, its wallpaper from here. */
const said = computed(() => (looks.value.length ? `Wallpaper: ${wallTitle.value}` : `No look matches ${state.picker.query}`))
// Focus moves in on open and back to where it was on close. With two
// desktops (compare) both draw a picker: only the first takes focus.
const strip = ref<HTMLElement | null>(null)
let before: HTMLElement | null = null
onMounted(() => {
  const active = document.activeElement
  if (active instanceof HTMLElement && active.closest("[data-surface='picker']")) return
  before = active instanceof HTMLElement ? active : null
  strip.value?.focus({ preventScroll: true })
})
onBeforeUnmount(() => {
  const active = document.activeElement
  if (before?.isConnected && (!active || active === document.body || strip.value?.contains(active))) before.focus({ preventScroll: true })
})
const wornFor = (i: number) => (i === focus.value && state.picker.wallpaper > 0 ? wallpapersFor(looks.value[i]!)[state.picker.wallpaper] ?? null : null)
const px = (v: number) => `${v}px`
</script>

<template>
  <div class="pane" :style="{ left: px(pane.x), top: px(pane.y), width: px(g.width), height: px(g.height) }">
    <p class="l-sr-only" role="status" aria-label="Picker wallpaper">{{ said }}</p>
    <Backdrop :x="pane.x" :y="pane.y" :tint="tint / 255" />
    <div class="ring" />
    <span class="title" :style="{ left: px(PAD + 4), top: px(PAD), height: px(HEAD_H), fontSize: px(TITLE_PX) }">Looks</span>
    <span class="count" :style="{ left: px(PAD + COUNT_X), top: px(PAD), height: px(HEAD_H), fontSize: px(BODY_PX) }">{{ count }}</span>
    <div class="field" :class="{ typed: !!state.picker.query }" data-picker="query" :style="{ left: px(f.x), top: px(f.y), width: px(f.w), height: px(f.h), fontSize: px(BODY_PX + 1) }">
      <span>{{ state.picker.query || "Type to filter" }}</span><i v-if="state.picker.query" class="caret" />
    </div>
    <div class="hints" :style="{ right: px(PAD + 4), top: px(PAD), height: px(HEAD_H), gap: px(HINT_GAP) }">
      <span v-for="([keys, label], n) in HINTS" :key="n" class="hint">
        <kbd v-for="key in keys" :key="key" :style="{ height: px(CHIP_H), padding: `0 ${px(CHIP_PAD)}`, marginRight: px(CHIP_GAP), borderRadius: px(CHIP_RADIUS), fontSize: px(KBD_PX) }">{{ key }}</kbd>
        <em :style="{ marginLeft: px(CHIP_LABEL_GAP - CHIP_GAP), fontSize: px(BODY_PX) }">{{ label }}</em>
      </span>
    </div>
    <div
      ref="strip"
      class="strip"
      role="listbox"
      aria-label="Looks"
      aria-orientation="horizontal"
      tabindex="-1"
      :aria-activedescendant="looks.length ? optionId(focus) : undefined"
      :style="{ left: px(PAD), top: px(g.stripY), width: px(g.width - 2 * PAD), height: px(g.colH) }"
    >
      <div
        v-for="(l, i) in looks"
        :id="optionId(i)"
        :key="l.name"
        class="col"
        role="option"
        :aria-selected="i === focus"
        :aria-describedby="`${optionId(i)}-desc`"
        :class="{ focus: i === focus }"
        :data-picker-look="l.name"
        :style="{ left: px(columnX(g, i) - PAD), width: px(g.colW), height: px(g.colH) }"
        @click="i === focus ? keepPicker() : focusLook(i)"
      >
        <!-- The option's name is its title (and Current); its description describes it; the wallpaper rows speak through the status line. -->
        <div class="frame" aria-hidden="true" :style="{ left: px(COL_PAD), top: px(thumbY(g) - g.stripY) }">
          <LookThumb :look="l" :wall="wornFor(i)" :w="g.thumbW" :h="g.thumbH" :radius="rin" />
        </div>
        <div class="name" :style="{ left: px(COL_PAD + 4), top: px(nameY(g) - g.stripY), height: px(NAME_H), width: px(g.colW - 2 * COL_PAD - 8), fontSize: px(NAME_PX) }">
          <span class="text">{{ l.title }}</span>
          <span v-if="original === l.name" class="current" :style="{ fontSize: px(KBD_PX) }">Current</span>
        </div>
        <div :id="`${optionId(i)}-desc`" class="desc" aria-hidden="true" :style="{ left: px(COL_PAD + 4), top: px(descY(g) - g.stripY), width: px(g.colW - 2 * COL_PAD - 8), fontSize: px(BODY_PX), lineHeight: px(LINE_H) }">{{ l.description }}</div>
        <div
          v-for="row in rowsOf(i)"
          :key="row.w.from"
          class="wall"
          aria-hidden="true"
          :class="{ on: i === focus && row.k === state.picker.wallpaper }"
          :data-picker-wallpaper="i === focus ? row.w.from : undefined"
          :style="{ left: px(COL_PAD), top: px(rowY(g, row.r) - g.stripY), width: px(g.colW - 2 * COL_PAD), height: px(ROW_H), fontSize: px(BODY_PX + 1) }"
          @click.stop="i === focus ? focusWallpaper(row.k) : (focusLook(i), focusWallpaper(row.k))"
        >
          <i class="mini" :style="{ width: px(MINI_W), height: px(MINI_H), ...(row.w.url ? { backgroundImage: `url(${JSON.stringify(row.w.url)})` } : { background: row.w.fill }) }" />
          <span>{{ row.k === 0 ? "Own wallpaper" : row.w.title }}</span>
        </div>
      </div>
      <div v-if="!looks.length" class="empty" aria-hidden="true" :style="{ top: px(Math.floor(g.colH / 3) - 10), fontSize: px(NAME_PX) }">No look matches “{{ state.picker.query }}”</div>
    </div>
  </div>
</template>

<style scoped>
.pane {
  position: absolute;
  border-radius: var(--pk-r);
  overflow: hidden;
  box-shadow: var(--pk-shadow);
}
.ring {
  position: absolute;
  inset: 0;
  border-radius: inherit;
  box-shadow: inset 0 0 0 1px var(--pk-hair);
  pointer-events: none;
  z-index: 2;
}
.title,
.count {
  position: absolute;
  display: flex;
  align-items: center;
  white-space: nowrap;
}
.title {
  font-weight: 700;
}
.count {
  color: var(--pk-quiet);
  font-variant-numeric: tabular-nums;
}
.field {
  position: absolute;
  box-sizing: border-box;
  display: flex;
  align-items: center;
  padding: 0 14px;
  border-radius: 999px;
  background: var(--pk-field);
  color: var(--pk-quiet);
  white-space: nowrap;
  overflow: hidden;
}
.field.typed {
  color: var(--pk-fg);
}
.caret {
  display: block;
  width: 2px;
  height: 15px;
  margin-left: 1px;
  background: var(--pk-accent);
}
.hints {
  position: absolute;
  display: flex;
  align-items: center;
  white-space: nowrap;
}
.hint {
  display: inline-flex;
  align-items: center;
}
kbd {
  font: inherit;
  box-sizing: border-box;
  display: inline-flex;
  align-items: center;
  background: var(--pk-field);
  color: var(--pk-fg);
}
kbd + em {
  margin-left: 0;
}
em {
  font-style: normal;
  color: var(--pk-quiet);
}
.strip {
  position: absolute;
  overflow: hidden;
}
/* The focused column's accent ring is the focus indicator, as natively. */
.strip:focus {
  outline: none;
}
.col {
  position: absolute;
  top: 0;
  box-sizing: border-box;
  border-radius: calc(var(--pk-r-in) + 6px);
  cursor: pointer;
}
.col.focus {
  background: var(--pk-lift);
  box-shadow: inset 0 0 0 2px var(--pk-accent);
}
.frame {
  position: absolute;
}
.frame :deep(.thumb) {
  box-shadow: inset 0 0 0 1px var(--pk-hair);
}
.frame :deep(.thumb)::after {
  content: "";
  position: absolute;
  inset: 0;
  border-radius: inherit;
  box-shadow: inset 0 0 0 1px var(--pk-hair);
}
.name {
  position: absolute;
  display: flex;
  align-items: center;
  gap: 8px;
  white-space: nowrap;
  overflow: hidden;
}
.name .text {
  overflow: hidden;
  text-overflow: ellipsis;
}
.col.focus .name .text {
  font-weight: 700;
}
.current {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  font-weight: 700;
}
.current::before {
  content: "";
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--pk-accent);
}
.desc {
  position: absolute;
  color: var(--pk-quiet);
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}
.wall {
  position: absolute;
  box-sizing: border-box;
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 0 8px 0 4px;
  border-radius: var(--pk-r-in);
  color: var(--pk-quiet);
  white-space: nowrap;
  overflow: hidden;
}
.wall.on {
  background: var(--pk-sel);
  color: var(--pk-fg);
  font-weight: 700;
}
.mini {
  display: block;
  flex: none;
  border-radius: 5px;
  background-size: cover;
  background-position: center;
}
.empty {
  position: absolute;
  left: 0;
  right: 0;
  text-align: center;
  color: var(--pk-quiet);
}
</style>
