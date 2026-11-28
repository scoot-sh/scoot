<script setup lang="ts">
// A GTK browser (Firefox follows the look's GTK theme: tab strip and
// toolbar from surface, text from foreground, focus from accent) showing an
// editorial web page that honors prefers-color-scheme, so it reads the
// look's polarity, background, text and accent. The hero image is drawn by
// the wallpaper generator in the look's palette.
import { computed } from "vue"
import { useTheme } from "../theme"
import { useArt } from "./art"
import { G } from "./glyphs"
import Glyph from "./Glyph.vue"

const props = defineProps<{ kind: string; focused: boolean; w: number; h: number; title: string }>()
const t = useTheme()
const hero = useArt(t, "hero", 960, 540)
const tab = computed(() => props.title.split(" — ")[0] ?? props.title)
const narrow = computed(() => props.w < 760)
</script>

<template>
  <div class="browser" :class="{ narrow }" :style="{ fontFamily: 'var(--font-sans)', fontSize: 'var(--app-size)' }">
    <div class="chrome">
      <div class="tabs">
        <div class="tab on"><span class="fav" />{{ tab }}</div>
        <div class="tab"><span class="fav alt" />scoot docs</div>
        <span class="plus"><Glyph :d="G.plus" :size="14" /></span>
      </div>
      <div class="bar">
        <Glyph :d="G.left" :size="16" class="nav" />
        <Glyph :d="G.right" :size="16" class="nav faint" />
        <Glyph :d="G.reload" :size="15" class="nav" />
        <div class="url" :data-focused="focused || undefined"><Glyph :d="G.lock" :size="12" class="lock" />fieldnotes.example/above-the-frost-line</div>
        <Glyph :d="G.menu" :size="16" class="nav" />
      </div>
    </div>
    <div class="page">
      <nav class="site">
        <span class="mark">Field Notes</span>
        <span class="links"><span>Journeys</span><span>Maps</span><span>Letters</span></span>
      </nav>
      <img class="hero" :src="hero" alt="" />
      <div class="eyebrow">Journeys · The Alps</div>
      <h1>Above the frost line</h1>
      <p class="dek">Three days on a high traverse, one cabin with a lit window, and what the mountains do to a schedule.</p>
      <div class="byline"><span class="avatar" />Ines Varga <span class="dot">·</span> 8 min read</div>
      <p>We left the valley before the light reached it. By the second switchback the town was a smudge of roofs and the only sound was the creak of frozen grass under our boots.</p>
      <blockquote>The ridge doesn't care when you meant to arrive. It gives you the hour it has.</blockquote>
      <p>The hut sat where the last larches gave up, a square of warm yellow in a field of blue snow.</p>
    </div>
  </div>
</template>

<style scoped>
.browser {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  color: var(--fg);
  overflow: hidden;
}
.chrome {
  background: var(--app-panel);
  border-bottom: 1px solid color-mix(in srgb, var(--fg) 10%, transparent);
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
  padding: 6px 12px;
  border-radius: 8px;
  font-size: 0.85em;
  color: var(--dim);
  max-width: 220px;
  white-space: nowrap;
  overflow: hidden;
}
.tab.on {
  background: color-mix(in srgb, var(--bg) 70%, transparent);
  color: var(--fg);
  box-shadow: 0 1px 2px rgb(0 0 0 / 0.12);
}
.fav {
  width: 12px;
  height: 12px;
  border-radius: 3px;
  background: var(--accent);
  flex: none;
}
.fav.alt {
  background: var(--c4);
}
.plus,
.nav {
  color: var(--dim);
}
.faint {
  opacity: 0.45;
}
.plus {
  padding: 0 6px;
}
.bar {
  margin-top: 6px;
  display: flex;
  align-items: center;
  gap: 10px;
}
.url {
  flex: 1;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 6px 12px;
  border-radius: 999px;
  background: color-mix(in srgb, var(--bg) 70%, transparent);
  font-size: 0.88em;
  border: 1px solid transparent;
  white-space: nowrap;
  overflow: hidden;
}
.url[data-focused] {
  border-color: var(--accent);
}
.lock {
  color: var(--dim);
}
.page {
  flex: 1;
  background: var(--bg);
  padding: 22px 34px;
  overflow: hidden;
  line-height: 1.6;
}
.narrow .page {
  padding: 18px 24px;
}
.site {
  display: flex;
  align-items: baseline;
  justify-content: space-between;
  padding-bottom: 14px;
  border-bottom: 1px solid color-mix(in srgb, var(--fg) 10%, transparent);
}
.mark {
  font-family: "Fraunces", Georgia, serif;
  font-weight: 700;
  font-size: 1.35em;
  letter-spacing: -0.01em;
}
.links {
  display: flex;
  gap: 16px;
  font-size: 0.85em;
  color: var(--dim);
}
.hero {
  display: block;
  width: 100%;
  aspect-ratio: 16 / 9;
  margin-top: 18px;
  border-radius: 14px;
  object-fit: cover;
}
.eyebrow {
  margin-top: 18px;
  font-size: 0.78em;
  font-weight: 700;
  letter-spacing: 0.1em;
  text-transform: uppercase;
  color: var(--accent);
}
h1 {
  margin: 6px 0 8px;
  font-family: "Fraunces", Georgia, serif;
  font-weight: 650;
  font-size: 2.5em;
  line-height: 1.08;
  letter-spacing: -0.015em;
}
.dek {
  margin: 0;
  font-size: 1.1em;
  color: color-mix(in srgb, var(--fg) 78%, var(--bg));
}
.byline {
  display: flex;
  align-items: center;
  gap: 8px;
  margin: 14px 0 6px;
  font-size: 0.85em;
  color: var(--dim);
}
.avatar {
  width: 22px;
  height: 22px;
  border-radius: 50%;
  background: linear-gradient(135deg, var(--accent), var(--c5));
}
.dot {
  opacity: 0.6;
}
p {
  margin: 12px 0 0;
  color: color-mix(in srgb, var(--fg) 90%, var(--bg));
}
blockquote {
  margin: 16px 0 0;
  padding: 4px 0 4px 16px;
  border-left: 3px solid var(--accent);
  font-family: "Fraunces", Georgia, serif;
  font-size: 1.25em;
  line-height: 1.35;
  font-style: italic;
}
</style>
