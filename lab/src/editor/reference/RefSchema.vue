<script setup lang="ts">
// lab_wallpaper_schema, for a person: the spec's top-level keys and every
// layer type it takes, a long description folded to its first sentence. The
// whole JSON Schema (large: every primitive's params) is one Copy away.
import { lab } from "../../agent"
import { brief } from "./format"
import CopyJson from "./CopyJson.vue"
import SchemaEntry from "./SchemaEntry.vue"

type Node = Record<string, unknown>
const schema = lab.wallpaperSchema() as Node
const props = (schema.properties ?? {}) as Record<string, Node>
const required = new Set((schema.required as string[] | undefined) ?? [])
function typeOf(n: Node): string {
  if ("const" in n) return `= ${JSON.stringify(n.const)}`
  if (Array.isArray(n.enum)) return n.enum.map(String).join(" | ")
  const t = String(n.type ?? (n.oneOf ? "one of" : n.anyOf ? "any of" : "object"))
  const range = typeof n.minimum === "number" && typeof n.maximum === "number" ? ` ${n.minimum}–${n.maximum}` : ""
  const items = typeof n.maxItems === "number" ? ` (${n.minItems ?? 0}–${n.maxItems} items)` : ""
  return `${t}${range}${items}`
}
const TOP = Object.entries(props).map(([key, n]) => ({ key, type: typeOf(n), def: n.default === undefined ? "" : brief(n.default, 24), req: required.has(key), help: typeof n.description === "string" ? n.description : "" }))
const layerItems = ((props.layers?.items as Node | undefined)?.oneOf ?? []) as Node[]
const LAYERS = layerItems.map((n) => ({ type: String(((n.properties as Record<string, Node>)?.type?.const) ?? "?"), help: String(n.description ?? "") }))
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
  <ul class="l-ref-list" aria-label="The format">
    <li><SchemaEntry name="The scene format" :text="String(schema.description ?? '')" /></li>
  </ul>
  <h4 class="l-ref-h">Top-level keys</h4>
  <ul class="l-ref-list" aria-label="Top-level keys">
    <li v-for="t in TOP" :key="t.key">
      <SchemaEntry :name="t.key" :kind="`${t.type}${t.def ? ` · default ${t.def}` : ''}${t.req ? ' · required' : ''}`" :text="t.help" />
    </li>
  </ul>
  <h4 class="l-ref-h">Layer types <span class="l-ref-kind">({{ LAYERS.length }})</span></h4>
  <p class="l-ref-p">Each layer is an object with a <code class="l-ref-code">type</code> and that type's params (the Scene catalog lists them).</p>
  <ul class="l-ref-list" aria-label="Layer types">
    <li v-for="l in LAYERS" :key="l.type">
      <SchemaEntry :name="l.type" :text="l.help" />
    </li>
  </ul>
  <CopyJson what="scene schema" :data="() => lab.wallpaperSchema()" />
</template>
