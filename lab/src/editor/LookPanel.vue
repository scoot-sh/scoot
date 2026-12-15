<script setup lang="ts">
// Every look leaf of the edited slot (the head's slot switch, slot.ts),
// grouped as the look-format reference groups them. Unset leaves show the
// fallback scoot resolves them to.
import { computed, ref } from "vue"
import { lab } from "../agent"
import { keptLicenseNote, setLookToken, uploadWallpaper } from "../design"
import { setToken } from "../edit"
import { PRESETS } from "../tokens/presets"
import { resolveLook } from "../tokens/resolve"
import { LEAVES, getLeaf } from "../tokens/schema"
import { fieldKind } from "./fields"
import { focusLicenseField } from "./license-field"
import Section from "./Section.vue"
import TokenField from "./TokenField.vue"
import { editLook, editSlot, editSlotName } from "./slot"

const r = computed(() => resolveLook(editLook.value))
const groups = [
  { key: "palette", title: "Palette", note: "The five required roles." },
  { key: "derived", title: "Derived roles", note: "Each falls back to another role (shown) unless you set it." },
  { key: "fonts", title: "Fonts", note: "Sizes in points. The bar renders floor((pt·4+1)/3) px." },
  { key: "opacity", title: "Opacity" },
  { key: "shape", title: "Shape", note: "Radius rounds windows, bar, popups, launcher and cards together." },
  { key: "effects", title: "Effects", note: "Shell surfaces only: the compositor draws no shadows." },
  { key: "cursor", title: "Cursor" },
  { key: "wallpaper", title: "Wallpaper" },
  { key: "meta", title: "About" },
]
const leaves = (g: string) =>
  LEAVES.filter((l) =>
    g === "meta"
      ? l.group === "meta" || l.group === "icons" || l.group === "night"
      : g === "palette"
        ? l.group === "palette" && l.required
        : g === "derived"
          ? l.group === "palette" && !l.required
          : l.group === g,
  )
function resolvedColor(path: string): string | undefined {
  if (!path.startsWith("palette.")) return undefined
  return r.value.palette[path.slice(8) as keyof typeof r.value.palette]
}
const terminal = computed(() => editLook.value.terminal?.colors ?? null)
function setAnsi(i: number, e: Event) {
  setToken(`terminal.colors.${i}`, (e.target as HTMLInputElement).value, editSlot.value)
}
// A typed license a picture change carried onto the new picture.
const licenseNote = computed(() => keptLicenseNote(editSlot.value) ?? "")
const panel = ref<HTMLElement | null>(null)
const fromImageNote = ref("")
// The file inputs stay out of the tab order: their buttons open them.
const fromImageFile = ref<HTMLInputElement | null>(null)
const uploadFile = ref<HTMLInputElement | null>(null)
const fromImagePolarity = ref<"auto" | "dark" | "light">("auto")
const fromImageBase = ref("")
const bases = PRESETS.map((p) => p.name)
async function fromImage(e: Event) {
  const input = e.target as HTMLInputElement
  const file = input.files?.[0]
  input.value = ""
  if (!file) return
  fromImageNote.value = "Reading the image…"
  const r = await lab.lookFromImage({
    file,
    polarity: fromImagePolarity.value === "auto" ? undefined : fromImagePolarity.value,
    base: fromImageBase.value === "" ? undefined : fromImageBase.value === "none" ? null : fromImageBase.value,
    slot: editSlot.value,
  })
  fromImageNote.value = r.ok
    ? `Made a ${r.polarity} look in ${editSlotName.value}, accent ${r.palette.accent}${"cluster" in (r.accentSource as object) ? " from the image" : ""}.${r.warnings.length ? ` Warning: ${r.warnings.join(" ")}` : ""}`
    : r.error
}
function upload(e: Event) {
  const file = (e.target as HTMLInputElement).files?.[0]
  if (!file) return
  uploadWallpaper(file.name, URL.createObjectURL(file), editSlot.value)
}
</script>

<template>
  <div ref="panel" class="stack">
    <Section title="From an image" note="A whole look from a picture, as `scoot look new NAME --from-image PATH` makes it, in the slot you edit: colors from the image, every contrast pair passing.">
      <button type="button" class="upload wide" @click="fromImageFile?.click()">Make a look from an image…</button>
      <input ref="fromImageFile" type="file" class="l-file" tabindex="-1" aria-hidden="true" accept="image/png,image/jpeg,image/webp,image/gif" @change="fromImage" />
      <label class="polarity wide">
        polarity
        <select v-model="fromImagePolarity" aria-label="from-image polarity">
          <option value="auto">from the image</option>
          <option value="dark">dark</option>
          <option value="light">light</option>
        </select>
      </label>
      <label class="polarity wide">
        base
        <select v-model="fromImageBase" aria-label="from-image base">
          <option value="">default: afterglow (dark image) or linen (light)</option>
          <option value="none">none: scoot's default fonts and shape</option>
          <option v-for="b in bases" :key="b" :value="b">{{ b }}: keep its structure, repaint it</option>
        </select>
      </label>
      <p class="note wide l-status" role="status" aria-label="From an image result">{{ fromImageNote }}</p>
    </Section>
    <Section v-for="g in groups" :key="g.key" :title="g.title" :note="g.note">
      <TokenField
        v-for="leaf in leaves(g.key)"
        :key="leaf.path"
        :class="{ wide: leaf.kind.type === 'text' || leaf.kind.type === 'path' }"
        :path="leaf.path"
        :kind="fieldKind(leaf.kind)"
        :value="getLeaf(editLook, leaf.path)"
        :fallback="leaf.fallback"
        :resolved="resolvedColor(leaf.path)"
        :help="leaf.help"
        :clearable="!leaf.required"
        :apply="(v) => setLookToken(leaf.path, v, editSlot)"
      />
      <template v-if="g.key === 'wallpaper'">
        <button type="button" class="upload wide" @click="uploadFile?.click()">Use an image from this computer…</button>
        <input ref="uploadFile" type="file" class="l-file" tabindex="-1" aria-hidden="true" accept="image/png,image/jpeg,image/webp,image/gif" @change="upload" />
        <p class="note wide l-status" role="status" aria-label="License kept">{{ licenseNote }}</p>
        <button v-if="licenseNote" type="button" class="link wide" @click="focusLicenseField(panel)">Edit license</button>
      </template>
      <template v-if="g.key === 'derived'">
        <div class="wide ansi-head">
          <span class="l-label">terminal.colors</span>
          <span v-if="!terminal" class="note">unset: no foot fragment</span>
        </div>
        <div class="wide ansi">
          <label v-for="i in 16" :key="i" class="ansi-cell" :title="`color${i - 1}`" :style="{ background: terminal?.[i - 1] ?? 'transparent' }">
            <input type="color" :value="terminal?.[i - 1] ?? '#000000'" :aria-label="`terminal.colors.${i - 1}`" @input="(e) => setAnsi(i - 1, e)" />
          </label>
        </div>
      </template>
    </Section>
  </div>
</template>

<style scoped>
.stack {
  display: grid;
  gap: 14px;
}
.ansi-head {
  display: flex;
  justify-content: space-between;
  margin-top: 4px;
}
.note {
  color: var(--lab-faint);
  font-size: 12px;
}
.ansi {
  display: grid;
  grid-template-columns: repeat(8, 1fr);
  gap: 6px;
}
.ansi-cell {
  position: relative;
  aspect-ratio: 1;
  border-radius: 10px;
  box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.08);
  cursor: pointer;
  overflow: hidden;
}
.ansi-cell:focus-within {
  outline: 2px solid var(--lab-accent);
  outline-offset: 2px;
}
.ansi-cell input {
  position: absolute;
  inset: 0;
  opacity: 0;
  cursor: pointer;
}
.upload {
  all: unset;
  display: block;
  padding: 11px 14px;
  border-radius: 12px;
  background: var(--lab-3);
  color: var(--lab-dim);
  font-size: 13.5px;
  cursor: pointer;
}
.upload:hover,
.upload:focus-visible {
  color: var(--lab-text);
}
.upload:focus-visible {
  outline: 2px solid var(--lab-accent);
  outline-offset: 1px;
}
.link {
  all: unset;
  justify-self: start;
  color: var(--lab-accent);
  font-size: 12px;
  text-decoration: underline;
  text-underline-offset: 2px;
  cursor: pointer;
}
.link:focus-visible {
  outline: 2px solid var(--lab-accent);
  outline-offset: 2px;
  border-radius: 4px;
}
.polarity {
  display: flex;
  gap: 8px;
  align-items: center;
  color: var(--lab-dim);
  font-size: 13px;
}
</style>
