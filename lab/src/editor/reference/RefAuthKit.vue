<script setup lang="ts">
// lab_auth_kit_report, for a person: the scrim the auth kit solved over the
// wallpaper, and every text it measured against the pixels behind it.
// Live: it follows the kit as it measures again.
import { computed } from "vue"
import { lab } from "../../agent"
import { state } from "../../state"
import { pct } from "./format"
import CopyJson from "./CopyJson.vue"

const r = computed(() => lab.authKitReport())
const failing = computed(() => r.value.inks.filter((i: { ratio: number; need: number }) => i.ratio < i.need).length)
</script>

<template>
  <div v-if="!state.surfaces.authkit" class="l-ref-row">
    <p class="l-ref-p">The kit measures while it is shown; this is its last report.</p>
    <button type="button" class="l-chip" @click="lab.setAuthKit({})">Show the auth kit</button>
  </div>
  <p v-if="!r.view" class="l-ref-p">Nothing measured yet.</p>
  <template v-else>
    <dl class="l-ref-dl">
      <dt>View</dt>
      <dd>{{ r.view }}</dd>
      <dt>Wallpaper sampled</dt>
      <dd>{{ r.sampled ? "yes" : "no (the default scrim)" }}</dd>
      <dt>Scrim</dt>
      <dd>text column {{ pct(r.scrim.text) }}, subject side {{ pct(r.scrim.subject) }}</dd>
      <dt>Reached 4.5:1</dt>
      <dd :class="r.reached ? 'l-ref-good' : 'l-ref-bad'">{{ r.reached ? "yes" : "no: the scrim's cap stopped short" }}</dd>
      <dt>Lowest</dt>
      <dd>{{ r.worst === null ? "–" : `${r.worst}:1` }}{{ failing ? `, ${failing} below its bar` : "" }}</dd>
    </dl>
    <table class="l-ref-table">
      <caption>Every text, against the pixels behind it ({{ r.inks.length }})</caption>
      <thead>
        <tr><th scope="col">Text</th><th scope="col" class="num">Ratio</th><th scope="col" class="num">Needs</th></tr>
      </thead>
      <tbody>
        <tr v-for="(i, k) in r.inks" :key="k">
          <td>{{ i.label }}</td>
          <td class="num" :class="i.ratio < i.need ? 'l-ref-bad' : ''">{{ i.ratio }}:1</td>
          <td class="num">{{ i.need }}:1</td>
        </tr>
      </tbody>
    </table>
  </template>
  <CopyJson what="auth kit report" :data="() => lab.authKitReport()" />
</template>
