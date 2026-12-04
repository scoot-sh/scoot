<script lang="ts">
// The last preview, at module scope: the editor mounts only the active tab.
import { ref as moduleRef } from "vue"
import type { Slot as ModuleSlot } from "../../edit"

interface Shown {
  desktop: string
  wallpaper: string | null
  alt: string
  size: string
}
const slot = moduleRef<ModuleSlot>("a")
const layout = moduleRef<"empty" | "one-window" | "two-columns">("one-window")
const width = moduleRef<number | null>(null)
const shown = moduleRef<Shown | null>(null)
const note = moduleRef("")
const busy = moduleRef(false)
</script>

<script setup lang="ts">
// lab_preview: the slot's desktop as it ships (native mode) under one of
// scoot's default layouts, and its wallpaper alone, as the tool returns them.
import { SegmentedControl, SegmentedControlIndicator, SegmentedControlItem } from "@ui-sdk/vue/segmented-control"
import { lab } from "../../agent"
import { state } from "../../state"
import { PREVIEW } from "../../critique/picture"
import NumField from "../NumField.vue"
import SlotChoice from "./SlotChoice.vue"

const LAYOUTS = [
  { value: "empty", label: "Empty" },
  { value: "one-window", label: "One window" },
  { value: "two-columns", label: "Two columns" },
] as const

async function draw() {
  if (busy.value) return
  busy.value = true
  note.value = "Drawing the preview…"
  const at = slot.value
  const lay = layout.value
  try {
    const r = await lab.preview({ slot: at, layout: lay, ...(width.value === null ? {} : { width: width.value }) })
    if (!r.ok) {
      note.value = `Not drawn: ${r.error}`
      return
    }
    const look = at === "a" ? state.look : state.compare?.look
    const label = LAYOUTS.find((l) => l.value === lay)!.label.toLowerCase()
    shown.value = {
      desktop: `data:${r.mime};base64,${r.desktop}`,
      wallpaper: r.wallpaper ? `data:${r.mime};base64,${r.wallpaper}` : null,
      alt: `Slot ${at.toUpperCase()}, ${look?.title ?? look?.name ?? "the look"}, as it ships: the wallpaper under the ${label} layout, with the bar and windows drawn as blocks`,
      size: `${r.width}×${r.height}`,
    }
    note.value = `Drew slot ${at.toUpperCase()} at ${r.width}×${r.height}, ${label}.${r.dropped ? ` ${r.dropped}.` : ""}`
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="l-ref-row">
    <SlotChoice v-model="slot" what="Preview" />
    <SegmentedControl v-model="layout" aria-label="Preview layout" class="l-seg">
      <SegmentedControlIndicator class="l-seg-ind" />
      <SegmentedControlItem v-for="l in LAYOUTS" :key="l.value" :value="l.value" class="l-chip">{{ l.label }}</SegmentedControlItem>
    </SegmentedControl>
  </div>
  <div class="l-ref-row end">
    <NumField v-model="width" label="width (px)" name="Preview width (px)" :min="PREVIEW.min" :max="PREVIEW.max" :step="40" :placeholder="String(PREVIEW.width)" />
    <button type="button" class="l-chip l-primary" @click="draw">Draw preview</button>
  </div>
  <p class="l-ref-p l-status" role="status" aria-label="Preview result">{{ note }}</p>
  <figure v-if="shown" class="fig" :aria-busy="busy">
    <img class="l-ref-img" :src="shown.desktop" :alt="shown.alt" />
    <figcaption class="l-ref-p">The desktop, {{ shown.size }}: a model drawn from the lab's rects and colors, text as bars.</figcaption>
  </figure>
  <figure v-if="shown?.wallpaper" class="fig">
    <img class="l-ref-img" :src="shown.wallpaper" alt="The same wallpaper alone, with no windows or bar" />
    <figcaption class="l-ref-p">The wallpaper alone.</figcaption>
  </figure>
</template>

<style scoped>
.end {
  align-items: flex-end;
}
.fig {
  margin: 0;
  display: grid;
  gap: 6px;
}
</style>
