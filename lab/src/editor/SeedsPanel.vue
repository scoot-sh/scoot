<script setup lang="ts">
// Three seeds → a whole palette (Linear's base/accent/contrast in OKLCH,
// Rune's lightness-stepped layers and contrast floors). Preview first; apply
// to A or B. Fonts, shape and effects are kept; a scene wallpaper is drawn
// again in the new colors (an image wallpaper is kept, and the note says so).
import { computed, ref } from "vue"
import { Slider, SliderControl, SliderIndicator, SliderThumb, SliderTrack } from "@ui-sdk/vue/slider"
import { lab } from "../agent"
import { state } from "../state"
import { contrastRatio } from "../tokens/color"
import { scootPairs, formatRatio } from "../tokens/contrast"
import { derivePalette, resolveLook } from "../tokens/resolve"
import { generateFromSeeds } from "../tokens/seeds"
import TokenField from "./TokenField.vue"
import Section from "./Section.vue"

const base = ref(state.look.palette.background ?? "#161616")
const accent = ref(state.look.palette.accent ?? "#d97757")
const contrast = ref(60)
/** A seed field takes any color its field passes (a #rrggbb). */
const seeds = { base, accent }
function seed(which: keyof typeof seeds, v: unknown): null {
  if (typeof v === "string") seeds[which].value = v
  return null
}
const preview = computed(() => generateFromSeeds({ base: base.value, accent: accent.value, contrast: contrast.value }, "preview", state.look))
const pal = computed(() => derivePalette(preview.value.look.palette))
const pairs = computed(() => scootPairs(resolveLook(preview.value.look)).filter((p) => p.refuses))
const ROLES = ["background", "surface", "foreground", "dim", "accent", "hover", "focus", "border", "urgent", "accent-fg"] as const
const busy = ref(false)
const note = ref("")
async function apply(slot: "a" | "b") {
  if (busy.value) return
  if (slot === "b" && !state.compare) lab.compare(state.basePreset)
  busy.value = true
  note.value = `Applying to ${slot.toUpperCase()}…`
  try {
    const r = await lab.generateFromSeeds({ base: base.value, accent: accent.value, contrast: contrast.value }, slot)
    const to = `Applied to ${slot.toUpperCase()}`
    if (!r.ok) note.value = `Not applied: ${"error" in r ? r.error : "the seeds were refused"}`
    else if ("wallpaper" in r && r.wallpaper?.ok) note.value = `${to}; the wallpaper scene is drawn again in these colors (${r.wallpaper.file}).`
    else note.value = `${to}; ${"wallpaperNote" in r && r.wallpaperNote ? r.wallpaperNote : "the look has no wallpaper image"}.`
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="stack">
    <Section title="Seeds" note="Base sets polarity and the neutral ladder; accent is pushed until it reaches 3:1; contrast (30–100) widens every step.">
      <TokenField path="seed.base" label="base" :kind="{ type: 'color' }" :value="base" :apply="(v) => seed('base', v)" />
      <TokenField path="seed.accent" label="accent" :kind="{ type: 'color' }" :value="accent" :apply="(v) => seed('accent', v)" />
      <div class="wide contrast">
        <div class="l-label-row"><span class="l-label">contrast</span><span class="val">{{ contrast }}</span></div>
        <Slider v-model="contrast" :min="30" :max="100" :step="1" class="lab-slider">
          <SliderControl class="ls-control">
            <SliderTrack class="ls-track">
              <SliderIndicator class="ls-fill" />
              <SliderThumb aria-label="seed.contrast" class="ls-thumb" />
            </SliderTrack>
          </SliderControl>
        </Slider>
      </div>
    </Section>
    <div class="preview" :style="{ background: pal.background, color: pal.foreground }">
      <div class="pv-surface" :style="{ background: pal.surface }">
        <div class="pv-title">Seeded look</div>
        <div class="pv-dim" :style="{ color: pal.dim }">dim text on surface · {{ formatRatio(contrastRatio(pal.dim, pal.surface)) }}:1</div>
        <div class="pv-row" :style="{ background: pal.selection, color: pal['selection-text'] }">Selected row</div>
        <div class="pv-ring" :style="{ boxShadow: `0 0 0 2px ${pal.focus}` }" />
        <div class="pv-ring inactive" :style="{ boxShadow: `0 0 0 2px ${pal.border}` }" />
      </div>
      <div class="chips">
        <span v-for="role in ROLES" :key="role" class="role">
          <i :style="{ background: pal[role] }" />{{ role }}
        </span>
      </div>
      <div class="ansi"><i v-for="(c, i) in preview.look.terminal?.colors" :key="i" :style="{ background: c }" /></div>
    </div>
    <div class="checks">
      <span v-for="p in pairs" :key="p.name" :class="{ ok: p.passWcag }">{{ p.passWcag ? "✓" : "✕" }} {{ p.name }} {{ formatRatio(p.ratio) }}</span>
    </div>
    <div class="actions">
      <button type="button" class="l-chip l-primary" :disabled="busy" @click="apply('a')">Apply to A</button>
      <button type="button" class="l-chip" :disabled="busy" @click="apply('b')">Apply to B</button>
    </div>
    <p class="note" role="status" aria-label="Seeds result">{{ note }}</p>
  </div>
</template>

<style scoped>
.stack {
  display: grid;
  gap: 14px;
}
.contrast .val {
  margin-left: auto;
  font: 600 13px var(--lab-mono);
}
.lab-slider {
  margin-top: 8px;
}
.preview {
  border-radius: 22px;
  padding: 16px;
  display: grid;
  gap: 14px;
}
.pv-surface {
  position: relative;
  border-radius: 16px;
  padding: 16px;
  display: grid;
  gap: 8px;
}
.pv-title {
  font-weight: 650;
  font-size: 16px;
}
.pv-dim {
  font-size: 13px;
}
.pv-row {
  padding: 8px 12px;
  border-radius: 10px;
  font-size: 13.5px;
}
.pv-ring {
  position: absolute;
  right: 18px;
  top: 18px;
  width: 44px;
  height: 30px;
  border-radius: 7px;
}
.pv-ring.inactive {
  right: 72px;
}
.chips {
  display: flex;
  flex-wrap: wrap;
  gap: 6px 12px;
  font: 12px var(--lab-mono);
}
.role {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}
.role i {
  width: 12px;
  height: 12px;
  border-radius: 4px;
  box-shadow: inset 0 0 0 1px rgb(128 128 128 / 0.35);
}
.ansi {
  display: grid;
  grid-template-columns: repeat(16, 1fr);
  height: 16px;
  border-radius: 6px;
  overflow: hidden;
}
.checks {
  display: grid;
  gap: 4px;
  font: 12.5px var(--lab-mono);
  color: var(--lab-bad);
}
.checks .ok {
  color: var(--lab-good);
}
.actions {
  display: flex;
  gap: 8px;
}
.note {
  margin: 0;
  min-height: 1lh;
  font-size: 12.5px;
  color: var(--lab-dim, inherit);
  overflow-wrap: anywhere;
}
</style>

<style>
.ls-control {
  height: 26px;
  display: flex;
  align-items: center;
}
.ls-track {
  position: relative;
  width: 100%;
  height: 6px;
  border-radius: 999px;
  background: var(--lab-4);
}
.ls-fill {
  position: absolute;
  height: 100%;
  border-radius: 999px;
  background: var(--lab-accent);
}
.ls-thumb {
  position: absolute;
  top: 50%;
  width: 22px;
  height: 22px;
  border-radius: 50%;
  background: #f4f4f2;
  box-shadow: 0 2px 8px rgb(0 0 0 / 0.4);
  translate: -50% -50%;
  outline: none;
}
/* ui-sdk's thumb holds the focused range input. */
.ls-thumb:focus-visible,
.ls-thumb:has(:focus-visible) {
  box-shadow: 0 0 0 3px rgb(217 119 87 / 0.6);
}
</style>
