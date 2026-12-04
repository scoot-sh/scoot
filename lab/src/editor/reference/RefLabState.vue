<script setup lang="ts">
// lab_snapshot, for a person: the lab's settings, then each slot's look
// with what fails. Live: it follows the page as it changes.
import { computed } from "vue"
import { lab } from "../../agent"
import CopyJson from "./CopyJson.vue"

const snap = computed(() => lab.snapshot())
const on = computed(() => Object.entries(snap.value.surfaces).filter(([, v]) => v).map(([k]) => k))
const slots = computed(() => (["a", "b"] as const).flatMap((k) => (snap.value[k] ? [{ key: k, s: snap.value[k]! }] : [])))
const PALETTE_SHOWN = ["background", "surface", "foreground", "dim", "accent", "border", "urgent"] as const
</script>

<template>
  <dl class="l-ref-dl">
    <dt>Fidelity</dt>
    <dd>{{ snap.fidelity === "native" ? "scoot-native only" : "aspirational (gap effects drawn)" }}</dd>
    <dt>Output</dt>
    <dd>{{ snap.output }}</dd>
    <dt>Surfaces shown</dt>
    <dd>{{ on.join(", ") || "none" }}</dd>
    <dt>Bar popup</dt>
    <dd>{{ snap.popup }}</dd>
    <dt>Bar modules</dt>
    <dd>{{ snap.barLayout }}</dd>
    <dt>Photo</dt>
    <dd>{{ snap.photo ?? "none (the look's own wallpaper)" }}</dd>
    <dt>Workspace</dt>
    <dd>{{ snap.workspace + 1 }}, column {{ snap.focusedColumn + 1 }} focused</dd>
    <dt>Greeter</dt>
    <dd>{{ snap.greeter.open ? "open" : "closed" }} · {{ snap.greeter.variant }} · {{ snap.greeter.scenario }}</dd>
    <dt>WebMCP</dt>
    <dd>{{ snap.webmcp }}</dd>
  </dl>
  <template v-for="{ key, s } in slots" :key="key">
    <h4 class="l-ref-h">Slot {{ key.toUpperCase() }}: {{ s.title ?? s.name }}</h4>
    <dl class="l-ref-dl">
      <dt>Name</dt>
      <dd><code class="l-ref-code">{{ s.name }}</code></dd>
      <dt>Polarity</dt>
      <dd>{{ s.polarity }}</dd>
      <dt>Fonts</dt>
      <dd>{{ s.fonts.ui }}, {{ s.fonts.mono }} · {{ s.fonts.sizePt }} pt</dd>
      <dt>Radius, ring</dt>
      <dd>{{ s.radius }} px · ring {{ s.ring[0] }} px, inactive {{ s.ring[1] }} px</dd>
      <dt>Validation</dt>
      <dd :class="s.validation.length ? 'l-ref-bad' : 'l-ref-good'">{{ s.validation.length ? s.validation.map((v) => `${v.path}: ${v.message}`).join("; ") : "valid" }}</dd>
      <dt>Gap effects</dt>
      <dd>{{ s.gapsSet.length }} set, {{ s.gapsDrawn.length }} drawn{{ s.gapsSet.length ? `: ${s.gapsSet.join(", ")}` : "" }}</dd>
    </dl>
    <ul class="swatches" :aria-label="`Slot ${key.toUpperCase()} palette`">
      <li v-for="role in PALETTE_SHOWN" :key="role">
        <i :style="{ background: s.palette[role] }" aria-hidden="true" />
        <span>{{ role }}</span>
        <code class="l-ref-code">{{ s.palette[role] }}</code>
      </li>
    </ul>
    <table v-if="s.contrastFailures.length" class="l-ref-table">
      <caption>Contrast below WCAG (slot {{ key.toUpperCase() }})</caption>
      <thead>
        <tr><th scope="col">Pair</th><th scope="col" class="num">Ratio</th><th scope="col" class="num">Needs</th><th scope="col">scoot</th></tr>
      </thead>
      <tbody>
        <tr v-for="f in s.contrastFailures" :key="f.pair">
          <td>{{ f.pair }}</td>
          <td class="num">{{ f.ratio }}:1</td>
          <td class="num">{{ f.needs }}:1</td>
          <td>{{ f.refuses ? "refuses" : "warns" }}</td>
        </tr>
      </tbody>
    </table>
    <p v-else class="l-ref-p l-ref-good">Every palette pair passes WCAG.</p>
    <table v-if="s.apcaFailures.length" class="l-ref-table">
      <caption>Contrast below APCA (slot {{ key.toUpperCase() }})</caption>
      <thead>
        <tr><th scope="col">Pair</th><th scope="col" class="num">Lc</th><th scope="col" class="num">Needs</th></tr>
      </thead>
      <tbody>
        <tr v-for="f in s.apcaFailures" :key="f.pair">
          <td>{{ f.pair }}</td>
          <td class="num">{{ f.lc }}</td>
          <td class="num">{{ f.needs }}</td>
        </tr>
      </tbody>
    </table>
  </template>
  <CopyJson what="lab state" :data="() => lab.snapshot()" />
</template>

<style scoped>
.swatches {
  list-style: none;
  margin: 0;
  padding: 0;
  display: grid;
  grid-template-columns: repeat(2, minmax(0, 1fr));
  gap: 4px 12px;
  font-size: 12.5px;
}
.swatches li {
  display: flex;
  align-items: center;
  gap: 8px;
  min-width: 0;
}
.swatches i {
  flex: none;
  width: 14px;
  height: 14px;
  border-radius: 5px;
  box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.12);
}
.swatches span {
  color: var(--lab-dim);
}
.swatches code {
  margin-left: auto;
}
</style>
