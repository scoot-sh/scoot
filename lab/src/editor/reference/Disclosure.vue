<script lang="ts">
// Which disclosures are open, by title, for the page session: the editor
// mounts only the active tab, and coming back to it finds them as left.
import { reactive } from "vue"
const opened = reactive<Record<string, boolean>>({})
</script>

<script setup lang="ts">
// A titled card whose body opens and closes: the heading holds a button
// (aria-expanded, aria-controls), and the body is a region named by it.
// The body renders only while open, so a closed card costs nothing.
import { computed, useId } from "vue"

const props = defineProps<{ title: string; note?: string }>()
const id = useId()
const open = computed({ get: () => !!opened[props.title], set: (v: boolean) => (opened[props.title] = v) })
</script>

<template>
  <section class="disc">
    <h3>
      <button :id="`${id}-btn`" type="button" class="disc-btn" data-disclosure :aria-expanded="open" :aria-controls="`${id}-body`" @click="open = !open">
        <span>{{ title }}</span>
        <span class="chev" aria-hidden="true">{{ open ? "▴" : "▾" }}</span>
      </button>
    </h3>
    <p v-if="note" class="note">{{ note }}</p>
    <div v-if="open" :id="`${id}-body`" class="body" role="region" :aria-labelledby="`${id}-btn`">
      <slot />
    </div>
  </section>
</template>

<style scoped>
.disc {
  background: var(--lab-2);
  border-radius: 20px;
  padding: 6px 6px 6px;
}
h3 {
  margin: 0;
  font-size: 15px;
  font-weight: 620;
  letter-spacing: -0.01em;
}
.disc-btn {
  all: unset;
  box-sizing: border-box;
  display: flex;
  width: 100%;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 10px 12px;
  border-radius: 14px;
  cursor: pointer;
}
.disc-btn:hover {
  background: rgb(255 255 255 / 0.04);
}
.disc-btn:focus-visible {
  outline: 2px solid var(--lab-accent);
  outline-offset: 1px;
}
.chev {
  color: var(--lab-faint);
  font-size: 11px;
}
.note {
  margin: -4px 12px 8px;
  color: var(--lab-dim);
  font-size: 12.5px;
  line-height: 1.5;
}
.body {
  display: grid;
  gap: 12px;
  padding: 4px 12px 12px;
  min-width: 0;
}
</style>
