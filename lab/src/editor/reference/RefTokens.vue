<script lang="ts">
import { ref as moduleRef } from "vue"
const filter = moduleRef("")
</script>

<script setup lang="ts">
// lab_describe_tokens, for a person: every token path lab_set_tokens takes,
// grouped as the tool groups them, with its type, range and fallback.
import { computed } from "vue"
import { lab } from "../../agent"
import { filterWords, kindSummary, matches } from "./format"
import CopyJson from "./CopyJson.vue"
import FilterField from "./FilterField.vue"

const d = lab.describeTokens()
interface Row {
  path: string
  kind: string
  extra: string
  help: string | null
}
const row = (t: Record<string, unknown>, extra: string): Row => ({ path: String(t.path), kind: kindSummary(t), extra, help: typeof t.help === "string" ? t.help : null })
const GROUPS: { title: string; note: string; rows: Row[] }[] = [
  {
    title: "Look",
    note: "Exported to look.toml.",
    rows: d.look.map((t) => row(t, ["required" in t && t.required ? "required" : "", "fallback" in t && t.fallback ? `falls back to ${String(t.fallback)}` : ""].filter(Boolean).join(" · "))),
  },
  { title: "Apps", note: "Per-app keys, exported to look.toml's [apps.<app>] tables.", rows: d.apps.map((t) => row(t, "")) },
  { title: "Lab", note: "Proposed tokens: gap effects, drawn only in aspirational mode and exported as comments.", rows: d.lab.map((t) => row(t, `gap:${t.gap}`)) },
  { title: "Desktop", note: "User config around a look, exported only in look.nix.", rows: d.desktop.map((t) => row(t, t.optional ? "optional (null unsets)" : "")) },
]
const total = GROUPS.reduce((n, g) => n + g.rows.length, 0)
const words = computed(() => filterWords(filter.value))
const shown = computed(() => GROUPS.map((g) => ({ ...g, rows: g.rows.filter((r) => matches(words.value, r.path, r.kind, r.extra, r.help)) })))
const count = computed(() => shown.value.reduce((n, g) => n + g.rows.length, 0))
const roles = computed(() => d.palette.filter((p) => matches(words.value, `palette.${p.role}`, p.help, p.fallback)))
</script>

<template>
  <p class="l-ref-p">{{ d.note }}</p>
  <dl class="l-ref-dl">
    <dt>Bundled fonts</dt>
    <dd>{{ d.fonts.bundled.join(", ") }}</dd>
  </dl>
  <FilterField v-model="filter" label="Filter tokens" :shown="count" :total="total" noun="paths" />
  <table v-if="roles.length" class="l-ref-table">
    <caption>Palette roles</caption>
    <thead>
      <tr><th scope="col">Role</th><th scope="col">When unset</th></tr>
    </thead>
    <tbody>
      <tr v-for="p in roles" :key="p.role">
        <td><code class="l-ref-code">{{ p.role }}</code></td>
        <td>{{ p.required ? "required" : p.fallback ? `falls back to ${p.fallback}` : "optional" }}</td>
      </tr>
    </tbody>
  </table>
  <template v-for="g in shown" :key="g.title">
    <template v-if="g.rows.length">
      <h4 class="l-ref-h">{{ g.title }} <span class="l-ref-kind">({{ g.rows.length }})</span></h4>
      <p class="l-ref-p">{{ g.note }}</p>
      <ul class="l-ref-list" :aria-label="`${g.title} tokens`">
        <li v-for="r in g.rows" :key="r.path">
          <code>{{ r.path }}</code>
          <span class="l-ref-kind">{{ r.kind }}{{ r.extra ? ` · ${r.extra}` : "" }}</span>
          <span v-if="r.help" class="l-ref-p">{{ r.help }}</span>
        </li>
      </ul>
    </template>
  </template>
  <CopyJson what="tokens" :data="() => lab.describeTokens()" />
</template>
