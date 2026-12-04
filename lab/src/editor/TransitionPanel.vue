<script setup lang="ts">
// Wallpaper transitions as scootbg draws them: pick a kind (or the look's
// own) and the look to go to, then play it or scrub its eased progress.
// The options are lab.transition's: each left empty is the incoming
// look's own (or scootbg's default).
import { computed, ref } from "vue"
import { Input } from "@ui-sdk/vue/input"
import { Slider, SliderControl, SliderIndicator, SliderThumb, SliderTrack } from "@ui-sdk/vue/slider"
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/vue/select"
import { lab } from "../agent"
import { state } from "../state"
import { PRESETS } from "../tokens/presets"
import { KINDS, type Kind } from "../transition/field"
import { tx, type TransitionOpts } from "../transition/player"
import { PHOTO_SET } from "../photo/photo"
import NumField from "./NumField.vue"
import Section from "./Section.vue"

/** null: the incoming look's own transition, as `look apply` runs it. */
const kind = ref<Kind | null>(null)
const target = ref<string>(PRESETS.find((p) => p.look.polarity !== state.look.polarity)?.name ?? PRESETS[0]?.name ?? "")
const scrub = ref(0.5)
const error = ref("")
const durationMs = ref<number | null>(null)
const feather = ref<number | null>(null)
const originX = ref<number | null>(null)
const originY = ref<number | null>(null)
const angle = ref<number | null>(null)
/** OWN: the look's own glow; NONE: no glow; COLOR: glowHex. */
const OWN = "@own"
const NONE = "@none"
const COLOR = "@color"
const glowMode = ref(OWN)
const glowHex = ref("#ffb36b")
const photo = ref(OWN)
/** The options as lab.transition takes them: only what is set. */
function options(): Omit<TransitionOpts, "from" | "to"> {
  return {
    ...(kind.value ? { kind: kind.value } : {}),
    ...(durationMs.value !== null ? { durationMs: durationMs.value } : {}),
    ...(feather.value !== null ? { feather: feather.value } : {}),
    ...(originX.value !== null && originY.value !== null ? { origin: { x: originX.value, y: originY.value } } : {}),
    ...(angle.value !== null ? { angle: angle.value } : {}),
    ...(glowMode.value === NONE ? { glow: null } : glowMode.value === COLOR ? { glow: glowHex.value } : {}),
    ...(photo.value !== OWN ? { photo: photo.value } : {}),
  }
}
const shown = computed(() => Math.round((tx.active ? tx.t : scrub.value) * 100) / 100)

async function run(play: boolean) {
  const from = state.basePreset
  const to = target.value === from ? (PRESETS.find((p) => p.name !== from)?.name ?? from) : target.value
  if ((originX.value === null) !== (originY.value === null)) {
    error.value = "origin needs both x and y (or neither, for the look's own)"
    return
  }
  const r = await lab.transition({ ...options(), from, to, ...(play ? { play: true } : { t: scrub.value }) })
  error.value = "error" in r ? String(r.error) : ""
  // Scrubbing goes back and forth between the same two looks.
  if (r.ok && !play) target.value = from
}
function onScrub(v: number) {
  scrub.value = v
  if (tx.active && !tx.playing) lab.seekTransition(v)
}
</script>

<template>
  <div class="stack">
    <Section title="Wallpaper transition" note="scootbg's transitions, with each look's own (wallpaper.transition, position, glow). The bar and the focus ring cross-fade with it, as scoot and scootbar do. Slot A ends on the look it goes to.">
      <div class="wide kinds">
        <button type="button" class="l-chip" :aria-pressed="kind === null" @click="kind = null">look's own</button>
        <button v-for="k in KINDS" :key="k" type="button" class="l-chip" :aria-pressed="kind === k" @click="kind = k">{{ k }}</button>
      </div>
      <div class="wide">
        <div class="l-label-row"><span class="l-label">to look</span></div>
        <Select :value="target" @value-change="(v: string | null) => v && (target = v)">
          <SelectTrigger aria-label="transition.to" class="l-input l-select">
            <SelectValue />
            <span class="l-chev">▾</span>
          </SelectTrigger>
          <SelectContent class="l-menu">
            <SelectItem v-for="p in PRESETS" :key="p.name" :value="p.name" class="l-menu-item">{{ p.name }}</SelectItem>
          </SelectContent>
        </Select>
      </div>
      <div class="wide">
        <div class="l-label-row"><span class="l-label">progress</span><span class="val">{{ shown }}</span></div>
        <Slider :model-value="scrub" :min="0" :max="1" :step="0.01" class="lab-slider" @update:model-value="onScrub">
          <SliderControl class="ls-control">
            <SliderTrack class="ls-track">
              <SliderIndicator class="ls-fill" />
              <SliderThumb aria-label="transition.t" class="ls-thumb" />
            </SliderTrack>
          </SliderControl>
        </Slider>
      </div>
    </Section>
    <Section title="Transition options" note="Each left empty is the incoming look's own, or scootbg's default. Feather sets wipe and grow's soft edge; origin is where grow and bloom open (output px, both or neither); angle turns wipe and curtain.">
      <NumField v-model="durationMs" label="duration (ms)" name="Transition duration (ms)" :min="50" :max="10000" :step="50" placeholder="auto" />
      <NumField v-model="feather" label="feather (px)" name="Transition feather (px)" :min="0" :max="8192" placeholder="auto" />
      <NumField v-model="originX" label="origin x (px)" name="Transition origin x (px)" :min="-100000" :max="100000" placeholder="auto" />
      <NumField v-model="originY" label="origin y (px)" name="Transition origin y (px)" :min="-100000" :max="100000" placeholder="auto" />
      <NumField v-model="angle" label="angle (°)" name="Transition angle (°)" :min="-360" :max="360" placeholder="auto" />
      <div class="l-field">
        <label class="l-label">glow</label>
        <Select v-model="glowMode">
          <SelectTrigger aria-label="Transition glow" class="l-input l-select">
            <SelectValue />
            <span class="l-chev">▾</span>
          </SelectTrigger>
          <SelectContent class="l-menu">
            <SelectItem :value="OWN" class="l-menu-item">the look's own</SelectItem>
            <SelectItem :value="NONE" class="l-menu-item">none</SelectItem>
            <SelectItem :value="COLOR" class="l-menu-item">a color</SelectItem>
          </SelectContent>
        </Select>
      </div>
      <div v-if="glowMode === COLOR" class="l-field">
        <label class="l-label">glow color</label>
        <Input class="l-input l-mono" aria-label="Transition glow color" :value="glowHex" spellcheck="false" @value-change="(v: string) => (glowHex = v.startsWith('#') ? v : `#${v}`)" />
      </div>
      <div class="l-field wide">
        <label class="l-label">incoming picture</label>
        <Select v-model="photo">
          <SelectTrigger aria-label="Transition photo" class="l-input l-select">
            <SelectValue />
            <span class="l-chev">▾</span>
          </SelectTrigger>
          <SelectContent class="l-menu">
            <SelectItem :value="OWN" class="l-menu-item">the look's own wallpaper</SelectItem>
            <SelectItem v-for="p in PHOTO_SET" :key="p.id" :value="p.id" class="l-menu-item">photo: {{ p.what }}</SelectItem>
          </SelectContent>
        </Select>
      </div>
    </Section>
    <div class="actions">
      <button type="button" class="l-chip l-primary" @click="run(true)">Play</button>
      <button type="button" class="l-chip" @click="run(false)">Freeze at progress</button>
      <button type="button" class="l-chip" :disabled="!tx.active" @click="lab.transition(null)">End</button>
    </div>
    <p v-if="tx.active" class="meta">{{ tx.kind }} {{ tx.fromName }} → {{ tx.toName }} · field {{ tx.fieldMs }} ms · frame {{ tx.frameMs }} ms · band {{ tx.band }} px</p>
    <p class="meta err l-status" role="status" aria-label="Transition result">{{ error }}</p>
  </div>
</template>

<style scoped>
.stack {
  display: grid;
  gap: 14px;
}
.kinds {
  display: flex;
  flex-wrap: wrap;
  gap: 6px;
}
.val {
  margin-left: auto;
  font: 600 13px var(--lab-mono);
}
.lab-slider {
  margin-top: 8px;
}
.actions {
  display: flex;
  gap: 8px;
  flex-wrap: wrap;
}
.meta {
  margin: 0;
  color: var(--lab-dim);
  font: 12px var(--lab-mono);
}
.err {
  color: #ff7a6b;
}
</style>
