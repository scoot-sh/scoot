<script setup lang="ts">
// A GTK browser (Firefox follows the look's GTK theme: headerbar from
// surface, text from foreground, focus from accent) showing a scoot docs
// page in the look's palette.
import { computed } from "vue"
import { PRESETS } from "../../tokens/presets"
import { derivePalette } from "../../tokens/resolve"
import { useTheme } from "../theme"

const props = defineProps<{ kind: string; focused: boolean; w: number; h: number; title: string }>()
const t = useTheme()
const swatches = computed(() =>
  PRESETS.map((p) => {
    const pal = derivePalette(p.look.palette)
    return { name: p.look.title ?? p.name, colors: [pal.background, pal.foreground, pal.accent, pal.focus, pal.border] }
  }),
)
const tab = computed(() => props.title.split(" — ")[0] ?? props.title)
</script>

<template>
  <div class="browser" :style="{ fontFamily: 'var(--font-sans)', fontSize: 'var(--app-size)' }">
    <div class="chrome">
      <div class="tabs">
        <div class="tab on"><span class="fav" />{{ tab }}<span class="x">×</span></div>
        <div class="tab"><span class="fav alt" />Smithay</div>
        <span class="plus">+</span>
      </div>
      <div class="bar">
        <span class="nav">‹</span><span class="nav">›</span><span class="nav">↻</span>
        <div class="url" :data-focused="focused || undefined"><span class="lock">🔒︎</span>scoot.sh/looks/</div>
        <span class="nav">≡</span>
      </div>
    </div>
    <div class="page">
      <div class="crumbs">Docs / Looks</div>
      <h1>Looks</h1>
      <p class="lede">A look is one file that themes the whole desktop: the compositor's rings, the bar, the launcher, notifications, the lock screen, GTK, Qt and your terminal.</p>
      <div class="cards">
        <div v-for="s in swatches" :key="s.name" class="card" :data-active="s.name === t.r.title || undefined">
          <div class="chips"><span v-for="c in s.colors" :key="c" :style="{ background: c }" /></div>
          <div class="card-name">{{ s.name }}</div>
        </div>
      </div>
      <h2>Apply one</h2>
      <pre class="code">scoot look apply {{ t.r.name }}</pre>
      <p>The bar, notifier and compositor reload live. The launcher picks it up the next time it opens.</p>
    </div>
  </div>
</template>

<style scoped>
.browser {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  background: var(--bg);
  color: var(--fg);
  overflow: hidden;
}
.chrome {
  background: color-mix(in srgb, var(--surface) 88%, var(--fg));
  border-bottom: 1px solid color-mix(in srgb, var(--fg) 12%, transparent);
  padding: 6px 8px 8px;
}
.tabs {
  display: flex;
  gap: 4px;
  align-items: center;
}
.tab {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 10px;
  border-radius: 6px;
  font-size: 0.85em;
  color: var(--dim);
  max-width: 220px;
}
.tab.on {
  background: var(--bg);
  color: var(--fg);
}
.fav {
  width: 12px;
  height: 12px;
  border-radius: 3px;
  background: var(--accent);
}
.fav.alt {
  background: var(--c4);
}
.x {
  margin-left: 12px;
  color: var(--dim);
}
.plus {
  color: var(--dim);
  padding: 0 8px;
}
.bar {
  margin-top: 6px;
  display: flex;
  align-items: center;
  gap: 10px;
}
.nav {
  color: var(--dim);
  width: 16px;
  text-align: center;
}
.url {
  flex: 1;
  padding: 6px 12px;
  border-radius: 6px;
  background: var(--bg);
  font-size: 0.9em;
  border: 1px solid transparent;
}
.url[data-focused] {
  border-color: var(--accent);
}
.lock {
  color: var(--dim);
  margin-right: 8px;
  font-size: 0.8em;
}
.page {
  padding: 36px 48px;
  overflow: hidden;
  line-height: 1.55;
}
.crumbs {
  color: var(--dim);
  font-size: 0.85em;
}
h1 {
  margin: 6px 0 10px;
  font-size: 2.2em;
  line-height: 1.15;
}
h2 {
  margin: 28px 0 8px;
  font-size: 1.25em;
}
.lede {
  max-width: 46em;
  color: color-mix(in srgb, var(--fg) 82%, var(--bg));
}
.cards {
  margin-top: 22px;
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(150px, 1fr));
  gap: 12px;
}
.card {
  border: 1px solid color-mix(in srgb, var(--fg) 14%, transparent);
  border-radius: 8px;
  padding: 10px;
}
.card[data-active] {
  border-color: var(--accent);
}
.chips {
  display: flex;
  height: 36px;
  border-radius: 5px;
  overflow: hidden;
}
.chips span {
  flex: 1;
}
.card-name {
  margin-top: 8px;
  font-size: 0.9em;
}
.code {
  font-family: var(--font-mono);
  background: color-mix(in srgb, var(--fg) 7%, var(--bg));
  border-radius: 6px;
  padding: 10px 14px;
  margin: 0;
}
</style>
