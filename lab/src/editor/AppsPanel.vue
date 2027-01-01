<script setup lang="ts">
// Per-app look keys (apps.<app>.<key>, the scoot-look allowlist) and the
// user's own desktop config around the look (scoot.toml, bar.toml, foot.ini):
// the second set is not part of a look, which is why it is shown apart.
// Both sets are the edited slot's (the head's slot switch, slot.ts). First,
// the Windows card: lab_scene's column focus, as the keys move it.
import { computed } from "vue"
import { getToken, setToken } from "../edit"
import { lab } from "../agent"
import { state, workspace } from "../state"
import { APP_ALLOWLIST } from "../tokens/schema"
import { fieldKind } from "./fields"
import type { FieldKind } from "./TokenField.vue"
import Section from "./Section.vue"
import TokenField from "./TokenField.vue"
import { editDesktop, editSlot } from "./slot"

const APPS = [
  { app: "scootbar", note: "Colors, bar shape and the workspaces pill. Never geometry or modules." },
  { app: "scootnotify", note: "Cards: marks, pill shape, app accent, title weight and spacing, motion." },
  { app: "scootlaunch", note: "The launcher panel's colors, radius and motion." },
  { app: "scoot", note: "Compositor overrides of the ring, background and corners." },
]
const keys = (app: string) =>
  Object.entries(APP_ALLOWLIST[app] ?? {}).filter(([k]) => !k.includes("icon") && !(app === "scoot" && k.startsWith("wallpaper.")) && !(app !== "scootbar" && k.startsWith("colors.")))

const num = (min: number, max: number, step = 1): FieldKind => ({ type: "number", min, max, step, int: step === 1 })
const DESKTOP: { path: string; label: string; kind: FieldKind }[] = [
  { path: "desktop.layout.gap", label: "layout.gap", kind: num(0, 200) },
  { path: "desktop.bar.height", label: "bar.height", kind: num(1, 200) },
  { path: "desktop.bar.radius", label: "bar.radius", kind: num(0, 100) },
  { path: "desktop.bar.fontSize", label: "bar.font-size", kind: num(1, 64) },
  { path: "desktop.bar.padding", label: "bar.padding", kind: num(0, 64) },
  { path: "desktop.bar.spacing", label: "bar.spacing", kind: num(0, 64) },
  { path: "desktop.bar.separator", label: "bar.separator", kind: num(0, 8) },
  { path: "desktop.bar.opacity", label: "bar.opacity", kind: num(0, 1, 0.01) },
  { path: "desktop.bar.edge", label: "bar.edge", kind: { type: "enum", options: ["top", "bottom"] } },
  { path: "desktop.terminalAlpha", label: "foot alpha", kind: num(0, 1, 0.01) },
  { path: "desktop.animation.enabled", label: "animation.enabled", kind: { type: "bool" } },
  { path: "desktop.animation.easing", label: "animation.easing", kind: { type: "enum", options: ["ease-out", "linear", "spring"] } },
  { path: "desktop.animation.durationMs", label: "animation.duration_ms", kind: num(0, 500) },
  { path: "desktop.accessibility.reduceTransparency", label: "accessibility.reduce-transparency", kind: { type: "bool" } },
  { path: "desktop.accessibility.reduceMotion", label: "accessibility.reduce-motion", kind: { type: "bool" } },
  { path: "desktop.launcher.rows", label: "launch rows", kind: num(1, 64) },
  { path: "desktop.launcher.widthEm", label: "launch width_em", kind: num(10, 200) },
  { path: "desktop.notify.widthPx", label: "notify width_px", kind: num(10, 1024) },
]
const margin = computed(() => (editDesktop.value.bar.marginGap ? "gap" : editDesktop.value.bar.margin.join(", ")))
/** bar.margin: "gap", or one to four numbers in CSS order; the reason it was refused, or null. */
function setMargin(v: string): string | null {
  // "gap": follow the layout gap on every side, as scootbar's margin = "gap".
  const bar = editDesktop.value.bar
  if (v.trim() === "gap") {
    bar.marginGap = true
    return null
  }
  const n = v.split(/[\s,]+/).filter(Boolean).map(Number)
  if (n.length > 4 || n.some((x) => !Number.isFinite(x))) return "bar.margin: one to four numbers (CSS order), or gap"
  const [a = 0, b = a, c = a, d = b] = n
  bar.margin = [a, b, c, d]
  bar.marginGap = false
  return null
}
// lab_scene's focus-left and focus-right: the same move as Super+Left and
// Super+Right on the desktop, named by the window it lands on.
const focusedTitle = computed(() => {
  const col = workspace.value.columns[workspace.value.focused]
  return col?.windows[col.focused]?.title ?? "none"
})
const focusNote = computed(() => `Focused: ${focusedTitle.value} (column ${workspace.value.focused + 1} of ${workspace.value.columns.length})`)
const layoutAll = computed({ get: () => state.barLayout === "all", set: (v: boolean) => (state.barLayout = v ? "all" : "example") })
const layoutDefault = computed({ get: () => state.barLayout === "default", set: (v: boolean) => (state.barLayout = v ? "default" : "example") })
</script>

<template>
  <div class="stack">
    <Section title="Windows" note="Move focus between the desktop's columns, as ⌘ h and ⌘ l do (Alt in the lab).">
      <div class="wide focus-row">
        <button type="button" class="l-chip" @click="lab.scene('focus-left')">Focus left</button>
        <button type="button" class="l-chip" @click="lab.scene('focus-right')">Focus right</button>
      </div>
      <p class="wide dim l-status" role="status" aria-label="Window focus">{{ focusNote }}</p>
    </Section>
    <Section title="Desktop config" note="Your own scoot.toml, bar.toml and foot.ini around the look; each preset carries its docs/examples desktop. Not exported in look.toml. The two bar layout switches are for both slots.">
      <TokenField
        v-for="f in DESKTOP"
        :key="f.path"
        :path="f.path"
        :label="f.label"
        :kind="f.kind"
        :value="getToken(f.path, editSlot)"
        :apply="(v) => setToken(f.path, v, editSlot)"
      />
      <TokenField class="wide" path="desktop.bar.margin" label="bar.margin (CSS order, or gap)" :kind="{ type: 'text' }" :value="margin" :apply="(v) => setMargin(String(v ?? '0'))" />
      <TokenField class="wide" path="Bar shows every module" label="bar layout: every module kind" :kind="{ type: 'bool' }" :value="layoutAll" :apply="(v) => ((layoutAll = !!v), null)" />
      <TokenField class="wide" path="Bar is scootbar's built-in default" label="bar: no bar.toml (the built-in default)" :kind="{ type: 'bool' }" :value="layoutDefault" :apply="(v) => ((layoutDefault = !!v), null)" />
    </Section>
    <Section v-for="a in APPS" :key="a.app" :title="`apps.${a.app}`" :note="a.note">
      <TokenField
        v-for="[key, kind] in keys(a.app)"
        :key="key"
        :path="`apps.${a.app}.${key}`"
        :label="key"
        :kind="fieldKind(kind)"
        :value="getToken(`apps.${a.app}.${key}`, editSlot)"
        clearable
        :apply="(v) => setToken(`apps.${a.app}.${key}`, v, editSlot)"
      />
    </Section>
  </div>
</template>

<style scoped>
.stack {
  display: grid;
  gap: 14px;
}
.focus-row {
  display: flex;
  gap: 8px;
}
.dim {
  margin: 0;
  color: var(--lab-dim);
  font-size: 13px;
}
</style>
