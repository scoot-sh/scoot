<script setup lang="ts">
// Reference: what the lab's read-only tools return, laid out for a person.
// Each card is one tool (lab_snapshot, lab_preview, lab_critique,
// lab_wallpaper_id_map, lab_describe_tokens, lab_describe_catalog,
// lab_wallpaper_schema, lab_bar_schema, lab_describe_greeter,
// lab_auth_kit_report), calls
// the same window.lab function, and offers its JSON as the tool returns it.
import Disclosure from "./reference/Disclosure.vue"
import RefAuthKit from "./reference/RefAuthKit.vue"
import RefBarSchema from "./reference/RefBarSchema.vue"
import RefCatalog from "./reference/RefCatalog.vue"
import RefCritique from "./reference/RefCritique.vue"
import RefGreeter from "./reference/RefGreeter.vue"
import RefIdMap from "./reference/RefIdMap.vue"
import RefLabState from "./reference/RefLabState.vue"
import RefPreview from "./reference/RefPreview.vue"
import RefSchema from "./reference/RefSchema.vue"
import RefTokens from "./reference/RefTokens.vue"
</script>

<template>
  <div class="stack">
    <Disclosure title="Lab state" note="Both slots' looks, what fails, and the lab's settings. Follows the page live."><RefLabState /></Disclosure>
    <Disclosure title="Preview" note="A slot's desktop as it ships, under one of scoot's default layouts."><RefPreview /></Disclosure>
    <Disclosure title="Critique" note="Every check on a slot's look: contrast as drawn, gap effects, the bar band, subjects and image metrics."><RefCritique /></Disclosure>
    <Disclosure title="Scene ID map" note="The scene's layer IDs, the map a style stage's layer scope reads."><RefIdMap /></Disclosure>
    <Disclosure title="Tokens" note="Every token path the editor and lab.setTokens take."><RefTokens /></Disclosure>
    <Disclosure title="Scene catalog" note="The rules of a wallpaper scene, and every primitive, prop, program and style stage."><RefCatalog /></Disclosure>
    <Disclosure title="Scene schema" note="The JSON Schema a scene spec is checked against."><RefSchema /></Disclosure>
    <Disclosure title="Bar schema" note="The JSON Schema a bar design is checked against: every field and the bar.toml key it sets."><RefBarSchema /></Disclosure>
    <Disclosure title="Greeter" note="What the greeter mock can show, and what it shows now."><RefGreeter /></Disclosure>
    <Disclosure title="Auth kit report" note="The auth kit's scrim and each text's contrast over the pixels behind it."><RefAuthKit /></Disclosure>
  </div>
</template>

<style scoped>
.stack {
  display: grid;
  gap: 10px;
  min-width: 0;
}
</style>
