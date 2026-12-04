<script lang="ts">
// The last ID map, at module scope: the editor mounts only the active tab.
import { ref as moduleRef } from "vue"
import type { Slot as ModuleSlot } from "../../edit"

interface IdRow {
  r: number
  layer: number
  type: string
  subs: number
  depth: [number, number]
  share: number
}
const slot = moduleRef<ModuleSlot>("a")
const view = moduleRef<"color" | "raw">("color")
const shown = moduleRef<{ slot: ModuleSlot; view: string; url: string; size: string; ids: IdRow[]; uncovered: number; channels: string } | null>(null)
const note = moduleRef("")
const busy = moduleRef(false)
</script>

<script setup lang="ts">
// lab_wallpaper_id_map: the slot's scene's G-buffer as a picture (a hue
// per layer, or the raw bytes), with every layer ID in a table, which is
// what the picture says in words.
import { SegmentedControl, SegmentedControlIndicator, SegmentedControlItem } from "@ui-sdk/vue/segmented-control"
import { lab } from "../../agent"
import { pct } from "./format"
import SlotChoice from "./SlotChoice.vue"

async function draw() {
  if (busy.value) return
  busy.value = true
  note.value = "Drawing the ID map…"
  const at = slot.value
  const v = view.value
  try {
    const r = await lab.wallpaperIdMap({ slot: at, view: v })
    if (!r.ok) {
      note.value = `Not drawn: ${r.error}${"errors" in r && r.errors?.length ? `: ${r.errors.join("; ")}` : ""}`
      return
    }
    shown.value = { slot: at, view: r.view, url: r.dataUrl, size: `${r.width}×${r.height}`, ids: r.ids as IdRow[], uncovered: r.uncovered, channels: r.channels }
    note.value = `Drew slot ${at.toUpperCase()}'s ID map: ${r.ids.length} layer ID${r.ids.length === 1 ? "" : "s"}.`
  } finally {
    busy.value = false
  }
}
const alt = (s: NonNullable<typeof shown.value>) =>
  `Slot ${s.slot.toUpperCase()}'s scene ID map, ${s.view === "raw" ? "the raw G-buffer bytes" : "a hue per layer, lighter nearer"}: ${s.ids.map((i) => `${i.type} ${pct(i.share)}`).join(", ")}`
</script>

<template>
  <div class="l-ref-row">
    <SlotChoice v-model="slot" what="ID map" />
    <SegmentedControl v-model="view" aria-label="ID map view" class="l-seg">
      <SegmentedControlIndicator class="l-seg-ind" />
      <SegmentedControlItem value="color" class="l-chip">Color</SegmentedControlItem>
      <SegmentedControlItem value="raw" class="l-chip">Raw</SegmentedControlItem>
    </SegmentedControl>
    <button type="button" class="l-chip l-primary" @click="draw">Draw ID map</button>
  </div>
  <p class="l-ref-p l-status" role="status" aria-label="ID map result">{{ note }}</p>
  <template v-if="shown">
    <img class="l-ref-img" :src="shown.url" :alt="alt(shown)" />
    <table class="l-ref-table">
      <caption>Layer IDs, {{ shown.size }}</caption>
      <thead>
        <tr><th scope="col" class="num">ID</th><th scope="col">Layer</th><th scope="col" class="num">Subs</th><th scope="col">Depth</th><th scope="col" class="num">Covers</th></tr>
      </thead>
      <tbody>
        <tr v-for="i in shown.ids" :key="i.r">
          <td class="num">{{ i.r }}</td>
          <td>{{ i.layer }}: {{ i.type }}</td>
          <td class="num">{{ i.subs }}</td>
          <td>{{ i.depth[0] === i.depth[1] ? i.depth[0] : `${i.depth[0]}–${i.depth[1]}` }}</td>
          <td class="num">{{ pct(i.share) }}</td>
        </tr>
      </tbody>
    </table>
    <p class="l-ref-p">{{ pct(shown.uncovered) }} has no solid layer. {{ shown.channels }}.</p>
  </template>
</template>
