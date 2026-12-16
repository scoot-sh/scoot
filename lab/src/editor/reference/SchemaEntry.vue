<script lang="ts">
// Which entries are open, by name, for the page session, as Disclosure
// keeps its cards: coming back to the tab finds them as left.
import { reactive } from "vue"
const opened = reactive<Record<string, boolean>>({})
</script>

<script setup lang="ts">
// One entry of a schema card: its name, its type and what it does. A long
// description shows its first sentence, and the heading becomes a button
// (aria-expanded, aria-controls) that shows the rest. The folded text stays
// in the page as hidden="until-found": out of the accessibility tree and
// the tab order, but find-in-page still finds it and opens the entry. (A
// browser without until-found treats it as plain hidden.)
import { computed, useId } from "vue"
import { splitLead } from "./format"

const props = defineProps<{ name: string; kind?: string; text: string }>()
const id = useId()
const parts = computed(() => splitLead(props.text))
const open = computed({ get: () => !!opened[props.name], set: (v: boolean) => (opened[props.name] = v) })
</script>

<template>
  <button v-if="parts.rest" type="button" class="head" data-disclosure :aria-expanded="open" :aria-controls="`${id}-rest`" @click="open = !open">
    <span class="label">
      <code>{{ name }}</code>{{ kind ? " " : "" }}<span v-if="kind" class="l-ref-kind">{{ kind }}</span>
    </span>
    <span class="chev" aria-hidden="true">{{ open ? "▴" : "▾" }}</span>
  </button>
  <template v-else>
    <code>{{ name }}</code>
    <span v-if="kind" class="l-ref-kind">{{ kind }}</span>
  </template>
  <div v-if="text" class="l-ref-p">
    <span>{{ parts.lead }}</span>
    <span v-if="parts.rest && !open" aria-hidden="true">&nbsp;…</span>
    <div v-if="parts.rest" :id="`${id}-rest`" class="rest" :hidden="open ? false : 'until-found'" @beforematch="open = true">{{ parts.rest }}</div>
  </div>
</template>

<style scoped>
/* Over the entry's own padding, so the whole top of it takes the tap. */
.head {
  all: unset;
  box-sizing: border-box;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  min-height: 44px;
  margin: -8px -10px 0;
  padding: 8px 10px 4px;
  border-radius: 12px;
  cursor: pointer;
}
.head:hover {
  background: rgb(255 255 255 / 0.04);
}
.head:focus-visible {
  outline: 2px solid var(--lab-accent);
  outline-offset: 1px;
}
.label {
  display: grid;
  gap: 3px;
  min-width: 0;
}
.chev {
  color: var(--lab-faint);
  font-size: 11px;
}
/* Open, the rest runs on from the first sentence. Closed, it keeps the
   browser's own hiding (an inline box would show). */
.rest:not([hidden]) {
  display: inline;
}
</style>
