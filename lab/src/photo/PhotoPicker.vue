<script setup lang="ts">
// The photo scene option: show the look over a photo instead of its own
// wallpaper, as `scootbg set PHOTO` does natively. One of the test set,
// a file of your own or a link; nothing is uploaded.
import { computed, ref } from "vue"
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/vue/select"
import { state } from "../state"
import { clearPhoto, photoFromFile, photoFromUrl, PHOTO_SET } from "./photo"

const error = ref<string | null>(null)
const link = ref("")
const fileEl = ref<HTMLInputElement | null>(null)
const picked = computed({
  get: () => PHOTO_SET.find((p) => state.photo?.url === p.image)?.id ?? (state.photo ? "custom" : "none"),
  set: (v: string | null) => {
    error.value = null
    if (!v || v === "none") clearPhoto()
    else if (v === "file") fileEl.value?.click()
    else if (v !== "custom") error.value = photoFromUrl(v)
  },
})
async function onFile(e: Event) {
  const f = (e.target as HTMLInputElement).files?.[0]
  if (f) error.value = await photoFromFile(f, f.name)
}
function onLink() {
  if (link.value.trim()) error.value = photoFromUrl(link.value.trim())
}
</script>

<template>
  <div class="l-capsule photo">
    <Select v-model="picked">
      <SelectTrigger aria-label="Photo wallpaper" class="l-chip">
        <span class="lbl">Photo</span><SelectValue /><span class="l-chev">▾</span>
      </SelectTrigger>
      <SelectContent class="l-menu">
        <SelectItem value="none" class="l-menu-item">The look's own wallpaper</SelectItem>
        <SelectItem v-for="p in PHOTO_SET" :key="p.id" :value="p.id" class="l-menu-item">{{ p.id }}: {{ p.what }}</SelectItem>
        <SelectItem v-if="state.photo && picked === 'custom'" value="custom" class="l-menu-item">{{ state.photo.name }}</SelectItem>
        <SelectItem value="file" class="l-menu-item">A file of your own…</SelectItem>
      </SelectContent>
    </Select>
    <input ref="fileEl" type="file" accept="image/png,image/jpeg,image/gif,image/webp" hidden aria-label="Photo file" @change="onFile" />
    <input v-model="link" class="l-chip link" type="url" placeholder="or an image link" aria-label="Photo link" @keydown.enter="onLink" />
    <span v-if="error" class="err" role="alert">{{ error }}</span>
  </div>
</template>

<style scoped>
.photo {
  flex-wrap: wrap;
}
.lbl {
  color: var(--lab-faint);
  margin-right: 6px;
}
.link {
  width: 15em;
  background: transparent;
  border: 0;
  color: inherit;
  font: inherit;
}
.err {
  color: #ff9a8a;
  font-size: 12px;
}
</style>
