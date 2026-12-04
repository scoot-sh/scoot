<script setup lang="ts">
// Import and export look.toml, for the edited slot (the head's slot switch,
// slot.ts). Export is valid for scoot as written; lab tokens ride along as
// trailing comments so they survive a round trip. Load shipped file always
// loads into slot A, and says so.
import { computed, onBeforeUnmount, ref } from "vue"
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/vue/select"
import { PRESETS } from "../tokens/presets"
import { lab } from "../agent"
import { state } from "../state"
import { exportLook } from "../tokens/toml"
import { validateLook } from "../tokens/validate"
import { exportBundle } from "../design"
import { downloadBundle } from "./download"
import { editLook, editSlot, editSlotName } from "./slot"

const withLab = ref(true)
const text = computed(() => exportLook(editLook.value, { lab: withLab.value }))
const errors = computed(() => validateLook(editLook.value))
const pasted = ref("")
const result = ref<string>("")
function load(src: string) {
  const r = lab.importLook(src, editSlot.value)
  result.value = r.ok
    ? `Loaded ${editLook.value.name} into ${editSlotName.value}${r.warnings?.length ? ` (${r.warnings.length} warnings)` : ""}`
    : `Not loaded into ${editSlotName.value}:\n${r.errors.map((e) => `${e.path}: ${e.message}`).join("\n")}`
}
// The file input stays out of the tab order: its button opens it.
const fileEl = ref<HTMLInputElement | null>(null)
async function onFile(e: Event) {
  const input = e.target as HTMLInputElement
  const f = input.files?.[0]
  // Cleared, so choosing the same file again loads it again.
  input.value = ""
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
const bundle = computed(() => exportBundle(editSlot.value))
const nix = computed(() => (bundle.value.ok ? bundle.value.nix : ""))
const bundleNote = ref("")
async function saveBundle() {
  bundleNote.value = await downloadBundle(editSlot.value)
}

const copied = ref(false)
/** What the last Copy did, for the status line: "" until a press. */
const copyNote = ref("")
let copyTimer: ReturnType<typeof setTimeout> | undefined
async function copy() {
  clearTimeout(copyTimer)
  try {
    await navigator.clipboard.writeText(text.value)
    copied.value = true
    copyNote.value = "Copied look.toml to the clipboard."
    copyTimer = setTimeout(() => (copied.value = false), 1400)
  } catch {
    copied.value = false
    copyNote.value = "Not copied: the browser refused the clipboard."
  }
}
onBeforeUnmount(() => clearTimeout(copyTimer))

// A shipped look as its file has it (lab.applyLook with fresh): the Look
// menu brings back your edits to a look; this drops them.
const shipped = ref(state.basePreset)
const shippedNote = ref("")
function loadShipped() {
  const r = lab.applyLook(shipped.value, "a", { fresh: true })
  const title = PRESETS.find((p) => p.name === shipped.value)?.look.title ?? shipped.value
  shippedNote.value = r.ok ? `Loaded ${title} as it ships into slot A; earlier edits to it are gone.` : `Not loaded: ${r.error}`
}
</script>

<template>
  <div class="stack">
    <section class="card">
      <div class="head">
        <h3>Export {{ editSlotName }}</h3>
        <label class="opt"><input v-model="withLab" type="checkbox" /> include lab tokens as comments</label>
      </div>
      <p v-if="errors.length" class="bad">{{ errors.length }} validation issue{{ errors.length > 1 ? "s" : "" }}: {{ errors.map((e) => `${e.path} ${e.message}`).join("; ") }}</p>
      <p v-else class="good">Valid look.toml (schema 1).</p>
      <pre class="code" tabindex="0" role="region" aria-label="look.toml">{{ text }}</pre>
      <div class="actions">
        <button type="button" class="l-chip l-primary" @click="download">Download look.toml</button>
        <button type="button" class="l-chip" @click="copy">{{ copied ? "Copied" : "Copy" }}</button>
      </div>
      <p class="dim l-status" role="status" aria-label="Copy result">{{ copyNote }}</p>
    </section>
    <section class="card">
      <div class="head">
        <h3>Use this look with Nix</h3>
      </div>
      <p>
        The bundle of {{ editSlotName }} unzips to <code>scoot-looks/{{ editLook.name }}/</code>. Unzip it in the folder that holds your home.nix:
        <code>unzip {{ editLook.name }}.zip -d ~/.config/home-manager</code> (or wherever home.nix lives), then add
        <code>imports = [ ./scoot-looks/{{ editLook.name }}/look.nix ];</code>
      </p>
      <pre class="code" tabindex="0" role="region" aria-label="look.nix">{{ nix }}</pre>
      <div class="actions">
        <button type="button" class="l-chip l-primary" @click="saveBundle">Download bundle (.zip)</button>
      </div>
      <p class="bad l-status" role="status" aria-label="Bundle result">{{ bundleNote }}</p>
    </section>
    <section class="card">
      <h3>Shipped looks</h3>
      <p class="dim">Load a look exactly as it ships, into slot A. The Look menu keeps your edits to each look as a draft; this drops that look's draft. The look you leave keeps its edits.</p>
      <Select v-model="shipped">
        <SelectTrigger aria-label="Shipped look" class="l-input l-select">
          <SelectValue />
          <span class="l-chev">▾</span>
        </SelectTrigger>
        <SelectContent class="l-menu">
          <SelectItem v-for="p in PRESETS" :key="p.name" :value="p.name" class="l-menu-item">{{ p.look.title }}</SelectItem>
        </SelectContent>
      </Select>
      <div class="actions">
        <button type="button" class="l-chip l-primary" @click="loadShipped">Load shipped file</button>
      </div>
      <p class="dim l-status" role="status" aria-label="Shipped look result">{{ shippedNote }}</p>
    </section>
    <section class="card">
      <h3>Import into {{ editSlotName }}</h3>
      <textarea v-model="pasted" class="paste" aria-label="Paste a look.toml" placeholder="Paste a look.toml…" spellcheck="false" />
      <div class="actions">
        <button type="button" class="l-chip l-primary" :disabled="!pasted" @click="load(pasted)">Load</button>
        <button type="button" class="l-chip" @click="fileEl?.click()">Open file…</button>
        <input ref="fileEl" type="file" class="l-file" tabindex="-1" aria-hidden="true" accept=".toml,text/plain" @change="onFile" />
      </div>
      <pre class="result l-status" role="status" aria-label="Import result" :tabindex="result ? 0 : undefined">{{ result }}</pre>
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
.paste:focus-visible,
.code:focus-visible,
.result:focus-visible {
  outline: 2px solid var(--lab-accent);
  outline-offset: 1px;
}
.dim {
  color: var(--lab-dim);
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
