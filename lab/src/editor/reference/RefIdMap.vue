<script lang="ts">
// The last ID map, at module scope: the editor mounts only the active tab.
import { ref as moduleRef } from "vue"
import type { Slot as ModuleSlot } from "../../edit"
import type { IdMapShown } from "./idmap"

const slot = moduleRef<ModuleSlot>("a")
const view = moduleRef<"color" | "raw">("color")
const width = moduleRef<number | null>(null)
const shown = moduleRef<IdMapShown | null>(null)
const note = moduleRef("")
const busy = moduleRef(false)
</script>

<script setup lang="ts">
// lab_wallpaper_id_map: the slot's scene's G-buffer as a picture (a hue
// per layer, or the raw bytes), with every layer ID in a table, which is
// what the picture says in words. The Scene tab maps the scene being
// edited instead (Map this scene).
import { SegmentedControl, SegmentedControlIndicator, SegmentedControlItem } from "@ui-sdk/vue/segmented-control"
import NumField from "../NumField.vue"
import { drawIdMap, idCount } from "./idmap"
import IdMapResult from "./IdMapResult.vue"
import SlotChoice from "./SlotChoice.vue"

async function draw() {
  if (busy.value) return
  busy.value = true
  note.value = "Drawing the ID map…"
  const at = slot.value
  try {
    const r = await drawIdMap({ slot: at, view: view.value, width: width.value, what: `Slot ${at.toUpperCase()}'s scene` })
    if (!r.ok) {
      note.value = `Not drawn: ${r.error}`
      return
    }
    shown.value = r.shown
    note.value = `Drew slot ${at.toUpperCase()}'s ID map: ${idCount(r.shown)}.`
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="l-ref-row">
    <SlotChoice v-model="slot" what="ID map" />
    <SegmentedControl v-model="view" aria-label="ID map view" class="l-seg">
      <SegmentedControlIndicator class="l-seg-ind" />
      <SegmentedControlItem value="color" class="l-chip">Color</SegmentedControlItem>
      <SegmentedControlItem value="raw" class="l-chip">Raw</SegmentedControlItem>
    </SegmentedControl>
  </div>
  <div class="l-ref-row end">
    <NumField v-model="width" label="width (px)" name="ID map width (px)" :min="64" :max="1920" :step="64" placeholder="960" />
    <button type="button" class="l-chip l-primary" @click="draw">Draw ID map</button>
  </div>
  <p class="l-ref-p l-status" role="status" aria-label="ID map result">{{ note }}</p>
  <IdMapResult v-if="shown" :shown="shown" />
</template>

<style scoped>
.end {
  align-items: flex-end;
}
</style>
