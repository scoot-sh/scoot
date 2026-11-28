<script setup lang="ts">
// foot running fastfetch, git log, or a shell, in the look's terminal
// colors (terminal.colors → foot's palette; background at foot's alpha).
import { computed } from "vue"
import { PRESETS } from "../../tokens/presets"
import { state } from "../../state"
import { useTheme } from "../theme"
import { useFoot } from "./foot"

const props = defineProps<{ kind: string; focused: boolean; w: number; h: number; title: string }>()
const t = useTheme()
const foot = useFoot()

// A 9x9 pixel mark (two inks), drawn the way fastfetch prints a logo.
const LOGO = [
  "..aa.bb..",
  ".aaa.bbb.",
  "aa.....bb",
  "aa.bb..bb",
  "...bbb...",
  "bb..aa.aa",
  "bb.....aa",
  ".bbb.aaa.",
  "..bb.aa..",
]
const info = computed(() => {
  const r = t.value.r
  return [
    ["OS", "NixOS 26.11 (Zokor) aarch64"],
    ["Kernel", "Linux 7.1.13"],
    ["Uptime", "6 days, 22 hours, 17 mins"],
    ["Packages", "854 (nix-system), 500 (nix-user)"],
    ["Shell", "bash 5.3.15"],
    ["Display", `${state.output.replace("x", "×")}, 60 Hz`],
    ["Compositor", "scoot (Wayland)"],
    ["Look", `${r.title} (${r.polarity})`],
    ["Terminal", "foot 1.28.0"],
    ["Font", `${r.fonts.mono} (${t.value.desktop.terminalFontPt ?? r.fonts.terminalPt}pt)`],
    ["CPU", "Apple M2 (4+4) @ 3.20 GHz"],
    ["Memory", "2.48 GiB / 7.31 GiB (34%)"],
  ]
})
const looks = computed(() => PRESETS.map((p) => p.name))
const commits = [
  ["a3f91c2", "HEAD -> main", "feat(scootbar): looks picker pages of 14"],
  ["9be20d4", "", "fix(scoot): clamp the ring to half the gap"],
  ["51c7e88", "", "perf(scootui): cache shadow tables per radius"],
  ["e07a3b1", "tag: v0.9.0", "feat(scootlaunch): selection slide"],
  ["c4d2f90", "", "docs(site): look format reference"],
  ["7f13aa5", "", "feat(scootnotify): card marks and pill shape"],
  ["2d88e61", "", "fix(scootbg): fade on the first frame"],
  ["b5e0c37", "", "test(scoot-look): contrast floors"],
  ["0a9f4dd", "", "feat(scoot): spring easing table"],
]
</script>

<template>
  <div class="term" :style="foot.style">
    <template v-if="kind === 'fastfetch'">
      <div class="ff">
        <div class="logo" aria-hidden="true">
          <div v-for="(row, y) in LOGO" :key="y" class="logo-row">
            <span v-for="(c, x) in row.split('')" :key="x" class="px" :style="{ background: c === 'a' ? 'var(--c4)' : c === 'b' ? 'var(--c3)' : 'transparent' }" />
          </div>
        </div>
        <div class="ff-info">
          <div><b style="color: var(--c4)">steve</b>@<b style="color: var(--c4)">nixos</b></div>
          <div class="muted">-----------</div>
          <div v-for="[k, v] in info" :key="k" class="ff-line">
            <b style="color: var(--c4)">{{ k }}</b>: {{ v }}
          </div>
          <div class="swatches">
            <span v-for="i in 8" :key="i" :style="{ background: `var(--c${i - 1})` }" />
          </div>
          <div class="swatches">
            <span v-for="i in 8" :key="i" :style="{ background: `var(--c${i + 7})` }" />
          </div>
        </div>
      </div>
      <div class="prompt"><span style="color: var(--c6)">~</span> <span style="color: var(--accent)">❯</span> <span class="cursor" :data-focused="focused || undefined" /></div>
    </template>
    <template v-else-if="kind === 'gitlog'">
      <div class="prompt"><span style="color: var(--c6)">~/scoot</span> <span style="color: var(--accent)">❯</span> git log --oneline --decorate</div>
      <div v-for="[hash, dec, msg] in commits" :key="hash" class="line">
        <span style="color: var(--c3)">{{ hash }}</span>
        <template v-if="dec"> <span style="color: var(--c6)">(</span><span style="color: var(--c2)">{{ dec }}</span><span style="color: var(--c6)">)</span></template>
        {{ msg }}
      </div>
      <div class="prompt"><span style="color: var(--c6)">~/scoot</span> <span style="color: var(--accent)">❯</span> <span class="cursor" :data-focused="focused || undefined" /></div>
    </template>
    <template v-else>
      <div class="prompt"><span style="color: var(--c6)">~</span> <span style="color: var(--accent)">❯</span> scoot look list</div>
      <div v-for="name in looks" :key="name" class="line">
        <span :style="{ color: name === t.r.name ? 'var(--c2)' : 'var(--dim)' }">{{ name === t.r.name ? "●" : "○" }}</span> {{ name }}
      </div>
      <div class="prompt"><span style="color: var(--c6)">~</span> <span style="color: var(--accent)">❯</span> <span class="cursor" :data-focused="focused || undefined" /></div>
    </template>
  </div>
</template>

<style scoped>
.term {
  position: absolute;
  inset: 0;
  overflow: hidden;
  white-space: pre;
}
.ff {
  display: flex;
  gap: 2.2em;
  align-items: flex-start;
}
.logo {
  margin-top: 0.4em;
  display: grid;
  gap: 0;
}
.logo-row {
  display: flex;
}
.px {
  width: 1.15em;
  height: 1.15em;
}
.muted {
  color: var(--dim);
}
.swatches {
  display: flex;
  margin-top: 0.15em;
}
.swatches:first-of-type {
  margin-top: 0.7em;
}
.swatches span {
  width: 2.2em;
  height: 1.15em;
}
.prompt {
  margin-top: 1.1em;
}
.line {
  overflow: hidden;
  text-overflow: clip;
}
.cursor {
  display: inline-block;
  width: 0.6em;
  height: 1.15em;
  vertical-align: text-bottom;
  border: 1px solid var(--fg);
}
.cursor[data-focused] {
  background: var(--fg);
}
</style>
