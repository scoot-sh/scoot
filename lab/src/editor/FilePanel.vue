<script setup lang="ts">
// Import and export look.toml. Export is valid for scoot as written; lab
// tokens ride along as trailing comments so they survive a round trip.
import { computed, ref } from "vue"
import { lab } from "../agent"
import { state } from "../state"
import { exportLook } from "../tokens/toml"
import { validateLook } from "../tokens/validate"
import { bundleEntries, exportBundle, wallpaperBytes } from "../design"
import { PRESETS } from "../tokens/presets"
import { SCENES, sceneByName } from "../wallpaper/library.ts"
import { storeZip } from "../tokens/zip"

const withLab = ref(true)
const text = computed(() => exportLook(state.look, { lab: withLab.value }))
const errors = computed(() => validateLook(state.look))
const pasted = ref("")
const result = ref<string>("")
function load(src: string) {
  const r = lab.importLook(src)
  result.value = r.ok ? `Loaded ${state.look.name}${r.warnings?.length ? ` (${r.warnings.length} warnings)` : ""}` : r.errors.map((e) => `${e.path}: ${e.message}`).join("\n")
}
async function onFile(e: Event) {
  const f = (e.target as HTMLInputElement).files?.[0]
  if (f) load(await f.text())
}
function download() {
  const a = document.createElement("a")
  a.href = URL.createObjectURL(new Blob([text.value], { type: "application/toml" }))
  a.download = "look.toml"
  a.click()
  URL.revokeObjectURL(a.href)
}
// look.nix: a home-manager module for ./scoot-looks/<name>/.
const bundle = computed(() => exportBundle("a"))
const nix = computed(() => (bundle.value.ok ? bundle.value.nix : ""))
const bundleNote = ref("")
async function downloadBundle() {
  const b = exportBundle("a")
  if (!b.ok) return
  bundleNote.value = ""
  let image: Uint8Array | null = null
  if (b.wallpaper) {
    // The image's own bytes (an upload stays the file it was), or the scene's WebP.
    const w = await wallpaperBytes("a")
    if (w.ok) image = w.data
    else bundleNote.value = `wallpaper not included: ${w.error}`
  }
  // Entries carry the folder look.nix expects, so unzipping beside home.nix is the whole setup.
  const a = document.createElement("a")
  a.href = URL.createObjectURL(new Blob([storeZip(bundleEntries(b, image))], { type: "application/zip" }))
  a.download = `${b.name}.zip`
  a.click()
  URL.revokeObjectURL(a.href)
}

// Generate wallpaper: a scene from a lab look (or the current one), reseeded, in this look's palette.
const scenes = computed(() => PRESETS.filter((p) => p.look.lab?.["wallpaper-scene"]).map((p) => p.name))
// Library scenes (src/scenes/) as "lib:<name>", after the looks' own.
const library = SCENES.map((s) => ({ value: `lib:${s.name}`, label: `${s.title}${s.gl ? " (WebGL)" : ""}` }))
const sceneFrom = ref(state.look.lab?.["wallpaper-scene"] ? "current" : (scenes.value[0] ?? ""))
const seed = ref(1)
const genNote = ref("")
async function generate() {
  const from = sceneFrom.value
  const base =
    from === "current"
      ? state.look.lab?.["wallpaper-scene"]
      : from.startsWith("lib:")
        ? sceneByName(from.slice(4))?.scene
        : PRESETS.find((p) => p.name === from)?.look.lab?.["wallpaper-scene"]
  if (!base) {
    genNote.value = "no scene to start from"
    return
  }
  genNote.value = "Rendering…"
  const r = await lab.composeWallpaper({ ...base, seed: Math.max(0, Math.round(seed.value)) })
  genNote.value = r.ok ? `Wallpaper ${r.file}: ${r.layers} layers, ${r.elements} elements` : `${r.error}${r.errors ? `: ${r.errors.join("; ")}` : ""}`
}
async function downloadWallpaper() {
  const w = await wallpaperBytes("a")
  if (!w.ok) {
    genNote.value = w.error
    return
  }
  const a = document.createElement("a")
  a.href = URL.createObjectURL(new Blob([w.data as Uint8Array<ArrayBuffer>]))
  a.download = w.name
  a.click()
  URL.revokeObjectURL(a.href)
}

const copied = ref(false)
async function copy() {
  try {
    await navigator.clipboard.writeText(text.value)
    copied.value = true
    setTimeout(() => (copied.value = false), 1400)
  } catch {
    /* clipboard blocked */
  }
}
</script>

<template>
  <div class="stack">
    <section class="card">
      <div class="head">
        <h3>Export</h3>
        <label class="opt"><input v-model="withLab" type="checkbox" /> include lab tokens as comments</label>
      </div>
      <p v-if="errors.length" class="bad">{{ errors.length }} validation issue{{ errors.length > 1 ? "s" : "" }}: {{ errors.map((e) => `${e.path} ${e.message}`).join("; ") }}</p>
      <p v-else class="good">Valid look.toml (schema 1).</p>
      <pre class="code">{{ text }}</pre>
      <div class="actions">
        <button type="button" class="l-chip l-primary" @click="download">Download look.toml</button>
        <button type="button" class="l-chip" @click="copy">{{ copied ? "Copied" : "Copy" }}</button>
      </div>
    </section>
    <section class="card">
      <div class="head">
        <h3>Use this look with Nix</h3>
      </div>
      <p>
        The bundle unzips to <code>scoot-looks/{{ state.look.name }}/</code>. Unzip it in the folder that holds your home.nix:
        <code>unzip {{ state.look.name }}.zip -d ~/.config/home-manager</code> (or wherever home.nix lives), then add
        <code>imports = [ ./scoot-looks/{{ state.look.name }}/look.nix ];</code>
      </p>
      <pre class="code">{{ nix }}</pre>
      <div class="actions">
        <button type="button" class="l-chip l-primary" @click="downloadBundle">Download bundle (.zip)</button>
      </div>
      <p v-if="bundleNote" class="bad">{{ bundleNote }}</p>
    </section>
    <section class="card">
      <h3>Generate wallpaper</h3>
      <p>Draws a scene in this look's palette and makes it the wallpaper. Change the seed for a new arrangement.</p>
      <div class="actions">
        <select v-model="sceneFrom" aria-label="Scene">
          <option v-if="state.look.lab?.['wallpaper-scene']" value="current">current scene</option>
          <option v-for="n in scenes" :key="n" :value="n">{{ n }} scene</option>
          <option v-for="s in library" :key="s.value" :value="s.value">{{ s.label }}</option>
        </select>
        <label class="opt">seed <input v-model.number="seed" type="number" min="0" max="2147483647" aria-label="Seed" /></label>
        <button type="button" class="l-chip l-primary" @click="generate">Generate wallpaper</button>
        <button type="button" class="l-chip" @click="downloadWallpaper">Download WebP</button>
      </div>
      <p v-if="genNote">{{ genNote }}</p>
    </section>
    <section class="card">
      <h3>Import</h3>
      <textarea v-model="pasted" class="paste" placeholder="Paste a look.toml…" spellcheck="false" />
      <div class="actions">
        <button type="button" class="l-chip l-primary" :disabled="!pasted" @click="load(pasted)">Load</button>
        <label class="l-chip">Open file…<input type="file" accept=".toml,text/plain" hidden @change="onFile" /></label>
      </div>
      <pre v-if="result" class="result">{{ result }}</pre>
    </section>
  </div>
</template>

<style scoped>
.stack {
  display: grid;
  gap: 14px;
}
.card {
  background: var(--lab-2);
  border-radius: 20px;
  padding: 16px 18px;
  display: grid;
  gap: 10px;
}
.head {
  display: flex;
  align-items: center;
  justify-content: space-between;
}
h3 {
  margin: 0;
  font-size: 15px;
  font-weight: 620;
}
.opt {
  font-size: 12.5px;
  color: var(--lab-dim);
  display: flex;
  gap: 6px;
  align-items: center;
}
.opt input {
  accent-color: var(--lab-accent);
}
p {
  margin: 0;
  font-size: 13px;
}
.good {
  color: var(--lab-good);
}
.bad {
  color: var(--lab-bad);
}
.code,
.result {
  margin: 0;
  max-height: 340px;
  overflow: auto;
  padding: 14px;
  border-radius: 14px;
  background: var(--lab-1);
  font: 12.5px/1.55 var(--lab-mono);
  color: var(--lab-dim);
  white-space: pre;
}
.paste {
  all: unset;
  min-height: 120px;
  padding: 12px 14px;
  border-radius: 14px;
  background: var(--lab-3);
  font: 12.5px/1.5 var(--lab-mono);
  white-space: pre;
}
.actions {
  display: flex;
  gap: 8px;
}
</style>
