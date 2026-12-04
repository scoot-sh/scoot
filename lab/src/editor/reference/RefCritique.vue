<script lang="ts">
// The last critique, at module scope: the editor mounts only the active tab.
import { ref as moduleRef } from "vue"
import type { Slot as ModuleSlot } from "../../edit"
import type { Critique as ModuleCritique } from "../../design"

const slot = moduleRef<ModuleSlot>("a")
const result = moduleRef<{ slot: ModuleSlot; c: ModuleCritique } | null>(null)
const note = moduleRef("")
const busy = moduleRef(false)
</script>

<script setup lang="ts">
// lab_critique, for a person: every check the tool runs on a slot's look,
// as lists and tables. Run on demand: the image metrics read pixels.
import { computed } from "vue"
import { lab } from "../../agent"
import { fmt, pct } from "./format"
import CopyJson from "./CopyJson.vue"
import SlotChoice from "./SlotChoice.vue"

async function run() {
  if (busy.value) return
  busy.value = true
  note.value = "Running the critique…"
  const at = slot.value
  try {
    const r = await lab.critique(at)
    if (!r.ok) {
      note.value = `Not run: ${r.error}`
      return
    }
    result.value = { slot: at, c: r }
    note.value = `Slot ${at.toUpperCase()}, ${r.look} (${r.mode}): ${r.issues.length ? `${r.issues.length} issue${r.issues.length > 1 ? "s" : ""}` : "no issues"}.`
  } finally {
    busy.value = false
  }
}
const c = computed(() => result.value?.c ?? null)
/** The pairs the scene draws that fail either bar, per mode. */
const drawnFails = computed(() =>
  c.value ? (["native", "aspirational"] as const).map((mode) => ({ mode, all: c.value!.contrast.drawn[mode].length, fails: c.value!.contrast.drawn[mode].filter((p) => !p.passWcag || !p.passApca) })) : [],
)
</script>

<template>
  <div class="l-ref-row">
    <SlotChoice v-model="slot" what="Critique" />
    <button type="button" class="l-chip l-primary" @click="run">Run critique</button>
  </div>
  <p class="l-ref-p l-status" role="status" aria-label="Critique result">{{ note }}</p>
  <template v-if="c">
    <h4 class="l-ref-h">Issues</h4>
    <ul v-if="c.issues.length" class="issues">
      <li v-for="(i, k) in c.issues" :key="k">{{ i }}</li>
    </ul>
    <p v-else class="l-ref-p l-ref-good">None.</p>

    <h4 class="l-ref-h">Validation</h4>
    <p class="l-ref-p" :class="c.validation.length ? 'l-ref-bad' : 'l-ref-good'">
      {{ c.validation.length ? c.validation.map((v) => `${v.path}: ${v.message}`).join("; ") : "The look is valid." }}
    </p>

    <table v-if="c.contrast.failures.length" class="l-ref-table">
      <caption>Palette pairs below WCAG</caption>
      <thead>
        <tr><th scope="col">Pair</th><th scope="col" class="num">Ratio</th><th scope="col" class="num">Needs</th><th scope="col">scoot</th></tr>
      </thead>
      <tbody>
        <tr v-for="f in c.contrast.failures" :key="f.pair">
          <td>{{ f.pair }}</td>
          <td class="num">{{ f.ratio }}:1</td>
          <td class="num">{{ f.needs }}:1</td>
          <td>{{ f.refuses ? "refuses" : "warns" }}</td>
        </tr>
      </tbody>
    </table>
    <table v-if="c.contrast.apca.length" class="l-ref-table">
      <caption>Palette pairs below APCA</caption>
      <thead>
        <tr><th scope="col">Pair</th><th scope="col" class="num">Lc</th><th scope="col" class="num">Needs</th></tr>
      </thead>
      <tbody>
        <tr v-for="f in c.contrast.apca" :key="f.pair">
          <td>{{ f.pair }}</td>
          <td class="num">{{ f.lc }}</td>
          <td class="num">{{ f.needs }}</td>
        </tr>
      </tbody>
    </table>
    <template v-for="d in drawnFails" :key="d.mode">
      <table v-if="d.fails.length" class="l-ref-table">
        <caption>As drawn, {{ d.mode }}: {{ d.fails.length }} of {{ d.all }} pairs below a bar</caption>
        <thead>
          <tr><th scope="col">Pair</th><th scope="col">Where</th><th scope="col" class="num">Ratio</th><th scope="col" class="num">Lc</th></tr>
        </thead>
        <tbody>
          <tr v-for="p in d.fails" :key="p.pair + p.where">
            <td>{{ p.pair }}</td>
            <td>{{ p.where }}</td>
            <td class="num" :class="{ 'l-ref-bad': !p.passWcag }">{{ p.ratio }} / {{ p.needs }}</td>
            <td class="num" :class="{ 'l-ref-bad': !p.passApca }">{{ p.lc }} / {{ p.lcNeeds }}</td>
          </tr>
        </tbody>
      </table>
      <p v-else class="l-ref-p l-ref-good">As drawn, {{ d.mode }}: all {{ d.all }} pairs pass.</p>
    </template>

    <h4 class="l-ref-h">Gap effects</h4>
    <dl class="l-ref-dl">
      <dt>Drawn ({{ c.mode }})</dt>
      <dd>{{ c.gaps.drawn.map((g) => `${g.id} (${g.cost})`).join(", ") || "none" }}</dd>
      <dt>Cost drawn</dt>
      <dd>{{ Object.entries(c.gaps.costs).filter(([, n]) => n).map(([k, n]) => `${n} ${k}`).join(", ") || "nothing" }}</dd>
      <dt>Cost of all set</dt>
      <dd>{{ Object.entries(c.gaps.setCosts).filter(([, n]) => n).map(([k, n]) => `${n} ${k}`).join(", ") || "nothing" }}</dd>
    </dl>

    <h4 class="l-ref-h">Wallpaper</h4>
    <dl class="l-ref-dl">
      <dt>Scene</dt>
      <dd>{{ c.wallpaper.scene ? `yes: ${c.wallpaper.elements ?? "?"} elements, raster ${c.wallpaper.raster ?? "?"}` : "no (an image or a color)" }}</dd>
      <dt>Bar band</dt>
      <dd :class="c.wallpaper.bar.calm === false ? 'l-ref-bad' : ''">
        {{ c.wallpaper.bar.band }} px, {{ c.wallpaper.bar.calm === null ? "not measured" : c.wallpaper.bar.calm ? "calm" : "busy" }}{{ c.wallpaper.bar.stdev !== null ? ` (spread ${c.wallpaper.bar.stdev})` : "" }}{{ c.wallpaper.bar.note ? `: ${c.wallpaper.bar.note}` : "" }}
      </dd>
      <dt>Wallpaper showing</dt>
      <dd>{{ pct(c.wallpaper.visibleShare) }} of the output</dd>
    </dl>
    <table v-if="c.wallpaper.subjects.length" class="l-ref-table">
      <caption>Subjects on the workspace as it stands</caption>
      <thead>
        <tr><th scope="col">Subject</th><th scope="col">At</th><th scope="col">Shown</th><th scope="col">Hidden in</th></tr>
      </thead>
      <tbody>
        <tr v-for="(s, k) in c.wallpaper.subjects" :key="k">
          <td>{{ s.type }}</td>
          <td class="num">{{ s.x }}, {{ s.y }}</td>
          <td :class="s.visible ? 'l-ref-good' : 'l-ref-bad'">{{ s.visible ? "visible" : "hidden" }}, {{ pct(s.shown) }}{{ s.covered_by ? `, under ${s.covered_by}` : "" }}</td>
          <td>{{ s.hidden_in.join(", ") || "none" }}</td>
        </tr>
      </tbody>
    </table>
    <p v-else class="l-ref-p">No focal subject.</p>
    <table class="l-ref-table">
      <caption>scoot's default layouts</caption>
      <thead>
        <tr><th scope="col">Layout</th><th scope="col" class="num">Showing</th><th scope="col">Subjects</th></tr>
      </thead>
      <tbody>
        <tr v-for="l in c.wallpaper.layouts" :key="l.name">
          <td>{{ l.label }}</td>
          <td class="num">{{ pct(l.visibleShare) }}</td>
          <td>
            {{ l.subjects.map((s) => `${s.type} ${s.visible ? "visible" : "hidden"}`).join(", ") || "none" }}{{ l.coversAll ? " (the columns fill the output)" : "" }}
          </td>
        </tr>
      </tbody>
    </table>

    <template v-if="c.wallpaper.image">
      <h4 class="l-ref-h">Image metrics (advisory, at {{ c.wallpaper.image.size.w }}×{{ c.wallpaper.image.size.h }} before grain)</h4>
      <dl class="l-ref-dl">
        <dt>Busyness under windows</dt>
        <dd>{{ c.wallpaper.image.busy.map((b) => `${b.layout}: ${b.sobel ?? "–"}`).join(", ") }}</dd>
        <dt>Salience in the {{ c.wallpaper.image.focal.composition }} third</dt>
        <dd>{{ pct(c.wallpaper.image.focal.share) }}</dd>
        <dt>Subject at thumbnail size</dt>
        <dd>{{ c.wallpaper.image.thumbnail.map((t) => `${t.type}: ${t.ratio === null ? "–" : `${t.ratio}:1`}`).join(", ") || "no subject" }}</dd>
        <dt>Banding</dt>
        <dd>
          longest flat run {{ c.wallpaper.image.banding.run }} px, grain {{ c.wallpaper.image.banding.grain }}{{
            c.wallpaper.image.banding.at ? ` (at ${c.wallpaper.image.banding.at.x}, ${c.wallpaper.image.banding.at.y}, a ${c.wallpaper.image.banding.at.axis})` : ""
          }}
        </dd>
        <dt>Drift from the palette</dt>
        <dd>{{ c.wallpaper.image.palette.drift === null ? "–" : `ΔE ${fmt(c.wallpaper.image.palette.drift)}` }}</dd>
      </dl>
      <table class="l-ref-table">
        <caption>Dominant colors</caption>
        <thead>
          <tr><th scope="col">Color</th><th scope="col" class="num">Share</th><th scope="col">Nearest role</th><th scope="col" class="num">ΔE</th></tr>
        </thead>
        <tbody>
          <tr v-for="k in c.wallpaper.image.palette.clusters" :key="k.hex">
            <td><i class="sw" :style="{ background: k.hex }" aria-hidden="true" /><code class="l-ref-code">{{ k.hex }}</code></td>
            <td class="num">{{ pct(k.share) }}</td>
            <td>{{ k.role }}</td>
            <td class="num">{{ fmt(k.deltaE) }}</td>
          </tr>
        </tbody>
      </table>
    </template>
    <p v-else class="l-ref-p">No image metrics: the slot has no picture to measure.</p>
    <CopyJson what="critique" :data="() => result?.c" />
  </template>
</template>

<style scoped>
.issues {
  margin: 0;
  padding-left: 18px;
  font-size: 12.5px;
  line-height: 1.5;
  color: var(--lab-text);
}
.sw {
  display: inline-block;
  width: 11px;
  height: 11px;
  margin-right: 6px;
  border-radius: 4px;
  vertical-align: -1px;
}
</style>
