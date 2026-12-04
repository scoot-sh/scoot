<script setup lang="ts">
// Three seeds → a whole palette (Linear's base/accent/contrast in OKLCH,
// Rune's lightness-stepped layers and contrast floors). Preview first; apply
// to A or B. Fonts, shape and effects are kept; a scene wallpaper is drawn
// again in the new colors (an image wallpaper is kept, and the note says so).
import { computed, ref } from "vue"
import { Input } from "@ui-sdk/vue/input"
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/vue/select"
import { Slider, SliderControl, SliderIndicator, SliderThumb, SliderTrack } from "@ui-sdk/vue/slider"
import { lab } from "../agent"
import { isModified, state } from "../state"
import { contrastRatio } from "../tokens/color"
import { scootPairs, formatRatio } from "../tokens/contrast"
import { derivePalette, resolveLook } from "../tokens/resolve"
import { generateFromSeeds } from "../tokens/seeds"
import { PRESETS } from "../tokens/presets"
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

// A new look from the same seeds (lab.generateLook): its name, and the look
// it starts from (fonts, shape, effects, desktop config) or a clean start.
// AUTO leaves `from` out (afterglow for dark seeds, linen for light); CLEAN
// is from: null. Neither can be a preset's name ([a-z0-9-]).
const AUTO = "@auto"
const CLEAN = "@clean"
const newName = ref("")
const newFrom = ref<string>(AUTO)
const newNote = ref("")
async function createLook() {
  if (busy.value) return
  const name = newName.value.trim()
  const from = newFrom.value === AUTO ? {} : { from: newFrom.value === CLEAN ? null : newFrom.value }
  // What the new look replaces: slot A starts from the shipped look, so the
  // edits kept for that look (a draft, or slot A's own) go. When those were
  // a look of the same name, the new look replaced it.
  const sameName = state.look.name === name ? state.basePreset : null
  const edited = new Set(Object.keys(state.drafts))
  if (isModified()) edited.add(state.basePreset)
  const r = await lab.generateLook({ seeds: { base: base.value, accent: accent.value, contrast: contrast.value }, name, ...from })
  if (!r.ok) {
    newNote.value = `Not created: ${r.error}${"errors" in r && r.errors?.length ? `: ${r.errors.join("; ")}` : ""}`
    return
  }
  const lost = [...edited].filter((n) => !state.drafts[n])
  const replaced = sameName !== null && lost.includes(sameName)
  newNote.value = createdNote(r.name, r.from, replaced, replaced ? lost.filter((n) => n !== sameName) : lost)
}

/** The New look status in the editor's words (the tool's note names its own options). */
function createdNote(name: string, from: string | null, replaced: boolean, lost: string[]): string {
  const start = from
    ? `It keeps ${from}'s fonts, shape, gap effects and desktop config; choose a clean start for scoot's defaults.`
    : "A clean start: scoot's default fonts and shape, no gap effects and the default desktop."
  const out = [`Created ${name} in slot A.`, start]
  if (replaced) out.push(`It replaced the look named ${name} that slot A held.`)
  if (lost.length) out.push(`Your edits to ${lost.join(", ")} were dropped.`)
  out.push("Set its title and description in Look → About, and its wallpaper in the Scene tab.")
  return out.join(" ")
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
    <Section title="New look" note="A whole new look in slot A from the seeds above, under its own name. It starts from a look's fonts, shape, effects and wallpaper scene, or from scoot's defaults.">
      <div class="l-field">
        <label class="l-label">name</label>
        <Input class="l-input l-mono" aria-label="New look name" placeholder="my-look" :value="newName" spellcheck="false" autocomplete="off" @value-change="(v: string) => (newName = v)" />
      </div>
      <div class="l-field">
        <label class="l-label">start from</label>
        <Select v-model="newFrom">
          <SelectTrigger aria-label="New look start" class="l-input l-select">
            <SelectValue />
            <span class="l-chev">▾</span>
          </SelectTrigger>
          <SelectContent class="l-menu">
            <SelectItem :value="AUTO" class="l-menu-item">afterglow or linen, by the seeds</SelectItem>
            <SelectItem :value="CLEAN" class="l-menu-item">a clean start (scoot's defaults)</SelectItem>
            <SelectItem v-for="p in PRESETS" :key="p.name" :value="p.name" class="l-menu-item">{{ p.look.title }}</SelectItem>
          </SelectContent>
        </Select>
      </div>
      <div class="wide actions">
        <button type="button" class="l-chip l-primary" @click="createLook">Create look</button>
      </div>
      <p class="note wide l-status" role="status" aria-label="New look result">{{ newNote }}</p>
    </Section>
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
