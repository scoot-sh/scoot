<script lang="ts">
// The panel's choices and results live at module scope, not in the
// component: the editor mounts only the active tab, and the documented flow
// (Keep, then the Look tab to name the look, then back to export) must find
// the variants still there. Nothing renders while the tab is hidden.
import { ref as moduleRef } from "vue"
import type { Slot as ModuleSlot } from "../edit"
import { state as moduleState } from "../state"
import type { GenStyle as ModuleStyle, Seeds as ModuleSeeds } from "../generate"

interface Tile {
  index: number
  /** What it sets, as text: "seed 12" or "radius 120". */
  label: string
  ok: boolean
  spec: unknown
  preview: string | null
  dropped: string | null
  issues: string[]
  raster: number | null
  calm: boolean | null
  hidden: string[]
  twin: string | null
  error: string
}

const slot = moduleRef<ModuleSlot>("a")
const from = moduleRef("")
const style = moduleRef<ModuleStyle>("own")
const shape = moduleRef<string>("own")
const hour = moduleRef<string>("own")
const paletteFrom = moduleRef<"look" | "seeds">("look")
const seedBase = moduleRef(moduleState.look.palette.background ?? "#161616")
const seedAccent = moduleRef(moduleState.look.palette.accent ?? "#d97757")
const seedContrast = moduleRef<number | null>(60)
/** Whether the seed fields were typed in: until then they follow the slot's look. */
const seedsEdited = moduleRef(false)
const axis = moduleRef<"seeds" | "param">("seeds")
const seed = moduleRef<number | null>(1)
const count = moduleRef<"4" | "8">("4")
const paramId = moduleRef("composition")
const valuesText = moduleRef("")
/** The variants of the last sweep, and the slot and palette it drew them for: Keep keeps into that slot. */
const tiles = moduleRef<Tile[]>([])
const swept = moduleRef<{ slot: ModuleSlot; palette: ModuleSeeds | null } | null>(null)
const busy = moduleRef(false)
const note = moduleRef("")
const kept = moduleRef("")
const exportNote = moduleRef("")
/** The wallpaper's export width, as the segmented control's value (a string). */
const exportWidth = moduleRef<"1920" | "2560" | "3840">("1920")
</script>

<script setup lang="ts">
// Generate: make a new wallpaper without writing a scene spec. Pick a scene
// to start from, a style, the terrain's shape and hour, the palette and the
// seeds (or one parameter); lab.sweep draws and scores the variants on the
// default desktop; keep one into slot A or B and export it as the look
// ships it. Every step is the lab call an agent makes (lab.generateScene,
// lab.sweep, lab.generateFromSeeds, lab.composeWallpaper, lab.exportLook,
// lab.wallpaperFile), and every control is a ui-sdk component with a name,
// so agent.act reaches each one.
import { computed, watch } from "vue"
import { Button } from "@ui-sdk/vue/button"
import { Input } from "@ui-sdk/vue/input"
import { NumberInput, NumberInputControl, NumberInputDecrement, NumberInputGroup, NumberInputIncrement } from "@ui-sdk/vue/number-input"
import { SegmentedControl, SegmentedControlIndicator, SegmentedControlItem } from "@ui-sdk/vue/segmented-control"
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/vue/select"
import { lab } from "../agent"
import { state } from "../state"
import { isHex } from "../tokens/color"
import { sweepVariants, SWEEP_MAX, type SweepVariant } from "../critique/loop"
import { LIMITS } from "../wallpaper/spec.ts"
import { glSupport } from "../wallpaper/gl/bitmaps.ts"
import { HOURS } from "../wallpaper/gl/light.ts"
import { SHAPES } from "../wallpaper/gl/shapes.ts"
import { keepVariant, paramChoices, pinsFit, parseValues, SEED_MAX, seedRun, shuffleSeeds, shippedTwin, spreadValues, startScenes, STYLES, styleRecipe, type Seeds } from "../generate"
import { downloadBundle, downloadWallpaper, EXPORT_WIDTHS, type ExportWidth } from "./download"
import Section from "./Section.vue"

/** Variants per lab.sweep call: four previews always fit one response at 480 px. */
const CHUNK = 4
const OWN = "own"

watch(slot, (s) => {
  // Slot B is the compare look: turn compare on with the current look, as the Seeds tab does.
  if (s === "b" && !state.compare) lab.compare(state.basePreset)
})
const scenes = computed(() => startScenes(slot.value))
const noGl = computed(() => glSupport() === false)
watch(
  scenes,
  (list) => {
    if (!list.some((s) => s.value === from.value)) from.value = list[0]?.value ?? ""
  },
  { immediate: true },
)
const start = computed(() => scenes.value.find((s) => s.value === from.value))
const recipe = computed(() => styleRecipe(style.value))
// Untouched seed fields show the slot's look's colors: on opening the tab, and whenever that look changes.
const lookSeeds = computed(() => {
  const look = slot.value === "a" ? state.look : state.compare?.look
  return look ? { base: look.palette.background ?? "#161616", accent: look.palette.accent ?? "#d97757" } : null
})
watch(
  lookSeeds,
  (p) => {
    if (!p || seedsEdited.value) return
    seedBase.value = p.base
    seedAccent.value = p.accent
  },
  { immediate: true },
)
const palette = computed<Seeds | null>(() => (paletteFrom.value === "seeds" ? { base: seedBase.value, accent: seedAccent.value, contrast: seedContrast.value ?? 60 } : null))
const paletteError = computed(() => {
  if (!palette.value) return ""
  if (!isHex(palette.value.base)) return "base must be #rrggbb"
  if (!isHex(palette.value.accent)) return "accent must be #rrggbb"
  const c = palette.value.contrast ?? 60
  return c >= 30 && c <= 100 ? "" : "contrast must be 30 to 100"
})


/** The spec as the options stand, seed left as the scene has it: what the parameter menu lists. */
const generated = computed(() =>
  from.value
    ? lab.generateScene({
        from: from.value,
        slot: slot.value,
        style: style.value,
        // The scene's pinned roles stay only where they were chosen for this
        // palette: its own style, the slot's look, and that look unrepainted.
        pins: style.value === "own" && paletteFrom.value === "look" && pinsFit(from.value, slot.value) ? "keep" : "drop",
        ...(start.value?.terrain && shape.value !== OWN ? { shape: shape.value } : {}),
        ...(start.value?.terrain && hour.value !== OWN ? { hour: hour.value } : {}),
      })
    : null,
)
/** Why the options give no scene, for the status line: "" while they do. */
const refusal = computed(() => (generated.value && !generated.value.ok ? `${generated.value.error}${generated.value.errors?.length ? `: ${generated.value.errors.join("; ")}` : ""}` : ""))
/** The sweep's progress, for the status line: "Drawing…" while it runs, then how many came back. */
const progress = computed(() => (busy.value ? `Drawing ${axis.value === "seeds" ? count.value : "the"} variants…` : tiles.value.length ? `${tiles.value.length} variant${tiles.value.length > 1 ? "s" : ""} drawn.` : ""))
const choices = computed(() => (generated.value?.ok ? paramChoices(generated.value.spec) : []))
const choice = computed(() => choices.value.find((c) => c.id === paramId.value) ?? choices.value[0])
watch(
  [choice, count],
  ([c, n]) => {
    if (c) valuesText.value = spreadValues(c, Number(n)).join(", ")
  },
  // On a remount the values typed before stay.
  { immediate: !valuesText.value },
)

function tileOf(v: SweepVariant, i: number, spec: unknown, what: string, dropped: string | null): Tile {
  const label = "seed" in v ? `seed ${v.seed}` : `${what} ${JSON.stringify(v.value)}`
  if (!v.ok) return { index: i, label, ok: false, spec, preview: null, dropped: null, issues: [], raster: null, calm: null, hidden: [], twin: null, error: v.errors?.length ? `${v.error}: ${v.errors.join("; ")}` : v.error }
  const hidden = [...new Set(v.subjects.flatMap((s) => s.hidden_in))]
  return {
    index: i,
    label,
    ok: true,
    spec,
    preview: v.preview ? `data:image/png;base64,${v.preview}` : null,
    dropped: v.previewDropped ? dropped : null,
    issues: v.issues,
    raster: v.raster,
    calm: v.bar ? v.bar.calm : null,
    hidden,
    twin: shippedTwin(spec),
    error: "",
  }
}

async function generate(seeds?: number[]) {
  if (busy.value) return
  note.value = ""
  kept.value = ""
  if (paletteError.value) return void (note.value = `Palette: ${paletteError.value}`)
  const g = generated.value
  if (!g) return void (note.value = "Pick a scene to start from.")
  if (!g.ok) return void (note.value = g.errors?.length ? `${g.error}: ${g.errors.join("; ")}` : g.error)
  let values: (number | string)[]
  let what = "seed"
  const param = axis.value === "param" ? choice.value : undefined
  if (axis.value === "seeds") values = seeds ?? seedRun(seed.value ?? 0, Number(count.value))
  else {
    if (!param) return void (note.value = "This scene has no parameter to vary.")
    const parsed = parseValues(valuesText.value)
    if (typeof parsed === "string") return void (note.value = `Values: ${parsed}`)
    values = parsed
    what = param.param.key
  }
  // The slot and palette are fixed for the whole sweep (the slot control is disabled while it runs).
  const at = slot.value
  const pal = palette.value
  busy.value = true
  tiles.value = []
  swept.value = { slot: at, palette: pal }
  try {
    for (let first = 0; first < values.length; first += CHUNK) {
      const part = values.slice(first, first + CHUNK)
      const opts = param ? { spec: g.spec, param: { ...param.param, values: part } } : { spec: g.spec, seeds: part }
      // The same specs lab.sweep draws, so Keep composes exactly the variant shown.
      const planned = sweepVariants(opts)
      const r = await lab.sweep({ ...opts, slot: at, ...(pal ? { palette: pal } : {}) })
      if (!r.ok || !planned.ok) {
        note.value = !r.ok ? r.error : (planned as { error: string }).error
        break
      }
      const dropped = r.previews?.reason ?? null
      r.variants.forEach((v, i) => tiles.value.push(tileOf(v, first + i, planned.variants[i]!.spec, what, dropped)))
    }
  } finally {
    busy.value = false
  }
  if (!note.value && tiles.value.length && tiles.value.every((t) => !t.ok)) note.value = "Every variant was refused: the reasons are on each one."
}

function shuffle() {
  const g = generated.value
  if (!g?.ok) return generate()
  const seeds = shuffleSeeds(g.spec, Number(count.value))
  if (seeds.length) seed.value = seeds[0]!
  axis.value = "seeds"
  return generate(seeds)
}

async function keep(t: Tile) {
  kept.value = ""
  // Into the slot the variants were drawn for, with the palette they were drawn in.
  const s = swept.value
  if (!s) return
  const r = await keepVariant(t.spec, s.slot, s.palette)
  kept.value = r.ok ? `Kept ${t.label} as ${s.slot.toUpperCase()}'s wallpaper (${r.file}). Export it below.` : `Not kept: ${r.errors?.length ? `${r.error}: ${r.errors.join("; ")}` : r.error}`
}

async function saveBundle() {
  exportNote.value = (await downloadBundle(slot.value)) || `Saved ${target()}.zip`
}
async function saveImage(type: "webp" | "png") {
  const w = Number(exportWidth.value) as ExportWidth
  exportNote.value = w === 1920 ? "" : `Drawing the ${type.toUpperCase()} at ${w} px…`
  exportNote.value = (await downloadWallpaper(slot.value, type, w)) || `Saved the ${type.toUpperCase()}, ${w} px wide`
}
const target = () => (slot.value === "a" ? state.look.name : (state.compare?.look.name ?? ""))
const fmt = (n: number) => (Math.round(n * 10) / 10).toString()
</script>

<template>
  <div class="stack" :data-reduced="state.reducedMotion || undefined">
    <Section title="Start" note="A scene to start from, restyled with one of the catalog's recipes. Nothing changes until you keep a variant.">
      <p v-if="!scenes.length" class="help wide">
        No scene to start from: the shipped looks wear photographs, and the lab ships no scene library. Write a scene in the Scene tab and compose it into this slot; its scene then starts here.
      </p>
      <div v-else class="l-field wide">
        <label class="l-label">scene</label>
        <Select v-model="from">
          <SelectTrigger aria-label="Generate start scene" class="l-input l-select">
            <SelectValue />
            <span class="l-chev">▾</span>
          </SelectTrigger>
          <SelectContent class="l-menu">
            <SelectItem v-for="s in scenes" :key="s.value" :value="s.value" :disabled="s.gl && noGl" class="l-menu-item">
              {{ s.label }}{{ s.gl ? (noGl ? " (needs WebGL2, which this browser lacks)" : " (WebGL)") : "" }}
            </SelectItem>
          </SelectContent>
        </Select>
      </div>
      <div class="l-field wide">
        <label class="l-label">style</label>
        <Select v-model="style">
          <SelectTrigger aria-label="Generate style" class="l-input l-select">
            <SelectValue />
            <span class="l-chev">▾</span>
          </SelectTrigger>
          <SelectContent class="l-menu">
            <SelectItem v-for="s in STYLES" :key="s" :value="s" class="l-menu-item">{{ s === "own" ? "the scene's own" : s }}</SelectItem>
          </SelectContent>
        </Select>
        <p class="help">{{ recipe }}</p>
      </div>
      <template v-if="start?.terrain">
        <div class="l-field">
          <label class="l-label">terrain shape</label>
          <Select v-model="shape">
            <SelectTrigger aria-label="Generate terrain shape" class="l-input l-select">
              <SelectValue />
              <span class="l-chev">▾</span>
            </SelectTrigger>
            <SelectContent class="l-menu">
              <SelectItem :value="OWN" class="l-menu-item">the scene's own</SelectItem>
              <SelectItem v-for="s in SHAPES" :key="s" :value="s" class="l-menu-item">{{ s }}</SelectItem>
            </SelectContent>
          </Select>
        </div>
        <div class="l-field">
          <label class="l-label">terrain hour</label>
          <Select v-model="hour">
            <SelectTrigger aria-label="Generate terrain hour" class="l-input l-select">
              <SelectValue />
              <span class="l-chev">▾</span>
            </SelectTrigger>
            <SelectContent class="l-menu">
              <SelectItem :value="OWN" class="l-menu-item">the scene's own</SelectItem>
              <SelectItem v-for="h in HOURS" :key="h" :value="h" class="l-menu-item">{{ h }}</SelectItem>
            </SelectContent>
          </Select>
        </div>
      </template>
      <p class="bad wide l-status" role="status" aria-label="Generate scene refusal">{{ refusal }}</p>
      <p v-if="generated?.ok" class="dim wide">
        Raster cost {{ fmt(generated.raster) }} of {{ LIMITS.raster }} passes{{ generated.gl ? "; drawn with WebGL2, baked into the WebP" : "" }}{{ generated.twin ? `; as it stands this is ${generated.twin}'s own wallpaper` : "" }}.
      </p>
    </Section>

    <Section title="Palette" note="The slot's look, or the look repainted from three seeds (as the Seeds tab does). Seeds apply to the slot only when you keep a variant.">
      <div class="wide row">
        <SegmentedControl v-model="slot" aria-label="Generate slot" class="seg" :disabled="busy">
          <SegmentedControlIndicator class="seg-ind" />
          <SegmentedControlItem value="a" class="l-chip" aria-label="Generate in slot A">Slot A</SegmentedControlItem>
          <SegmentedControlItem value="b" class="l-chip" aria-label="Generate in slot B">Slot B</SegmentedControlItem>
        </SegmentedControl>
        <SegmentedControl v-model="paletteFrom" aria-label="Generate palette" class="seg">
          <SegmentedControlIndicator class="seg-ind" />
          <SegmentedControlItem value="look" class="l-chip" aria-label="Palette from the look">Look</SegmentedControlItem>
          <SegmentedControlItem value="seeds" class="l-chip" aria-label="Palette from seeds">Seeds</SegmentedControlItem>
        </SegmentedControl>
      </div>
      <template v-if="paletteFrom === 'seeds'">
        <div class="l-field">
          <label class="l-label">base</label>
          <Input class="l-input l-mono" aria-label="Generate seed base" :value="seedBase" spellcheck="false" @value-change="(v: string) => ((seedsEdited = true), (seedBase = v.startsWith('#') ? v : `#${v}`))" />
        </div>
        <div class="l-field">
          <label class="l-label">accent</label>
          <Input class="l-input l-mono" aria-label="Generate seed accent" :value="seedAccent" spellcheck="false" @value-change="(v: string) => ((seedsEdited = true), (seedAccent = v.startsWith('#') ? v : `#${v}`))" />
        </div>
        <div class="l-field">
          <label class="l-label">contrast</label>
          <NumberInput class="l-num" :value="seedContrast" :min="30" :max="100" :step="1" @value-change="(v: number | null) => (seedContrast = v)">
            <NumberInputGroup class="l-num-group">
              <NumberInputDecrement aria-label="Decrease generate seed contrast" class="l-step">−</NumberInputDecrement>
              <NumberInputControl aria-label="Generate seed contrast" class="l-input l-mono" />
              <NumberInputIncrement aria-label="Increase generate seed contrast" class="l-step">+</NumberInputIncrement>
            </NumberInputGroup>
          </NumberInput>
        </div>
        <p class="bad wide l-status" role="status" aria-label="Seed palette problem">{{ paletteError }}</p>
      </template>
    </Section>

    <Section title="Variants" :note="`Up to ${SWEEP_MAX}, drawn on the default desktop (one window) and scored by the critique. A refused variant shows why.`">
      <div class="wide row">
        <SegmentedControl v-model="axis" aria-label="Generate vary" class="seg">
          <SegmentedControlIndicator class="seg-ind" />
          <SegmentedControlItem value="seeds" class="l-chip" aria-label="Vary seeds">Seeds</SegmentedControlItem>
          <SegmentedControlItem value="param" class="l-chip" aria-label="Vary one parameter">One parameter</SegmentedControlItem>
        </SegmentedControl>
        <SegmentedControl v-model="count" aria-label="Generate count" class="seg">
          <SegmentedControlIndicator class="seg-ind" />
          <SegmentedControlItem value="4" class="l-chip" aria-label="4 variants">4</SegmentedControlItem>
          <SegmentedControlItem value="8" class="l-chip" aria-label="8 variants">8</SegmentedControlItem>
        </SegmentedControl>
      </div>
      <template v-if="axis === 'seeds'">
        <div class="l-field">
          <label class="l-label">first seed</label>
          <NumberInput class="l-num" :value="seed" :min="0" :max="SEED_MAX" :step="1" @value-change="(v: number | null) => (seed = v === null ? null : Math.round(v))">
            <NumberInputGroup class="l-num-group">
              <NumberInputDecrement aria-label="Decrease generate first seed" class="l-step">−</NumberInputDecrement>
              <NumberInputControl aria-label="Generate first seed" class="l-input l-mono" />
              <NumberInputIncrement aria-label="Increase generate first seed" class="l-step">+</NumberInputIncrement>
            </NumberInputGroup>
          </NumberInput>
        </div>
      </template>
      <template v-else>
        <div class="l-field">
          <label class="l-label">parameter</label>
          <Select v-model="paramId">
            <SelectTrigger aria-label="Generate parameter" class="l-input l-select">
              <SelectValue />
              <span class="l-chev">▾</span>
            </SelectTrigger>
            <SelectContent class="l-menu">
              <SelectItem v-for="c in choices" :key="c.id" :value="c.id" class="l-menu-item">{{ c.label }}</SelectItem>
            </SelectContent>
          </Select>
        </div>
        <div class="l-field">
          <label class="l-label">values</label>
          <Input class="l-input l-mono" aria-label="Generate values" :value="valuesText" spellcheck="false" @value-change="(v: string) => (valuesText = v)" />
        </div>
      </template>
      <div class="wide row">
        <!-- The label stays "Generate" (its name begins with it); the status line below says it is drawing. -->
        <Button class="l-chip l-primary" aria-label="Generate variants" :disabled="busy || !scenes.length" @click="() => generate()">Generate</Button>
        <Button class="l-chip" aria-label="Shuffle seeds" :disabled="busy || !scenes.length" @click="shuffle">Shuffle</Button>
      </div>
      <p class="dim wide l-status" role="status" aria-label="Generate progress">{{ progress }}</p>
      <p class="bad wide l-status" role="status" aria-label="Generate result">{{ note }}</p>
    </Section>

    <p v-if="tiles.length && swept" class="dim">Drawn for slot {{ swept.slot.toUpperCase() }}{{ swept.palette ? ", with the seeds" : ", with its look's palette" }}: Keep keeps into that slot.</p>
    <section v-if="tiles.length" class="grid" aria-label="Generated variants" :aria-busy="busy">
      <article v-for="t in tiles" :key="t.index" class="tile" :class="{ refused: !t.ok }">
        <img v-if="t.preview" :src="t.preview" :alt="`Variant ${t.index + 1}, ${t.label}: the default desktop`" />
        <div v-else class="noimg">{{ t.ok ? (t.dropped ?? "no preview") : "refused" }}</div>
        <div class="meta">
          <strong>{{ t.label }}</strong>
          <template v-if="t.ok">
            <span :class="t.issues.length ? 'warn' : 'good'" :title="t.issues.join('\n')">critique: {{ t.issues.length ? `${t.issues.length} issue${t.issues.length > 1 ? "s" : ""}` : "clean" }}</span>
            <span class="dim">raster {{ fmt(t.raster ?? 0) }} of {{ LIMITS.raster }}</span>
          </template>
        </div>
        <ul v-if="t.ok && t.issues.length" class="issues">
          <li v-for="(i, k) in t.issues" :key="k">{{ i }}</li>
        </ul>
        <p v-if="t.twin" class="dim">{{ t.twin }}'s own wallpaper (the same scene and seed)</p>
        <p v-if="!t.ok" class="bad reason">{{ t.error }}</p>
        <Button v-if="t.ok" class="l-chip keep" @click="() => keep(t)">Keep variant {{ t.index + 1 }}</Button>
      </article>
    </section>
    <p class="l-status" :class="kept.startsWith('Not kept') ? 'bad' : 'good'" role="status" aria-label="Keep result">{{ kept }}</p>

    <Section title="Export" note="The slot's look as it ships: the bundle (look.toml, look.nix, the scene JSON and the WebP) or the wallpaper alone, 1920 px wide as the look names it, or wider for a larger output. A width is refused when the scene costs too much to draw at that size.">
      <div class="wide row">
        <SegmentedControl v-model="exportWidth" aria-label="Export width" class="seg">
          <SegmentedControlIndicator class="seg-ind" />
          <SegmentedControlItem v-for="w in EXPORT_WIDTHS" :key="w" :value="String(w)" class="l-chip" :aria-label="`${w} px wide`">{{ w }} px</SegmentedControlItem>
        </SegmentedControl>
      </div>
      <div class="wide row">
        <Button class="l-chip l-primary" :aria-label="`Download bundle (.zip) of slot ${slot.toUpperCase()}`" @click="saveBundle">Download bundle (.zip)</Button>
        <Button class="l-chip" aria-label="Generate download WebP" @click="() => saveImage('webp')">WebP</Button>
        <Button class="l-chip" aria-label="Generate download PNG" @click="() => saveImage('png')">PNG</Button>
      </div>
      <p class="dim wide l-status" role="status" aria-label="Export result">{{ exportNote }}</p>
    </Section>
  </div>
</template>

<style scoped>
.stack {
  display: grid;
  gap: 14px;
  min-width: 0;
}
/* Long scene names and reasons wrap or clip instead of widening the sheet. */
.stack :deep(.sec-body) {
  grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
}
.stack :deep(.l-select) {
  min-width: 0;
  overflow: hidden;
}
.row {
  display: flex;
  flex-wrap: wrap;
  gap: 8px;
  align-items: center;
}
.seg {
  position: relative;
  display: flex;
  gap: 2px;
  padding: 3px;
  border-radius: 999px;
  background: var(--lab-3);
}
.seg-ind {
  position: absolute;
  left: var(--segmented-control-indicator-left, 0);
  width: var(--segmented-control-indicator-width, 0);
  top: 3px;
  bottom: 3px;
  border-radius: 999px;
  background: var(--lab-4);
  z-index: 0;
  transition:
    left 220ms ease,
    width 220ms ease;
}
.seg :deep(.l-chip) {
  position: relative;
  z-index: 1;
  height: 30px;
  background: transparent !important;
}
.help,
.dim,
p {
  margin: 0;
  font-size: 12.5px;
  line-height: 1.5;
  color: var(--lab-dim);
}
.good {
  color: var(--lab-good);
}
.bad {
  color: var(--lab-bad);
}
.warn {
  color: var(--lab-text);
}
.grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(190px, 1fr));
  gap: 12px;
}
.tile {
  display: grid;
  gap: 8px;
  align-content: start;
  padding: 10px;
  border-radius: 18px;
  background: var(--lab-2);
}
.tile img,
.noimg {
  width: 100%;
  aspect-ratio: 16 / 9;
  border-radius: 10px;
  object-fit: cover;
  display: block;
}
.noimg {
  display: grid;
  place-items: center;
  padding: 8px;
  text-align: center;
  font-size: 12px;
  background: var(--lab-3);
  color: var(--lab-dim);
}
.meta {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 10px;
  align-items: baseline;
  font-size: 12.5px;
}
.meta strong {
  font: 600 12.5px var(--lab-mono);
}
.issues {
  margin: 0;
  padding-left: 16px;
  font-size: 11.5px;
  line-height: 1.45;
  color: var(--lab-dim);
}
.reason {
  font-size: 12px;
  overflow-wrap: anywhere;
}
.keep {
  justify-self: start;
  height: 30px;
  background: var(--lab-3);
}
[data-reduced] .seg-ind {
  transition: none;
}
</style>
