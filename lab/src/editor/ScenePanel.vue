<script lang="ts">
// The editor's text and the last result, at module scope: the editor mounts
// only the active tab, and a scene half-written must survive a visit to
// another tab.
import { ref as moduleRef } from "vue"
import type { Slot as ModuleSlot } from "../edit"
import type { IdMapShown } from "./reference/idmap"

interface SceneResult {
  kind: "validate" | "apply" | "map"
  ok: boolean
  summary: string
  errors: string[]
  warnings: string[]
  subjects: { type: string; x: number; y: number }[]
  stats: [string, string][]
}
const text = moduleRef("")
const chosen = moduleRef("")
const result = moduleRef<SceneResult | null>(null)
const status = moduleRef("")
const busy = moduleRef(false)
/** Which of the scene's variants Apply draws: "(base)", never a variant's name, is the base. */
const variant = moduleRef("(base)")
/** The last ID map of the text (Map this scene). */
const idMap = moduleRef<IdMapShown | null>(null)
</script>

<script setup lang="ts">
// Scene: write a wallpaper scene spec as JSON. Load slot A's own scene or
// a look's (lab.presetScene), when one wears a scene, edit it, then check it
// (lab.validateWallpaper) or draw it as slot A's or B's wallpaper
// (lab.composeWallpaper): the calls lab_preset_scene,
// lab_validate_wallpaper and lab_compose_wallpaper make. The Reference
// tab's Scene catalog and Scene schema list what a spec may hold.
import { computed, nextTick, ref, useId, watchEffect } from "vue"
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/vue/select"
import { lab } from "../agent"
import { state } from "../state"
import { LIMITS, usesGl } from "../wallpaper/spec.ts"
import { fmt, parseSceneJson } from "./reference/format"
import { drawIdMap, idCount } from "./reference/idmap"
import IdMapResult from "./reference/IdMapResult.vue"
import Section from "./Section.vue"

const id = useId()
const area = ref<HTMLTextAreaElement | null>(null)
const listed = lab.listScenes()
const noGl = listed.ok && listed.webgl === false
/** The menu's value for slot A's own scene (one composed into it). */
const OWN = "current"
/** Slot A's own scene first, when it wears one, then each look's own. */
const scenes = computed(() => {
  const own = state.look.lab?.["wallpaper-scene"]
  const looks = listed.ok ? listed.scenes.map((s) => ({ name: s.name, title: s.title, gl: s.gl })) : []
  return own ? [{ name: OWN, title: "slot A's own scene", gl: usesGl(own) }, ...looks.filter((s) => s.name !== OWN)] : looks
})
watchEffect(() => {
  if (!scenes.value.some((s) => s.name === chosen.value)) chosen.value = scenes.value.find((s) => s.name === state.basePreset)?.name ?? scenes.value[0]?.name ?? ""
})

function load() {
  const own = chosen.value === OWN ? state.look.lab?.["wallpaper-scene"] : undefined
  const r = own ? { ok: true as const, name: OWN, scene: JSON.parse(JSON.stringify(own)) } : lab.presetScene(chosen.value)
  if (!r.ok) {
    status.value = `Not loaded: ${r.error}`
    return
  }
  text.value = JSON.stringify(r.scene, null, 2)
  result.value = null
  idMap.value = null
  // A new text starts at its top left, not where the old one was scrolled to.
  void nextTick(() => area.value?.scrollTo(0, 0))
  status.value = r.name === OWN ? "Loaded slot A's own scene." : `Loaded ${r.name}'s scene.`
}

/** The text as JSON, or a result that says where it stopped parsing. */
function parsed(kind: SceneResult["kind"]): { ok: true; value: unknown } | null {
  const p = parseSceneJson(text.value)
  if (p.ok) return p
  idMap.value = null
  result.value = { kind, ok: false, summary: "Not JSON", errors: [p.error], warnings: [], subjects: [], stats: [] }
  status.value = `Not ${kind === "validate" ? "checked" : kind === "map" ? "mapped" : "applied"}: the text is not JSON${p.line !== null ? ` (line ${p.line}, column ${p.column})` : ""}.`
  return null
}

const stat = (elements: number, raster: number): [string, string][] => [
  ["Elements", `${elements} of ${LIMITS.elements}`],
  ["Raster cost", `${fmt(raster)} of ${LIMITS.raster} passes`],
]

function validate() {
  const p = parsed("validate")
  if (!p) return
  idMap.value = null
  const r = lab.validateWallpaper(p.value)
  if (r.ok) {
    const warnings = r.warnings ?? []
    const layers = r.spec?.layers.length ?? 0
    result.value = { kind: "validate", ok: true, summary: "Valid", errors: [], warnings, subjects: [], stats: [...stat(r.elements, r.raster), ["Layers", String(layers)], ["Needs WebGL2", r.gl ? "yes" : "no"]] }
    status.value = `Valid: ${layers} layer${layers === 1 ? "" : "s"}, raster ${fmt(r.raster)} of ${LIMITS.raster}${warnings.length ? `, ${warnings.length} warning${warnings.length > 1 ? "s" : ""}` : ""}.`
  } else {
    const errors = r.errors ?? []
    result.value = { kind: "validate", ok: false, summary: "Refused", errors, warnings: [], subjects: [], stats: "elements" in r && typeof r.elements === "number" ? stat(r.elements, r.raster ?? 0) : [] }
    status.value = `Refused: ${errors.length} error${errors.length === 1 ? "" : "s"}. ${errors[0] ?? ""}`
  }
}

async function apply(slot: ModuleSlot) {
  if (busy.value) return
  const p = parsed("apply")
  if (!p) return
  // Slot B is the compare look: turn compare on with the current look, as the Seeds and Generate tabs do.
  if (slot === "b" && !state.compare) lab.compare(state.basePreset)
  busy.value = true
  idMap.value = null
  status.value = `Drawing the scene into slot ${slot.toUpperCase()}…`
  try {
    const which = variantNames.value.includes(variant.value) ? variant.value : undefined
    const r = await lab.composeWallpaper(p.value, slot, which)
    if (r.ok) {
      result.value = { kind: "apply", ok: true, summary: `Applied ${which ? `the ${which} variant ` : ""}to ${slot.toUpperCase()}`, errors: [], warnings: [], subjects: r.subjects, stats: [...stat(r.elements, r.raster), ["Layers", String(r.layers)], ["File", r.file]] }
      status.value = `Applied to slot ${slot.toUpperCase()} as ${r.file}: ${r.subjects.length ? `${r.subjects.length} subject${r.subjects.length > 1 ? "s" : ""} placed` : "no subject"}.${r.textSide ? ` The look's lock text-side (${r.textSide.dropped}) described the old picture, so it was dropped: the scene's composition decides the side now.` : ""}${r.credits ? ` The look's credits and license described the old picture, so they were dropped.` : ""}`
    } else {
      const errors = r.errors?.length ? r.errors : [r.error]
      result.value = { kind: "apply", ok: false, summary: "Not applied", errors, warnings: [], subjects: [], stats: [] }
      status.value = `Not applied: ${r.error}${r.errors?.length ? ` (${r.errors.length} error${r.errors.length > 1 ? "s" : ""})` : ""}.`
    }
  } finally {
    busy.value = false
  }
}
/**
 * lab_wallpaper_id_map for the text: the layers a style chain's `layers`
 * scope can name and where their edges fall, without applying the scene.
 * Slot A's look colors it; the map itself does not depend on the colors.
 */
async function mapScene() {
  if (busy.value) return
  const p = parsed("map")
  if (!p) return
  busy.value = true
  status.value = "Drawing the scene's ID map…"
  try {
    const r = await drawIdMap({ slot: "a", view: "color", width: null, spec: p.value, what: "The scene being edited" })
    if (!r.ok) {
      idMap.value = null
      result.value = { kind: "map", ok: false, summary: "Not mapped", errors: [r.error], warnings: [], subjects: [], stats: [] }
      status.value = `Not mapped: ${r.error}`
      return
    }
    idMap.value = r.shown
    result.value = null
    status.value = `Mapped the scene: ${idCount(r.shown)}.`
  } finally {
    busy.value = false
  }
}
const invalid = computed(() => !!result.value && !result.value.ok)
/** The scene's variants by name, from the text as it stands (none while it is not JSON). */
const variantNames = computed(() => {
  const p = parseSceneJson(text.value)
  const list = p.ok && p.value && typeof p.value === "object" ? (p.value as { variants?: unknown }).variants : undefined
  return Array.isArray(list) ? list.map((v) => (v && typeof v === "object" ? (v as { name?: unknown }).name : undefined)).filter((n): n is string => typeof n === "string") : []
})

</script>

<template>
  <div class="stack">
    <Section title="Load" note="Start from slot A's own scene or a look's own. Loading replaces the text below.">
      <p v-if="!scenes.length" class="help wide">
        Nothing to load: slot A wears no scene, and no look in the catalog wears one (the shipped looks wear photographs). Write a scene below, or paste one.
      </p>
      <div class="l-field wide">
        <label class="l-label">scene</label>
        <Select v-model="chosen" :disabled="!scenes.length">
          <SelectTrigger aria-label="Scene to load" class="l-input l-select">
            <SelectValue />
            <span class="l-chev">▾</span>
          </SelectTrigger>
          <SelectContent class="l-menu">
            <SelectItem v-for="s in scenes" :key="s.name" :value="s.name" class="l-menu-item">
              {{ s.title }}{{ s.gl ? (noGl ? " (needs WebGL2, which this browser lacks)" : " (WebGL)") : "" }}
            </SelectItem>
          </SelectContent>
        </Select>
      </div>
      <div class="wide row">
        <button type="button" class="l-chip l-primary" :disabled="!scenes.length" @click="load">Load scene</button>
      </div>
    </Section>

    <section class="card">
      <label class="title" :for="`${id}-json`">Scene JSON</label>
      <p :id="`${id}-help`" class="help">A scene spec: version 1, a seed, a composition and layers of catalog primitives colored by palette roles (Reference: Scene catalog).</p>
      <textarea
        :id="`${id}-json`"
        ref="area"
        v-model="text"
        class="json"
        rows="18"
        wrap="off"
        spellcheck="false"
        autocomplete="off"
        autocapitalize="off"
        placeholder='{ "version": 1, "layers": [ … ] }'
        :aria-invalid="invalid || undefined"
        :aria-describedby="`${id}-help ${id}-errors`"
      />
      <div v-if="variantNames.length" class="l-field wide">
        <label class="l-label">variant</label>
        <Select v-model="variant">
          <SelectTrigger aria-label="Scene variant to apply" class="l-input l-select">
            <SelectValue />
            <span class="l-chev">▾</span>
          </SelectTrigger>
          <SelectContent class="l-menu">
            <SelectItem value="(base)" class="l-menu-item">the base</SelectItem>
            <SelectItem v-for="n in variantNames" :key="n" :value="n" class="l-menu-item">{{ n }}</SelectItem>
          </SelectContent>
        </Select>
        <p class="help">Apply draws this one of the scene's variants: what scootbg shows at its time of day or scheme (a season variant shows only here).</p>
      </div>
      <div class="row">
        <button type="button" class="l-chip l-primary" aria-label="Validate scene" @click="validate">Validate</button>
        <button type="button" class="l-chip" @click="apply('a')">Apply to A</button>
        <button type="button" class="l-chip" @click="apply('b')">Apply to B</button>
        <button type="button" class="l-chip" @click="mapScene">Map this scene</button>
      </div>
      <p class="help l-status" role="status" aria-label="Scene result">{{ status }}</p>
      <div :id="`${id}-errors`" class="out" :aria-busy="busy || undefined">
        <template v-if="result">
          <h4 class="l-ref-h" :class="result.ok ? 'l-ref-good' : 'l-ref-bad'">{{ result.summary }}</h4>
          <ul v-if="result.errors.length" class="msgs l-ref-bad" aria-label="Errors">
            <li v-for="(e, k) in result.errors" :key="k">{{ e }}</li>
          </ul>
          <ul v-if="result.warnings.length" class="msgs l-ref-warn" aria-label="Warnings">
            <li v-for="(w, k) in result.warnings" :key="k">{{ w }}</li>
          </ul>
        </template>
      </div>
      <template v-if="result">
        <dl v-if="result.stats.length" class="l-ref-dl">
          <template v-for="[k, v] in result.stats" :key="k">
            <dt>{{ k }}</dt>
            <dd>{{ v }}</dd>
          </template>
        </dl>
        <table v-if="result.subjects.length" class="l-ref-table">
          <caption>Where the subjects landed (output px)</caption>
          <thead>
            <tr><th scope="col">Subject</th><th scope="col" class="num">x</th><th scope="col" class="num">y</th></tr>
          </thead>
          <tbody>
            <tr v-for="(s, k) in result.subjects" :key="k">
              <td>{{ s.type }}</td>
              <td class="num">{{ s.x }}</td>
              <td class="num">{{ s.y }}</td>
            </tr>
          </tbody>
        </table>
        <p v-else-if="result.kind === 'apply' && result.ok" class="l-ref-p">No focal subject in this scene.</p>
      </template>
      <IdMapResult v-if="idMap" :shown="idMap" />
    </section>
  </div>
</template>

<style scoped>
.stack {
  display: grid;
  gap: 14px;
  min-width: 0;
}
.stack :deep(.sec-body) {
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
}
.stack :deep(.l-select) {
  min-width: 0;
  overflow: hidden;
}
.card {
  background: var(--lab-2);
  border-radius: 20px;
  padding: 16px 18px 18px;
  display: grid;
  gap: 10px;
  min-width: 0;
}
.title {
  font-size: 15px;
  font-weight: 620;
}
.help {
  margin: 0;
  color: var(--lab-dim);
  font-size: 12.5px;
  line-height: 1.5;
}
.json {
  all: unset;
  box-sizing: border-box;
  display: block;
  width: 100%;
  min-height: 300px;
  max-height: 60vh;
  overflow: auto;
  padding: 12px 14px;
  border-radius: 14px;
  background: var(--lab-1);
  color: var(--lab-text);
  font: 12.5px/1.55 var(--lab-mono);
  white-space: pre;
  resize: vertical;
}
.json:focus-visible {
  outline: 2px solid var(--lab-accent);
  outline-offset: 1px;
}
.json[aria-invalid] {
  box-shadow: 0 0 0 2px var(--lab-bad);
}
.json::placeholder {
  color: var(--lab-faint);
}
.row {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
}
.out:empty {
  display: none;
}
.out {
  display: grid;
  gap: 6px;
}
.msgs {
  margin: 0;
  padding-left: 18px;
  font-size: 12.5px;
  line-height: 1.5;
  overflow-wrap: anywhere;
}
</style>
