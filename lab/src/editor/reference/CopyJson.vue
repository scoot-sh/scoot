<script setup lang="ts">
// "Copy JSON" for a reference panel: the data exactly as the tool returns
// it, to the clipboard, with what happened in a status line.
import { onBeforeUnmount, ref } from "vue"

const props = defineProps<{ what: string; data: () => unknown }>()
const note = ref("")
let timer: ReturnType<typeof setTimeout> | undefined
async function copy() {
  clearTimeout(timer)
  try {
    await navigator.clipboard.writeText(JSON.stringify(props.data(), null, 2))
    note.value = `Copied the ${props.what} JSON to the clipboard.`
  } catch {
    note.value = "Not copied: the browser refused the clipboard."
  }
  // The line clears itself, so the next copy is announced again.
  timer = setTimeout(() => (note.value = ""), 4000)
}
onBeforeUnmount(() => clearTimeout(timer))
</script>

<template>
  <div class="copy">
    <button type="button" class="l-chip" :aria-label="`Copy JSON (${what})`" @click="copy">Copy JSON</button>
    <p class="l-status note" role="status" :aria-label="`Copy result (${what})`">{{ note }}</p>
  </div>
</template>

<style scoped>
.copy {
  display: flex;
  align-items: center;
  gap: 10px;
  flex-wrap: wrap;
}
.copy .l-chip {
  height: 30px;
  background: var(--lab-3);
}
.note {
  margin: 0;
  color: var(--lab-dim);
  font-size: 12.5px;
}
</style>
