<script setup lang="ts">
// The look picker's options (lab_set_picker): focus a look by name, and the
// wallpaper it is worn with (its own, or another look's), in one step each
// where the keys take one step at a time.
import { computed, ref } from "vue"
import { lab } from "../agent"
import { state } from "../state"
import { focusedLook } from "../scene/picker/control"
import { clampIndex, filtered, wallpapersFor } from "../scene/picker/model"
import OptGroup from "./OptGroup.vue"
import OptSelect from "./OptSelect.vue"

const note = ref("")
const said = (r: { ok: boolean; error?: string }) => (note.value = r.ok ? "" : `Not set: ${r.error}`)
const looks = computed(() => filtered(state.picker.query).map((l) => ({ value: l.name, label: l.title })))
const look = computed(() => focusedLook())
const walls = computed(() => (look.value ? wallpapersFor(look.value).map((w, i) => ({ value: w.from, label: i === 0 ? "its own" : `${w.title}'s` })) : []))
const wall = computed(() => walls.value[clampIndex(state.picker.wallpaper, walls.value.length)]?.value ?? "")
</script>

<template>
  <OptGroup title="Look picker" surface="picker" :note="note">
    <template v-if="look">
      <OptSelect label="look" name="Picker look" :value="look.name" :options="looks" @set="(v) => said(lab.setPicker({ focus: v }))" />
      <OptSelect label="wallpaper" name="Picker wallpaper" :value="wall" :options="walls" @set="(v) => said(lab.setPicker({ wallpaper: v }))" />
    </template>
    <span v-else class="opt-k">no look matches “{{ state.picker.query }}”</span>
  </OptGroup>
</template>
