<script setup lang="ts">
// The lab's frame: the virtual desktop (or two, side by side) on a neutral
// canvas, frosted capsules floating over it for the look, output, fidelity
// and compare, a capsule of surface toggles below, and the editor sheet on
// the right.
import { computed, onBeforeUnmount, onMounted, ref } from "vue"
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/vue/select"
import { Switch, SwitchThumb } from "@ui-sdk/vue/switch"
import { SegmentedControl, SegmentedControlIndicator, SegmentedControlItem } from "@ui-sdk/vue/segmented-control"
import { Toggle } from "@ui-sdk/vue/toggle"
import { applyLook, applyPreset, drawnGaps, isModified, OUTPUTS, revertLook, state, SURFACES, type OutputKey, type PopupKind, type SurfaceKey } from "./state"
import { PRESET_ERRORS, PRESETS } from "./tokens/presets"
import { useSceneKeys, KEYMAP } from "./keyboard"
import Desktop from "./scene/Desktop.vue"
import EditorPanel from "./editor/EditorPanel.vue"
import PhotoPicker from "./photo/PhotoPicker.vue"
import { GREET_SCENARIOS, GREET_VARIANT_TITLES, GREET_VARIANTS, type GreetScenario, type GreetVariant } from "./greet"

useSceneKeys()
const editorOpen = ref(true)

const lookName = computed({
  get: () => state.basePreset,
  set: (v: string | null) => v && applyPreset(v),
})
const native = computed({
  get: () => state.fidelity === "native",
  set: (v: boolean) => (state.fidelity = v ? "native" : "aspirational"),
})
const comparing = computed({
  get: () => state.compare !== null,
  set: (v: boolean) => {
    if (!v) state.compare = null
    else {
      const other = PRESETS.find((p) => p.name !== state.basePreset)
      if (other) applyPreset(other.name, "b")
      else applyLook(state.look, "b")
    }
  },
})
const lookB = computed({
  get: () => state.compare?.basePreset ?? null,
  set: (v: string | null) => v && applyPreset(v, "b"),
})
const output = computed({ get: () => state.output, set: (v: string | null) => v && (state.output = v as OutputKey) })
const popupKind = computed({
  get: () => state.popup,
  set: (v: string | null) => {
    if (!v) return
    state.popup = v as PopupKind
    state.surfaces.popup = true
  },
})
// The greeter's direction and conversation state (src/greet.ts), shown while the greeter is on.
const greetVariant = computed({ get: () => state.greet.variant, set: (v: string | null) => v && (state.greet.variant = v as GreetVariant) })
const greetScenario = computed({ get: () => state.greet.scenario, set: (v: string | null) => v && (state.greet.scenario = v as GreetScenario) })
const greetList = computed({ get: () => state.greet.users === "list", set: (v: boolean) => (state.greet.users = v ? "list" : "typed") })
const SURFACE_LABEL: Record<SurfaceKey, string> = {
  wallpaper: "Wallpaper",
  windows: "Windows",
  bar: "Bar",
  popup: "Popup",
  launcher: "Launcher",
  switcher: "Window switcher",
  notifications: "Notifications",
  center: "Notification center",
  picker: "Look picker",
  osd: "OSD",
  lock: "Lock",
  greeter: "Greeter",
  agent: "Agent",
  authkit: "Auth kit",
}
// Compare: put A and B side by side or stacked, whichever draws them bigger.
const stagesEl = ref<HTMLElement | null>(null)
const stageSize = ref({ w: 1, h: 1 })
let ro: ResizeObserver | null = null
onMounted(() => {
  ro = new ResizeObserver(([e]) => e && (stageSize.value = { w: e.contentRect.width, h: e.contentRect.height }))
  if (stagesEl.value) ro.observe(stagesEl.value)
})
onBeforeUnmount(() => ro?.disconnect())
const stacked = computed(() => {
  const o = OUTPUTS[state.output]
  const { w, h } = stageSize.value
  const side = Math.min((w - 16) / 2 / o.w, (h - 30) / o.h)
  const stack = Math.min(w / o.w, (h - 76) / 2 / o.h)
  return stack > side
})
// The greeter is lab-only in either mode, so it always counts as a gap while it shows.
const drawn = computed(() => [...drawnGaps(state.look), ...(state.surfaces.greeter ? ["greeter"] : [])])
const modified = computed(() => PRESETS.some((x) => x.name === state.basePreset) && isModified())
const renamed = computed(() => state.look.name !== state.basePreset)
const basePresetTitle = computed(() => PRESETS.find((x) => x.name === state.basePreset)?.look.title ?? state.basePreset)
</script>

<template>
  <div class="app" :class="{ wide: !editorOpen }">
    <main class="canvas">
      <header class="top">
        <div class="l-capsule brand"><span class="mark" />scoot <span class="faint">design lab</span></div>
        <div class="l-capsule">
          <Select v-model="lookName">
            <SelectTrigger aria-label="Look" class="l-chip look-trigger">
              <span class="dot" :style="{ background: state.look.palette.accent }" />
              <!-- A generated or imported look under its own name, with the preset it started from. -->
              <span v-if="renamed" class="look-own">{{ state.look.title || state.look.name }}</span>
              <SelectValue v-else />
              <span v-if="renamed" class="edited">from {{ basePresetTitle }}</span>
              <span v-else-if="modified" class="edited">edited</span>
              <span class="l-chev">▾</span>
            </SelectTrigger>
            <SelectContent class="l-menu">
              <SelectItem v-for="p in PRESETS" :key="p.name" :value="p.name" class="l-menu-item">
                <span class="dot" :style="{ background: p.look.palette.accent }" />{{ p.look.title }}
              </SelectItem>
            </SelectContent>
          </Select>
        </div>
        <button v-if="modified" type="button" class="l-chip l-capsule-btn revert" aria-label="Revert look" @click="revertLook">Revert</button>
        <div class="l-capsule">
          <SegmentedControl v-model="output" aria-label="Output" class="seg">
            <SegmentedControlIndicator class="seg-ind" />
            <SegmentedControlItem value="1920x1080" class="l-chip">1920×1080</SegmentedControlItem>
            <SegmentedControlItem value="1280x800" class="l-chip">1280×800</SegmentedControlItem>
          </SegmentedControl>
        </div>
        <div class="l-capsule">
          <label class="l-chip l-plain">
            scoot-native only
            <Switch v-model:checked="native" aria-label="scoot-native only" class="l-switch"><SwitchThumb class="l-thumb" /></Switch>
          </label>
        </div>
        <div class="l-capsule">
          <label class="l-chip l-plain">
            Reduced motion
            <Switch v-model:checked="state.reducedMotion" aria-label="Reduced motion" class="l-switch"><SwitchThumb class="l-thumb" /></Switch>
          </label>
        </div>
        <div class="l-capsule">
          <label class="l-chip l-plain">
            Compare
            <Switch v-model:checked="comparing" aria-label="Compare" class="l-switch"><SwitchThumb class="l-thumb" /></Switch>
          </label>
          <Select v-if="comparing" v-model="lookB">
            <SelectTrigger aria-label="Look B" class="l-chip">
              <span class="dot" :style="{ background: state.compare?.look.palette.accent }" />
              <SelectValue />
              <span class="l-chev">▾</span>
            </SelectTrigger>
            <SelectContent class="l-menu">
              <SelectItem v-for="p in PRESETS" :key="p.name" :value="p.name" class="l-menu-item">
                <span class="dot" :style="{ background: p.look.palette.accent }" />{{ p.look.title }}
              </SelectItem>
            </SelectContent>
          </Select>
        </div>
        <!-- Named by its text ("Hide editor" or "Show editor"); aria-expanded says which. -->
        <button type="button" class="l-chip l-capsule-btn" :aria-expanded="editorOpen" :data-pressed="!editorOpen || undefined" @click="editorOpen = !editorOpen">{{ editorOpen ? "Hide editor" : "Show editor" }}</button>
        <div class="l-capsule surfaces">
          <Toggle
            v-for="s in SURFACES"
            :key="s"
            v-model:pressed="state.surfaces[s]"
            :aria-label="`Surface ${SURFACE_LABEL[s].toLowerCase()}`"
            class="l-chip"
          >
            {{ SURFACE_LABEL[s] }}
          </Toggle>
          <Select v-if="state.surfaces.popup" v-model="popupKind">
            <SelectTrigger aria-label="Popup kind" class="l-chip">
              <SelectValue /><span class="l-chev">▾</span>
            </SelectTrigger>
            <SelectContent class="l-menu">
              <SelectItem v-for="k in ['volume', 'network', 'power', 'looks', 'tray', 'tooltip']" :key="k" :value="k" class="l-menu-item">{{ k }}</SelectItem>
            </SelectContent>
          </Select>
          <template v-if="state.surfaces.greeter">
            <Select v-model="greetVariant">
              <SelectTrigger aria-label="Greeter direction" class="l-chip">
                <SelectValue /><span class="l-chev">▾</span>
              </SelectTrigger>
              <SelectContent class="l-menu">
                <SelectItem v-for="v in GREET_VARIANTS" :key="v" :value="v" class="l-menu-item">{{ GREET_VARIANT_TITLES[v] }}</SelectItem>
              </SelectContent>
            </Select>
            <Select v-model="greetScenario">
              <SelectTrigger aria-label="Greeter scenario" class="l-chip">
                <SelectValue /><span class="l-chev">▾</span>
              </SelectTrigger>
              <SelectContent class="l-menu">
                <SelectItem v-for="k in GREET_SCENARIOS" :key="k" :value="k" class="l-menu-item">{{ k }}</SelectItem>
              </SelectContent>
            </Select>
            <Toggle v-model:pressed="greetList" aria-label="Greeter users" class="l-chip">Users</Toggle>
            <Toggle v-model:pressed="state.greet.caps" aria-label="Greeter Caps Lock" class="l-chip">Caps</Toggle>
            <Toggle v-model:pressed="state.greet.sessionOpen" aria-label="Greeter sessions" class="l-chip">Sessions</Toggle>
          </template>
        </div>
        <PhotoPicker />
      </header>

      <section ref="stagesEl" class="stages" :class="{ split: comparing && !stacked, stack: comparing && stacked }">
        <Desktop side="a" :label="comparing ? `A · ${state.look.title}` : undefined" />
        <Desktop v-if="comparing" side="b" :label="`B · ${state.compare?.look.title}`" />
      </section>

      <div v-if="PRESET_ERRORS.length" class="gapline preset-errors" role="alert">
        <span class="gl-title">Skipped while loading the shipped looks:</span>
        <code v-for="e in PRESET_ERRORS" :key="e.dir">{{ e.dir }}: {{ e.errors.map((x) => `${x.path} ${x.message}`).join("; ") }}</code>
      </div>
      <div v-if="drawn.length" class="gapline">
        <span class="gl-title">Drawing {{ drawn.length }} gap effect{{ drawn.length > 1 ? "s" : "" }} scoot can't ship yet</span>
        <code v-for="id in drawn" :key="id">gap:{{ id }}</code>
      </div>
      <footer class="bottom">
        <div class="keys">
          <span v-for="[k, what] in KEYMAP.slice(0, 7)" :key="k"><kbd>{{ k }}</kbd> {{ what }}</span>
          <span class="keys-note">⌘ is Super (Alt in the lab)</span>
        </div>
      </footer>
    </main>
    <EditorPanel v-if="editorOpen" />
  </div>
</template>

<style scoped>
.app {
  display: grid;
  grid-template-columns: minmax(0, 1fr) 420px;
  grid-template-rows: minmax(0, 1fr);
  height: 100vh;
  background:
    radial-gradient(1200px 700px at 30% -10%, rgb(255 255 255 / 0.035), transparent 70%),
    var(--lab-canvas);
}
.app.wide {
  grid-template-columns: minmax(0, 1fr);
}
.canvas {
  position: relative;
  min-width: 0;
  display: grid;
  grid-template-rows: auto minmax(0, 1fr) auto auto;
  gap: 14px;
  padding: 16px 12px 14px 20px;
}
.l-capsule-btn.revert {
  margin-left: 0;
}
.l-capsule-btn {
  margin-left: auto;
  background: var(--lab-glass);
  height: 46px;
  padding: 0 20px;
  backdrop-filter: blur(24px) saturate(1.5);
}
.top {
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
  align-items: center;
  z-index: 5;
}
.brand {
  padding: 0 18px 0 14px;
  gap: 10px;
  font-weight: 650;
  font-size: 15px;
  letter-spacing: -0.01em;
}
.mark {
  width: 14px;
  height: 14px;
  border-radius: 5px;
  background: var(--lab-accent);
}
.faint {
  color: var(--lab-dim);
  font-weight: 450;
}
.dot {
  width: 10px;
  height: 10px;
  border-radius: 50%;
  flex: none;
  box-shadow: 0 0 0 2px rgb(255 255 255 / 0.06);
}
.look-trigger {
  color: var(--lab-text);
  min-width: 190px;
}
.edited {
  font-size: 11px;
  font-weight: 600;
  color: var(--lab-accent);
  background: rgb(217 119 87 / 0.14);
  padding: 3px 8px;
  border-radius: 999px;
}
.l-chev {
  margin-left: auto;
  color: var(--lab-faint);
  font-size: 11px;
}
.l-plain {
  cursor: default;
  gap: 12px;
  padding-right: 8px;
}
.l-plain:hover {
  background: transparent;
}
.seg {
  position: relative;
  display: flex;
  gap: 2px;
}
.seg-ind {
  position: absolute;
  left: var(--segmented-control-indicator-left, 0);
  width: var(--segmented-control-indicator-width, 0);
  top: 0;
  bottom: 0;
  border-radius: 999px;
  background: var(--lab-4);
  z-index: 0;
  transition:
    left 260ms cubic-bezier(0.3, 1.2, 0.5, 1),
    width 260ms cubic-bezier(0.3, 1.2, 0.5, 1);
}
.seg :deep(.l-chip) {
  position: relative;
  z-index: 1;
  background: transparent !important;
}
.stages {
  min-height: 0;
  min-width: 0;
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  gap: 16px;
}
.stages.split {
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
}
.stages.stack {
  grid-template-rows: minmax(0, 1fr) minmax(0, 1fr);
}
.stages > * {
  min-width: 0;
  min-height: 0;
}
.gapline {
  display: flex;
  flex-wrap: wrap;
  gap: 6px 8px;
  align-items: center;
  margin-top: -6px;
}
.gl-title {
  color: var(--lab-warn);
  font-size: 13px;
  font-weight: 550;
  margin-right: 4px;
}
.gapline code {
  font: 500 12px var(--lab-mono);
  color: #e9c992;
  background: rgb(229 181 103 / 0.1);
  padding: 4px 9px;
  border-radius: 999px;
}
.bottom {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 14px;
}
.surfaces {
  flex-wrap: wrap;
}
.keys {
  display: flex;
  flex-wrap: wrap;
  gap: 16px;
  color: var(--lab-faint);
  font-size: 12.5px;
}
kbd {
  font: 500 11.5px/1 var(--lab-mono);
  color: var(--lab-dim);
  background: var(--lab-2);
  padding: 4px 7px;
  border-radius: 7px;
  margin-right: 4px;
}
@media (max-width: 1100px) {
  .app {
    grid-template-columns: 1fr;
    grid-template-rows: minmax(60vh, 1fr) auto;
    height: auto;
    min-height: 100vh;
  }
}
</style>
