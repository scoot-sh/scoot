<script lang="ts">
// The tab's text, variants and last results, at module scope: the editor
// mounts only the active tab, and a design half-written must survive a
// visit to another tab.
import { ref as moduleRef } from "vue"
import type { Slot as ModuleSlot } from "../edit"
import type { BarDesign as ModuleDesign } from "../bar/spec"
import type { BarVariant } from "../bar/variants"

interface BarResult {
  kind: "validate" | "compose"
  ok: boolean
  summary: string
  errors: string[]
  warnings: string[]
  stats: [string, string][]
}
const text = moduleRef("")
const result = moduleRef<BarResult | null>(null)
const status = moduleRef("")
const seed = moduleRef<number | null>(1)
const mood = moduleRef("seed")
const look = moduleRef("")
const variants = moduleRef<BarVariant[]>([])
const genStatus = moduleRef("")
const exportSlot = moduleRef<ModuleSlot>("a")
const exportNote = moduleRef("")
</script>

<script setup lang="ts">
// Bar: design scootbar's bar as data. Generate variants from a seed (the
// generator behind lab.generateBar, bar/variants.ts, drawing none), edit
// one as JSON,
// check it (lab.validateBar), draw it in slot A's or B's bar
// (lab.composeBar), and save the slot's bar.toml (lab.exportBar): the calls
// lab_generate_bar, lab_validate_bar, lab_compose_bar and lab_export_bar
// make. The Reference tab's Bar schema lists every field.
import { computed, nextTick, onBeforeUnmount, ref, useId } from "vue"
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/vue/select"
import { lab } from "../agent"
import { BAR_MOODS, type BarMood } from "../bar/generate"
import { BAR_TOML_PATH } from "../bar/spec"
import { barVariants, SEED_MAX } from "../bar/variants"
import { state } from "../state"
import { PRESETS } from "../tokens/presets"
import { saveFile } from "./download"
import { parseSceneJson } from "./reference/format"
import SlotChoice from "./reference/SlotChoice.vue"
import NumField from "./NumField.vue"
import Section from "./Section.vue"

const id = useId()
const area = ref<HTMLTextAreaElement | null>(null)
const looks = PRESETS.map((p) => ({ name: p.name, title: p.look.title ?? p.name }))
if (!look.value) look.value = looks.find((l) => l.name === state.basePreset)?.name ?? looks.find((l) => l.name === "afterglow")?.name ?? looks[0]?.name ?? ""

/** How many distinct designs a press shows. */
const VARIANTS = 6

function generate() {
  const r = barVariants({ seed: seed.value, ...(mood.value === "seed" ? {} : { mood: mood.value as BarMood }), look: look.value }, VARIANTS)
  if (!r.ok) {
    genStatus.value = `Not generated: ${r.error}.`
    return
  }
  variants.value = r.variants
  const n = r.variants.length
  const range = r.last === r.first ? `seed ${r.first}` : `seeds ${r.first} to ${r.last}`
  genStatus.value = `${n} variant${n === 1 ? "" : "s"} from ${range}${n < VARIANTS ? " (the others repeat a design)" : ""}. Use one to edit and compose it.`
}

const summary = (d: ModuleDesign) => `${d.shape}, ${d.chrome === "none" ? "no chrome" : d.chrome}, ${d.margin === "gap" ? "on the gap" : "flush"}, radius ${d.radius}`
const sections = (d: ModuleDesign) => `${d.left.length} left, ${d.center.length} center, ${d.right.length} right`

function useVariant(v: BarVariant) {
  text.value = JSON.stringify(v.design, null, 2)
  void nextTick(() => area.value?.scrollTo(0, 0))
  validate()
  status.value = `Variant ${v.n} (seed ${v.seed}, ${v.mood}) is in the design JSON: ${status.value}`
}

/** The text as JSON, or a result that says where it stopped parsing. */
function parsed(kind: BarResult["kind"]): { ok: true; value: unknown } | null {
  const p = text.value.trim() ? parseSceneJson(text.value) : { ok: false as const, error: "the bar design JSON is empty: use a variant or paste a design", line: null, column: null }
  if (p.ok) return p
  result.value = { kind, ok: false, summary: "Not JSON", errors: [p.error], warnings: [], stats: [] }
  status.value = `Not ${kind === "validate" ? "checked" : "composed"}: ${p.line !== null ? `the text is not JSON (line ${p.line}, column ${p.column})` : p.error}.`
  return null
}

const count = (n: number, what: string) => `${n} ${what}${n === 1 ? "" : "s"}`

function validate() {
  const p = parsed("validate")
  if (!p) return
  const r = lab.validateBar(p.value)
  if (r.design) {
    result.value = { kind: "validate", ok: true, summary: "Valid", errors: [], warnings: r.warnings, stats: [["Shape", summary(r.design)], ["Modules", sections(r.design)]] }
    status.value = `Valid: ${summary(r.design)}${r.warnings.length ? `, ${count(r.warnings.length, "warning")}` : ""}.`
  } else {
    result.value = { kind: "validate", ok: false, summary: "Refused", errors: r.errors, warnings: r.warnings, stats: [] }
    status.value = `Refused: ${count(r.errors.length, "error")}. ${r.errors[0] ?? ""}`
  }
}

function compose(slot: ModuleSlot) {
  const p = parsed("compose")
  if (!p) return
  // Slot B is the compare look: turn compare on with slot A's shipped look (without A's edits), as the Scene tab does.
  if (slot === "b" && !state.compare) lab.compare(state.basePreset)
  const at = slot.toUpperCase()
  const r = lab.composeBar(p.value, slot)
  if (r.ok) {
    result.value = {
      kind: "compose",
      ok: true,
      summary: `Composed into ${at}`,
      errors: [],
      warnings: r.warnings,
      stats: [["Shape", summary(r.design)], ["Modules", sections(r.design)], ["Paint cost", r.cost.note]],
    }
    status.value = `Composed into slot ${at}: ${summary(r.design)}${r.warnings.length ? `, ${count(r.warnings.length, "warning")}` : ""}.`
    exportSlot.value = slot
  } else {
    const errors = r.errors?.length ? r.errors : [r.error]
    result.value = { kind: "compose", ok: false, summary: "Not composed", errors, warnings: r.warnings ?? [], stats: [] }
    status.value = `Not composed: ${count(errors.length, "error")}. ${errors[0] ?? ""}`
  }
}

/**
 * The field an error names ("radius: …", "left, center, right: …"), when
 * the text has that key, so the error can select it in the text.
 */
function errorKey(e: string): { key: string; at: number } | null {
  const m = /^([A-Za-z]+)[,:]/.exec(e)
  if (!m) return null
  const at = text.value.indexOf(`"${m[1]}"`)
  return at < 0 ? null : { key: m[1]!, at }
}
function goTo(k: { key: string; at: number }) {
  const el = area.value
  if (!el) return
  el.focus()
  el.setSelectionRange(k.at, k.at + k.key.length + 2)
}

const invalid = computed(() => !!result.value && !result.value.ok)

// bar.toml of the slot the export reads, following every compose (this
// tab's or an agent's) and every edit that changes the bar after it.
// Composing assigns the slot's bar a new object, so reading it here is the
// dependency: lab.exportBar returns before it reads the bar while nothing
// is composed, and what it composed is not reactive.
const exported = computed(() => {
  void (exportSlot.value === "a" ? state.desktop.bar : state.compare?.desktop.bar)
  return lab.exportBar(exportSlot.value)
})
function download() {
  const r = lab.exportBar(exportSlot.value)
  if (!r.ok) {
    exportNote.value = `Not saved: ${r.error}.`
    return
  }
  saveFile(r.toml, "bar.toml", "application/toml")
  exportNote.value = `Saved slot ${exportSlot.value.toUpperCase()}'s bar.toml.`
}
let copyTimer: ReturnType<typeof setTimeout> | undefined
async function copy() {
  clearTimeout(copyTimer)
  const r = lab.exportBar(exportSlot.value)
  if (!r.ok) exportNote.value = `Not copied: ${r.error}.`
  else {
    try {
      await navigator.clipboard.writeText(r.toml)
      exportNote.value = `Copied slot ${exportSlot.value.toUpperCase()}'s bar.toml to the clipboard.`
    } catch {
      exportNote.value = "Not copied: the browser refused the clipboard."
    }
  }
  // The line clears itself, so the next press is announced again.
  copyTimer = setTimeout(() => (exportNote.value = ""), 4000)
}
onBeforeUnmount(() => clearTimeout(copyTimer))
</script>

<template>
  <div class="stack">
    <Section title="Generate" note="Bar designs from a seed, each the best of 24 candidates drawn in the mood's rules and scored on balance, fit, the chips' contrast on the look's palette and paint cost. The same seed, mood and look give the same design. Nothing is drawn until you compose one.">
      <NumField v-model="seed" label="seed" name="Bar seed" :min="0" :max="SEED_MAX" />
      <div class="l-field">
        <label class="l-label">mood</label>
        <Select v-model="mood">
          <SelectTrigger aria-label="Bar mood" class="l-input l-select">
            <SelectValue />
            <span class="l-chev">▾</span>
          </SelectTrigger>
          <SelectContent class="l-menu">
            <SelectItem value="seed" class="l-menu-item">from the seed</SelectItem>
            <SelectItem v-for="m in BAR_MOODS" :key="m" :value="m" class="l-menu-item">{{ m }}</SelectItem>
          </SelectContent>
        </Select>
      </div>
      <div class="l-field wide">
        <label class="l-label">look (its palette judges the chips)</label>
        <Select v-model="look">
          <SelectTrigger aria-label="Bar look" class="l-input l-select">
            <SelectValue />
            <span class="l-chev">▾</span>
          </SelectTrigger>
          <SelectContent class="l-menu">
            <SelectItem v-for="l in looks" :key="l.name" :value="l.name" class="l-menu-item">{{ l.title }}</SelectItem>
          </SelectContent>
        </Select>
      </div>
      <div class="wide row">
        <button type="button" class="l-chip l-primary" aria-label="Generate bar variants" @click="generate">Generate variants</button>
      </div>
      <p class="help wide l-status" role="status" aria-label="Bar variants result">{{ genStatus }}</p>
      <ol v-if="variants.length" class="variants wide" aria-label="Bar variants">
        <li v-for="v in variants" :key="v.seed">
          <div class="v-text">
            <span class="v-head">Variant {{ v.n }} · seed {{ v.seed }} · {{ v.mood }} · score {{ v.score }}</span>
            <span class="v-sub">{{ summary(v.design) }}; {{ sections(v.design) }}</span>
            <span v-for="(n, k) in v.notes" :key="k" class="v-sub l-ref-warn">{{ n }}</span>
          </div>
          <button type="button" class="l-chip" :aria-label="`Use variant ${v.n}`" @click="useVariant(v)">Use</button>
        </li>
      </ol>
    </Section>

    <section class="card">
      <label class="title" :for="`${id}-json`">Bar design JSON</label>
      <p :id="`${id}-help`" class="help">Modules per section, shape, chrome, margin, radius, padding, spacing, opacity, the workspaces pill shape and the title's app dot. Each field is a bar.toml key (Reference: Bar schema).</p>
      <textarea
        :id="`${id}-json`"
        ref="area"
        v-model="text"
        class="json"
        rows="16"
        wrap="off"
        spellcheck="false"
        autocomplete="off"
        autocapitalize="off"
        placeholder='{ "version": 1, "left": [ … ], "shape": "span", … }'
        :aria-invalid="invalid || undefined"
        :aria-describedby="`${id}-help ${id}-errors`"
      />
      <div class="row">
        <button type="button" class="l-chip l-primary" aria-label="Validate bar" @click="validate">Validate</button>
        <button type="button" class="l-chip" @click="compose('a')">Compose into A</button>
        <button type="button" class="l-chip" @click="compose('b')">Compose into B</button>
      </div>
      <p class="help l-status" role="status" aria-label="Bar result">{{ status }}</p>
      <div :id="`${id}-errors`" class="out">
        <template v-if="result">
          <h4 class="l-ref-h" :class="result.ok ? 'l-ref-good' : 'l-ref-bad'">{{ result.summary }}</h4>
          <ul v-if="result.errors.length" class="msgs l-ref-bad" aria-label="Errors">
            <li v-for="(e, k) in result.errors" :key="k">
              <button v-if="errorKey(e)" type="button" class="to-field" :title="`Select ${errorKey(e)!.key} in the design JSON`" @click="goTo(errorKey(e)!)">{{ e }}</button>
              <template v-else>{{ e }}</template>
            </li>
          </ul>
          <ul v-if="result.warnings.length" class="msgs l-ref-warn" aria-label="Warnings">
            <li v-for="(w, k) in result.warnings" :key="k">{{ w }}</li>
          </ul>
        </template>
      </div>
      <dl v-if="result?.stats.length" class="l-ref-dl">
        <template v-for="[k, v] in result.stats" :key="k">
          <dt>{{ k }}</dt>
          <dd>{{ v }}</dd>
        </template>
      </dl>
    </section>

    <section class="card">
      <h3 class="title">Export bar.toml</h3>
      <p class="help">The composed bar of a slot over scootbar's built-in default, for <code>{{ BAR_TOML_PATH }}</code>. Refused once the slot's bar changed since it was composed (a look or token edit): compose it again.</p>
      <SlotChoice v-model="exportSlot" what="bar.toml" />
      <pre v-if="exported.ok" class="code" tabindex="0" role="region" aria-label="bar.toml">{{ exported.toml }}</pre>
      <p v-else class="help">Nothing to export: {{ exported.error }}.</p>
      <div class="row">
        <button type="button" class="l-chip l-primary" @click="download">Download bar.toml</button>
        <button type="button" class="l-chip" aria-label="Copy bar.toml" @click="copy">Copy</button>
      </div>
      <p class="help l-status" role="status" aria-label="Bar export result">{{ exportNote }}</p>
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
  margin: 0;
  font-size: 15px;
  font-weight: 620;
}
.help {
  margin: 0;
  color: var(--lab-dim);
  font-size: 12.5px;
  line-height: 1.5;
  overflow-wrap: anywhere;
}
.json {
  all: unset;
  box-sizing: border-box;
  display: block;
  width: 100%;
  min-height: 260px;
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
.code {
  margin: 0;
  max-height: 340px;
  overflow: auto;
  padding: 12px 14px;
  border-radius: 14px;
  background: var(--lab-1);
  color: var(--lab-dim);
  font: 12.5px/1.55 var(--lab-mono);
  white-space: pre;
}
.json:focus-visible,
.code:focus-visible {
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
/* Block, so a wrapped error keeps its bullet on its first line. */
.to-field {
  all: unset;
  display: block;
  cursor: pointer;
  text-decoration: underline;
  text-underline-offset: 2px;
  border-radius: 4px;
}
.to-field:focus-visible {
  outline: 2px solid var(--lab-accent);
  outline-offset: 2px;
}
.variants {
  margin: 0;
  padding: 0;
  list-style: none;
  display: grid;
  gap: 8px;
}
.variants li {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 10px 12px;
  border-radius: 14px;
  background: var(--lab-1);
}
.v-text {
  display: grid;
  gap: 2px;
  flex: 1;
  min-width: 0;
}
.v-head {
  font-size: 13px;
  font-weight: 560;
}
.v-sub {
  color: var(--lab-dim);
  font-size: 12.5px;
  overflow-wrap: anywhere;
}
</style>
