<script setup lang="ts">
// scoot's settings window (src/scootsettings): pages at the left, one
// setting a row, and at the foot the file that every click is saved in. The
// sizes are those of src/scootsettings/frame.blood and the signs those of
// src/scootui/draw/glyph.blood. What is set is a sample of this page's own.
import { computed, reactive, ref } from "vue"
import { mix } from "../../tokens/color"
import { useTheme } from "../theme"

defineProps<{ kind: string; focused: boolean; w: number; h: number; title: string }>()

const SIGNS = {
  Displays: "M5 4H19A2 2 0 0 1 21 6V14.5A2 2 0 0 1 19 16.5H5A2 2 0 0 1 3 14.5V6A2 2 0 0 1 5 4ZM12 16.5V20M8 20H16",
  Touchpad: "M5.5 5H18.5A2.5 2.5 0 0 1 21 7.5V16.5A2.5 2.5 0 0 1 18.5 19H5.5A2.5 2.5 0 0 1 3 16.5V7.5A2.5 2.5 0 0 1 5.5 5ZM3 14.5H21M12 14.5V19",
  Mouse: "M12 3A6 6 0 0 1 18 9V15A6 6 0 0 1 6 15V9A6 6 0 0 1 12 3ZM12 7V10.5",
  Keyboard: "M4.5 6H19.5A2 2 0 0 1 21.5 8V16A2 2 0 0 1 19.5 18H4.5A2 2 0 0 1 2.5 16V8A2 2 0 0 1 4.5 6ZM6.3 10h.01M10.1 10h.01M13.9 10h.01M17.7 10h.01M8.5 14.6H15.5",
  down: "M7.5 10L12 14.5L16.5 10",
  up: "M7.5 14L12 9.5L16.5 14",
  check: "M5.6 12.6L9.8 16.8L18.4 7.6",
  plus: "M12 5.6V18.4M5.6 12H18.4",
  cross: "M7 7L17 17M17 7L7 17",
  lock: "M7.5 11H16.5A2 2 0 0 1 18.5 13V18A2 2 0 0 1 16.5 20H7.5A2 2 0 0 1 5.5 18V13A2 2 0 0 1 7.5 11ZM8.2 11V8.5A3.8 3.8 0 0 1 15.8 8.5V11",
  page: "M13.5 3.5H6V20.5H18V8L13.5 3.5V8H18",
}
const PAGES = ["Displays", "Touchpad", "Mouse", "Keyboard"] as const
type PageName = (typeof PAGES)[number]
type Row = {
  name: string
  hint?: string
  on?: boolean
  of?: string[]
  /** Side by side instead of in a list. */
  steps?: boolean
  at?: number
  level?: number
  ends?: [string, string]
  /** The key that the config sets: shown, and not to be changed here. */
  held?: string
  layout?: boolean
}
const FEEL = ["Usual", "Faster when you hurry", "Always the same"]
const GROUPS = reactive<Record<PageName, { head?: string; rows: Row[] }[]>>({
  Displays: [
    {
      head: "DP-1",
      rows: [
        { name: "Resolution", of: ["3840 × 2160", "2560 × 1440", "1920 × 1080"], at: 0 },
        { name: "Size of text and windows", of: ["100%", "125%", "150%", "200%"], steps: true, at: 2 },
      ],
    },
  ],
  Touchpad: [
    {
      head: "Clicking",
      rows: [
        { name: "Tap to click", on: true },
        { name: "Right click", of: ["Usual", "Lower right corner", "Two fingers"], at: 0 },
        { name: "Swap left and right buttons", on: false },
        { name: "Ignore the touchpad while typing", on: true },
      ],
    },
    {
      head: "Moving",
      rows: [
        { name: "Pointer speed", level: 0.6, ends: ["Slow", "Fast"] },
        { name: "Pointer acceleration", of: FEEL, at: 0 },
        { name: "Natural scrolling", on: true, held: "touchpad.natural_scroll" },
      ],
    },
    {
      head: "Swiping with three fingers",
      rows: [
        { name: "Up and down", of: ["Switch workspace", "Switch window", "Nothing"], at: 0 },
        { name: "Left and right", of: ["Switch column", "Nothing"], at: 0 },
      ],
    },
  ],
  Mouse: [
    {
      rows: [
        { name: "Pointer speed", level: 0.5, ends: ["Slow", "Fast"] },
        { name: "Pointer acceleration", of: FEEL, at: 0 },
        { name: "Natural scrolling", hint: "The page follows the wheel the other way round", on: false },
        { name: "Swap left and right buttons", on: false },
      ],
    },
  ],
  Keyboard: [
    {
      head: "Layouts",
      rows: [
        { name: "English (US)", hint: "First choice", layout: true },
        { name: "German", layout: true },
      ],
    },
    {
      head: "Typing",
      rows: [
        { name: "Key repeat speed", level: 0.3, ends: ["Slow", "Fast"] },
        { name: "Wait before repeating", level: 0.06, ends: ["Short", "Long"] },
      ],
    },
  ],
})
const page = ref<PageName>("Displays")
const open = ref<Row | null>(null)
const trial = ref(false)

function go(p: PageName) {
  page.value = p
  open.value = null
}
function choose(r: Row, i: number) {
  if (r.name === "Resolution" && r.at !== i) trial.value = true
  r.at = i
  open.value = null
}

// Cards stand out from the ground by a little of the words on a dark look, and by the
// look's own surface on a light one (src/scootsettings/look.blood, Look.panel).
const t = useTheme()
const ground = computed(() => {
  const { palette: p, polarity } = t.value.r
  return { "--ground": p.background, "--panel": polarity === "light" ? p.surface : mix(p.surface, p.foreground, 10) }
})
</script>

<template>
  <div class="settings" :style="ground" @click="open = null">
    <aside class="side">
      <div class="side-head">Settings</div>
      <div v-for="p in PAGES" :key="p" class="page" :data-on="p === page || undefined" :data-page="p" @click.stop="go(p)">
        <svg viewBox="0 0 24 24" width="18" height="18"><path :d="SIGNS[p]" /></svg>{{ p }}
      </div>
    </aside>
    <section class="main">
      <div class="scroll">
        <h1>{{ page }}</h1>
        <div v-if="page === 'Displays'" class="map">
          <div class="screen small"><b>eDP-1</b><span>2880 × 1800</span></div>
          <div class="screen big" data-on><b>DP-1</b><span>3840 × 2160</span></div>
          <p>Drag to match your desk</p>
        </div>
        <template v-for="(g, n) in GROUPS[page]" :key="`${page} ${n}`">
          <h2 v-if="g.head">{{ g.head }}</h2>
          <div class="card">
            <div v-for="(r, i) in g.rows" :key="r.name" class="row" :data-held="r.held ? true : undefined" :data-tall="r.held || r.hint ? true : undefined">
              <div class="what">
                <div>{{ r.name }}</div>
                <div v-if="r.held" class="hint"><svg viewBox="0 0 24 24" width="15" height="15"><path :d="SIGNS.lock" /></svg>Set in your Nix config, {{ r.held }}</div>
                <div v-else-if="r.hint" class="hint">{{ r.hint }}</div>
              </div>
              <div v-if="r.on !== undefined" class="switch" :data-on="r.on || undefined" @click="r.held || (r.on = !r.on)"><i /></div>
              <div v-else-if="r.steps" class="seg"><span v-for="(o, k) in r.of" :key="o" :data-on="k === r.at || undefined" @click="r.at = k">{{ o }}</span></div>
              <div v-else-if="r.of" class="pick" @click.stop="open = open === r ? null : r">
                {{ r.of[r.at!] }}<svg viewBox="0 0 24 24" width="18" height="18"><path :d="SIGNS.down" /></svg>
                <div v-if="open === r" class="list">
                  <div v-for="(o, k) in r.of" :key="o" :data-at="k === r.at || undefined" @click.stop="choose(r, k)"><svg viewBox="0 0 24 24" width="18" height="18"><path v-if="k === r.at" :d="SIGNS.check" /></svg>{{ o }}</div>
                </div>
              </div>
              <div v-else-if="r.level !== undefined" class="level"><span>{{ r.ends![0] }}</span><div class="rail"><i :style="{ width: `${r.level * 100}%` }" /><b :style="{ left: `${r.level * 100}%` }" /></div><span class="far">{{ r.ends![1] }}</span></div>
              <div v-else-if="r.layout" class="tools">
                <svg v-if="i > 0" viewBox="0 0 24 24" width="18" height="18"><path :d="SIGNS.up" /></svg>
                <svg viewBox="0 0 24 24" width="18" height="18"><path :d="SIGNS.cross" /></svg>
              </div>
            </div>
            <div v-if="g.head === 'Layouts'" class="row add"><svg viewBox="0 0 24 24" width="18" height="18"><path :d="SIGNS.plus" /></svg>Add a layout</div>
          </div>
        </template>
      </div>
      <div v-if="trial" class="ask">
        <span>Keep this resolution? It goes back in 15 seconds.</span>
        <div class="btn" @click="trial = false">Go back</div>
        <div class="btn main-btn" @click="trial = false">Keep</div>
      </div>
      <footer><svg viewBox="0 0 24 24" width="15" height="15"><path :d="SIGNS.page" /></svg>Saved in ~/dotfiles/scoot/settings.toml</footer>
    </section>
  </div>
</template>

<style scoped>
.settings {
  position: absolute;
  inset: 0;
  display: flex;
  overflow: hidden;
  color: var(--fg);
  font: 15px/1.35 var(--font-sans);
  background: var(--ground);
}
.side {
  width: 200px;
  flex: none;
  padding: 20px 12px 0;
  background: var(--panel);
}
.side-head {
  height: 24px;
  padding: 0 12px;
  margin-bottom: 16px;
  line-height: 24px;
  font-weight: 700;
  font-size: 17px;
}
.page {
  display: flex;
  align-items: center;
  gap: 12px;
  height: 40px;
  padding: 0 12px;
  margin-bottom: 2px;
  box-sizing: border-box;
  border-radius: 10px;
}
.page svg {
  color: var(--dim);
}
.page[data-on] {
  background: color-mix(in srgb, var(--accent) 18%, transparent);
  font-weight: 700;
}
.page[data-on] svg {
  color: var(--accent);
}
.main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
}
.scroll {
  flex: 1;
  min-height: 0;
  padding: 22px 32px 0;
  overflow: hidden;
}
h1 {
  margin: 0 0 14px;
  line-height: 32px;
  font-size: 24px;
  font-weight: 700;
}
h2 {
  margin: 20px 4px 8px;
  line-height: 20px;
  font-size: 14px;
  font-weight: 700;
  color: var(--dim);
}
h1 + h2 {
  margin-top: 4px;
}
.card {
  border-radius: 14px;
  background: var(--panel);
}
.row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 20px;
  height: 54px;
  padding: 0 18px;
  box-sizing: border-box;
}
.row + .row {
  box-shadow: inset 0 1px color-mix(in srgb, var(--fg) 7%, transparent);
}
.row[data-tall] {
  height: 62px;
}
.hint {
  display: flex;
  align-items: center;
  gap: 3px;
  margin-top: 2px;
  font-size: 13px;
  color: var(--dim);
}
svg {
  flex: none;
  fill: none;
  stroke: currentColor;
  stroke-width: 2.33;
  stroke-linecap: round;
  stroke-linejoin: round;
}
.hint svg,
footer svg {
  stroke-width: 2.8;
}
.switch {
  flex: none;
  width: 42px;
  height: 24px;
  border-radius: 12px;
  background: color-mix(in srgb, var(--fg) 22%, transparent);
  position: relative;
}
.switch i {
  position: absolute;
  top: 3px;
  left: 3px;
  width: 18px;
  height: 18px;
  border-radius: 50%;
  background: var(--fg);
}
.switch[data-on] {
  background: var(--accent);
}
.switch[data-on] i {
  left: 21px;
  background: var(--accent-fg);
}
.pick {
  display: flex;
  align-items: center;
  gap: 8px;
  position: relative;
  height: 34px;
  padding: 0 9px 0 14px;
  box-sizing: border-box;
  border-radius: 9px;
  background: color-mix(in srgb, var(--fg) 9%, transparent);
}
.row[data-held] .switch[data-on] {
  background: color-mix(in srgb, var(--accent) 47%, transparent);
}
.list {
  position: absolute;
  z-index: 1;
  top: 37px;
  right: 0;
  min-width: 200px;
  padding: 6px;
  box-sizing: border-box;
  border-radius: 12px;
  background: var(--panel);
  box-shadow:
    inset 0 0 0 1px color-mix(in srgb, var(--fg) 16%, transparent),
    0 8px 24px rgb(0 0 0 / 0.43);
  white-space: nowrap;
}
.list div {
  display: flex;
  align-items: center;
  gap: 6px;
  height: 34px;
  padding: 0 14px 0 8px;
  border-radius: 8px;
}
.list svg {
  color: var(--accent);
}
.list [data-at] {
  background: color-mix(in srgb, var(--accent) 18%, transparent);
  font-weight: 700;
}
.seg {
  display: flex;
  padding: 3px;
  border-radius: 10px;
  background: color-mix(in srgb, var(--fg) 9%, transparent);
}
.seg span {
  height: 30px;
  padding: 0 13px;
  line-height: 30px;
  border-radius: 7px;
}
.seg [data-on] {
  background: var(--accent);
  color: var(--accent-fg);
  font-weight: 700;
}
.level {
  display: flex;
  align-items: center;
  gap: 12px;
  font-size: 13px;
  color: var(--dim);
}
.rail {
  position: relative;
  width: 170px;
  height: 6px;
  border-radius: 3px;
  background: color-mix(in srgb, var(--fg) 18%, transparent);
}
.far {
  min-width: 33px;
}
.rail i {
  position: absolute;
  height: 100%;
  border-radius: 3px;
  background: var(--accent);
}
.rail b {
  position: absolute;
  top: -6px;
  width: 18px;
  height: 18px;
  margin-left: -9px;
  border-radius: 50%;
  background: var(--fg);
}
.tools {
  display: flex;
  gap: 16px;
  color: var(--dim);
}
.add {
  justify-content: flex-start;
  gap: 8px;
  padding-left: 16px;
  color: var(--accent);
}
.map {
  position: relative;
  height: 186px;
  display: flex;
  align-items: flex-end;
  justify-content: center;
  gap: 4px;
  padding-bottom: 38px;
  box-sizing: border-box;
  border-radius: 14px;
  background: var(--panel);
}
.map p {
  position: absolute;
  bottom: 9px;
  margin: 0;
  font-size: 13px;
  color: var(--dim);
}
.screen {
  display: grid;
  place-content: center;
  text-align: center;
  border-radius: 8px;
  font-size: 13px;
  background: color-mix(in srgb, var(--fg) 12%, transparent);
}
.small {
  width: 130px;
  height: 82px;
}
.big {
  width: 224px;
  height: 126px;
}
.screen[data-on] {
  background: var(--accent);
  color: var(--accent-fg);
}
.ask {
  display: flex;
  align-items: center;
  gap: 8px;
  height: 50px;
  margin: 8px 32px 2px;
  padding: 0 10px 0 18px;
  box-sizing: border-box;
  border-radius: 12px;
  background: color-mix(in srgb, var(--accent) 16%, var(--panel));
}
.ask span {
  flex: 1;
}
.btn {
  height: 32px;
  padding: 0 16px;
  line-height: 32px;
  border-radius: 8px;
  background: color-mix(in srgb, var(--fg) 12%, transparent);
}
.main-btn {
  background: var(--accent);
  color: var(--accent-fg);
  font-weight: 700;
}
footer {
  display: flex;
  align-items: center;
  gap: 5px;
  height: 42px;
  padding: 0 34px;
  font-size: 13px;
  color: var(--dim);
}
</style>
