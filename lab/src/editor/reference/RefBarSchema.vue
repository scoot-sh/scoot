<script setup lang="ts">
// lab_bar_schema, for a person: every field of a bar design with its type,
// range and the bar.toml key it sets, and the modules a section can hold.
// The JSON Schema itself is one Copy away.
import { lab } from "../../agent"
import CopyJson from "./CopyJson.vue"

type Node = Record<string, unknown>
const schema = lab.barSchema() as Node
const props = (schema.properties ?? {}) as Record<string, Node>
const required = new Set((schema.required as string[] | undefined) ?? [])
function typeOf(n: Node): string {
  if ("const" in n) return `= ${JSON.stringify(n.const)}`
  if (Array.isArray(n.enum)) return n.enum.map(String).join(" | ")
  if (n.type === "array") return "list of modules"
  const range = typeof n.minimum === "number" && typeof n.maximum === "number" ? ` ${n.minimum}–${n.maximum}` : ""
  return `${String(n.type ?? "object")}${range}`
}
const FIELDS = Object.entries(props).map(([key, n]) => ({ key, type: typeOf(n), req: required.has(key), help: typeof n.description === "string" ? n.description : "" }))
const MODULES = (((props.left?.items as Node | undefined)?.enum ?? []) as unknown[]).map(String)
</script>

<template>
  <dl class="l-ref-dl">
    <dt>Title</dt>
    <dd>{{ schema.title }}</dd>
    <dt>$id</dt>
    <dd><code class="l-ref-code">{{ schema.$id }}</code></dd>
    <dt>Dialect</dt>
    <dd><code class="l-ref-code">{{ schema.$schema }}</code></dd>
  </dl>
  <p class="l-ref-p">{{ schema.description }}</p>
  <h4 class="l-ref-h">Fields</h4>
  <ul class="l-ref-list" aria-label="Bar design fields">
    <li v-for="f in FIELDS" :key="f.key">
      <code>{{ f.key }}</code>
      <span class="l-ref-kind">{{ f.type }}{{ f.req ? " · required" : "" }}</span>
      <span v-if="f.help" class="l-ref-p">{{ f.help }}</span>
    </li>
  </ul>
  <h4 class="l-ref-h">Modules <span class="l-ref-kind">({{ MODULES.length }})</span></h4>
  <p class="l-ref-p">What <code class="l-ref-code">left</code>, <code class="l-ref-code">center</code> and <code class="l-ref-code">right</code> can hold, each module at most once across the three.</p>
  <ul class="l-ref-list" aria-label="Bar modules">
    <li v-for="m in MODULES" :key="m"><code>{{ m }}</code></li>
  </ul>
  <CopyJson what="bar schema" :data="() => lab.barSchema()" />
</template>
