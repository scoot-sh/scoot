<script setup lang="ts">
// A drawn ID map: the picture with its alt text, every layer ID in a
// table (what the picture says in words), and what no layer covers.
import { idMapAlt, type IdMapShown } from "./idmap"
import { pct } from "./format"

defineProps<{ shown: IdMapShown }>()
</script>

<template>
  <img class="l-ref-img" :src="shown.url" :alt="idMapAlt(shown)" />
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
