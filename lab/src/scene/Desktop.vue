<script setup lang="ts">
// One virtual output (1920x1080, 1280x800 or 2560x1080 logical px) drawn at 1:1 and
// scaled to fit its box. Each surface is its own component, stacked in the
// order scoot composites them: background layer (wallpaper), windows, top
// layer (bar), overlay layer (notifications, launcher, window switcher,
// OSD), the question before quitting, lock.
import { computed, onBeforeUnmount, onMounted, ref } from "vue"
import { OUTPUTS, state } from "../state"
import { provideTheme, themeFor, type Theme } from "./theme"
import Wallpaper from "./Wallpaper.vue"
import Strip from "./Strip.vue"
import Bar from "./bar/Bar.vue"
import Launcher from "./Launcher.vue"
import Switcher from "./Switcher.vue"
import NotifyStack from "./NotifyStack.vue"
import NotifyCenter from "./NotifyCenter.vue"
import Osd from "./Osd.vue"
import Toast from "./Toast.vue"
import Quit from "./Quit.vue"
import Picker from "./picker/Picker.vue"
import Lock from "./Lock.vue"
import Greeter from "./greet/Greeter.vue"
import AuthKit from "./auth/AuthKit.vue"
import Badges from "./Badges.vue"
import { provideWallpaper } from "./wallpaper"
import ThemeScope from "./ThemeScope.vue"
import { transitionThemes } from "../transition/player"

const props = defineProps<{ side: "a" | "b"; label?: string }>()
const themeOrNull = themeFor(props.side)
const base = computed(() => themeOrNull.value as Theme)
// While lab.transition runs, slot A's chrome is the incoming look with its
// colors mixed from the outgoing one; the wallpaper paint stays the incoming
// look's own (the transition canvas covers it).
const mixed = props.side === "a" ? transitionThemes(themeOrNull) : computed(() => null)
const theme = computed(() => mixed.value?.rest ?? base.value)
const barTheme = computed(() => mixed.value?.bar ?? theme.value)
const stripTheme = computed(() => mixed.value?.strip ?? theme.value)
provideTheme(theme)
const paint = provideWallpaper(base)

const out = computed(() => OUTPUTS[state.output])
const box = ref<HTMLElement | null>(null)
const scale = ref(0.5)
let ro: ResizeObserver | null = null
function fit() {
  const el = box.value
  if (!el) return
  const s = Math.min(el.clientWidth / out.value.w, el.clientHeight / out.value.h)
  scale.value = s > 0 ? s : 0.5
}
onMounted(() => {
  ro = new ResizeObserver(fit)
  if (box.value) ro.observe(box.value)
  fit()
})
onBeforeUnmount(() => ro?.disconnect())
const outStyle = computed(() => ({
  width: `${out.value.w}px`,
  height: `${out.value.h}px`,
  transform: `scale(${scale.value})`,
  background: theme.value.comp.background,
  ...theme.value.vars,
}))
const frameStyle = computed(() => ({ width: `${out.value.w * scale.value}px`, height: `${out.value.h * scale.value}px` }))
defineExpose({ scale, paint })
</script>

<template>
  <div class="stage-wrap" :class="{ labelled: !!label }">
  <div v-if="label" class="stage-label">{{ label }}</div>
  <div ref="box" class="stage-box" :data-side="side">
    <div v-if="themeOrNull" class="frame" :style="frameStyle">
      <div class="output" :style="outStyle" :data-output="state.output" data-agent-hidden>
        <!-- The greeter runs before any session: the wallpaper and the login screen, nothing else. -->
        <template v-if="state.surfaces.greeter">
          <Wallpaper :side="side" />
          <Greeter />
          <Badges v-if="state.badges && state.fidelity === 'aspirational'" />
        </template>
        <template v-else>
          <Wallpaper v-if="state.surfaces.wallpaper" :side="side" />
          <ThemeScope v-if="state.surfaces.windows" :theme="stripTheme"><Strip /></ThemeScope>
          <ThemeScope v-if="state.surfaces.bar" :theme="barTheme"><Bar /></ThemeScope>
          <NotifyStack v-if="state.surfaces.notifications" />
          <NotifyCenter v-if="state.surfaces.center" />
          <Launcher v-if="state.surfaces.launcher" />
          <Switcher v-if="state.surfaces.switcher" />
          <Picker v-if="state.surfaces.picker" />
          <Osd v-if="state.surfaces.osd" />
          <Toast v-if="state.surfaces.toast" />
          <Quit v-if="state.surfaces.quit && !state.surfaces.lock" />
          <Lock v-if="state.surfaces.lock" />
          <AuthKit v-if="state.surfaces.authkit" />
          <Badges v-if="state.badges && state.fidelity === 'aspirational' && !state.surfaces.authkit" />
        </template>
      </div>
    </div>
  </div>
  </div>
</template>

<style scoped>
.stage-wrap {
  height: 100%;
  min-height: 0;
  min-width: 0;
  display: grid;
  grid-template-rows: minmax(0, 1fr);
}
.stage-wrap.labelled {
  grid-template-rows: auto minmax(0, 1fr);
  gap: 10px;
}
.stage-box {
  position: relative;
  width: 100%;
  height: 100%;
  min-width: 0;
  min-height: 0;
  display: grid;
  place-items: start center;
}
.frame {
  position: relative;
  overflow: hidden;
  border-radius: 10px;
  box-shadow:
    0 0 0 1px rgb(255 255 255 / 0.06),
    0 24px 60px -20px rgb(0 0 0 / 0.7);
}
.output {
  position: absolute;
  top: 0;
  left: 0;
  transform-origin: 0 0;
  overflow: hidden;
  isolation: isolate;
  font-family: var(--font-ui);
  color: var(--fg);
  -webkit-font-smoothing: antialiased;
  user-select: none;
}
.stage-label {
  font: 600 13px/1 var(--lab-font);
  color: var(--lab-dim);
  text-align: center;
}
</style>
