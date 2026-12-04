<script lang="ts">
import { ref as moduleRef } from "vue"
const filter = moduleRef("")
</script>

<script setup lang="ts">
// lab_describe_catalog, for a person: the rules a scene follows, then every
// primitive, 3D prop, shader program and style stage with its parameters.
// The filter narrows the four lists; the rules stay.
import { computed } from "vue"
import { lab } from "../../agent"
import { brief, filterWords, kindSummary, matches } from "./format"
import CopyJson from "./CopyJson.vue"
import FilterField from "./FilterField.vue"

const d = lab.describeCatalog()
type Params = Record<string, Record<string, unknown>>
const params = (p: Params) => Object.entries(p).map(([name, k]) => ({ name, kind: kindSummary(k), def: k.default === undefined ? null : brief(k.default, 48), help: typeof k.help === "string" ? k.help : "" }))
const RULES: [string, string][] = [
  ["Canvas", d.canvas],
  ["Colors", d.colors],
  ["Positions", d.positions],
  ["Composition", d.composition],
  ["Keep clear", d.keepClear],
  ["Layer order", d.order],
  ["Filters", d.filters],
  ["Raster cost", d.raster],
  ["WebGL layers", d.gl],
  ["Terrain light", d.light],
  ["Terrain shapes", d.shapes],
  ["scene3d", d.scene3d],
]
const primitives = d.primitives.map((p) => ({
  name: p.type,
  help: p.help,
  flags: [`CPU ${p.cost}`, p.subject ? "subject" : p.subjectWhen ? "subject by param" : "", p.gl ? "WebGL2" : "", p.wraps ? "filter" : ""].filter(Boolean).join(" · "),
  params: params(p.params as Params),
}))
const props = d.props.map((p) => ({ name: p.kind, help: p.help, flags: "", params: params(p.params as Params) }))
const programs = Object.entries(d.programs).map(([name, p]) => ({ name, help: p.help, flags: `params: ${p.params.join(", ")}`, params: [] as ReturnType<typeof params> }))
const stages = d.styleChain.stages.map((s) => ({ name: s.type, help: s.help, flags: `class ${s.class.n} (${s.class.name}) · ${s.kind}${s.gbuffer ? " · reads the G-buffer" : ""}`, params: params(s.params as Params) }))
const LISTS = [
  { title: "Primitives", items: primitives },
  { title: "3D props (scene3d)", items: props },
  { title: "Shader programs", items: programs },
  { title: "Style stages", items: stages },
]
const total = LISTS.reduce((n, l) => n + l.items.length, 0)
const words = computed(() => filterWords(filter.value))
const shown = computed(() => LISTS.map((l) => ({ ...l, items: l.items.filter((i) => matches(words.value, i.name, i.help, i.flags, ...i.params.map((p) => p.name))) })))
const count = computed(() => shown.value.reduce((n, l) => n + l.items.length, 0))
</script>

<template>
  <dl class="l-ref-dl">
    <dt>Spec version</dt>
    <dd>{{ d.version }}</dd>
    <template v-for="(v, k) in d.limits" :key="k">
      <dt>Limit: {{ k }}</dt>
      <dd>{{ v }}</dd>
    </template>
    <dt>Palette roles</dt>
    <dd>{{ d.roles.join(", ") }}</dd>
  </dl>
  <h4 class="l-ref-h">Rules</h4>
  <dl class="rules">
    <template v-for="[t, text] in RULES" :key="t">
      <dt>{{ t }}</dt>
      <dd>{{ text }}</dd>
    </template>
  </dl>
  <h4 class="l-ref-h">Styles</h4>
  <dl class="rules">
    <template v-for="(text, k) in d.styles" :key="k">
      <dt>{{ k }}</dt>
      <dd>{{ text }}</dd>
    </template>
  </dl>
  <FilterField v-model="filter" label="Filter the catalog" :shown="count" :total="total" noun="entries" />
  <template v-for="l in shown" :key="l.title">
    <template v-if="l.items.length">
      <h4 class="l-ref-h">{{ l.title }} <span class="l-ref-kind">({{ l.items.length }})</span></h4>
      <ul class="l-ref-list" :aria-label="l.title">
        <li v-for="i in l.items" :key="i.name">
          <h5 class="name"><code>{{ i.name }}</code></h5>
          <span v-if="i.flags" class="l-ref-kind">{{ i.flags }}</span>
          <span class="l-ref-p">{{ i.help }}</span>
          <dl v-if="i.params.length" class="params" :aria-label="`${i.name} parameters`">
            <template v-for="p in i.params" :key="p.name">
              <dt><code>{{ p.name }}</code></dt>
              <dd>
                <span class="l-ref-kind">{{ p.kind }}{{ p.def !== null ? ` · default ${p.def}` : "" }}</span>
                <span v-if="p.help" class="l-ref-p">{{ p.help }}</span>
              </dd>
            </template>
          </dl>
        </li>
      </ul>
    </template>
  </template>
  <CopyJson what="scene catalog" :data="() => lab.describeCatalog()" />
</template>

<style scoped>
.rules {
  margin: 0;
  display: grid;
  gap: 4px;
  font-size: 12.5px;
  line-height: 1.5;
}
.rules dt {
  font-weight: 600;
  margin-top: 6px;
}
.rules dd {
  margin: 0;
  color: var(--lab-dim);
  overflow-wrap: anywhere;
}
.name {
  margin: 0;
  font-size: 13px;
}
.params {
  margin: 4px 0 0;
  display: grid;
  grid-template-columns: minmax(0, 0.7fr) minmax(0, 2fr);
  gap: 4px 10px;
}
.params dd {
  margin: 0;
  display: grid;
  gap: 1px;
  min-width: 0;
}
</style>
