<script setup lang="ts">
// A GTK browser (Firefox follows the look's GTK theme: tab strip and
// toolbar from surface, text from foreground, focus from accent) showing an
// editorial web page that honors prefers-color-scheme, so it reads the
// look's polarity, background, text and accent. The article (article.ts)
// is studio craft, and its figure a still life of three pots drawn in CSS
// from the look's colors, so the page never repeats the wallpaper's motif.
import { computed } from "vue"
import { ARTICLE } from "./article"
import { G } from "./glyphs"
import Glyph from "./Glyph.vue"

const props = defineProps<{ kind: string; focused: boolean; w: number; h: number; title: string }>()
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
        <div class="url" :data-focused="focused || undefined"><Glyph :d="G.lock" :size="12" class="lock" />{{ ARTICLE.url }}</div>
        <Glyph :d="G.menu" :size="16" class="nav" />
      </div>
    </div>
    <div class="page">
      <nav class="site">
        <span class="mark">{{ ARTICLE.site }}</span>
        <span class="links"><span v-for="l in ARTICLE.sections" :key="l">{{ l }}</span></span>
      </nav>
      <div class="eyebrow">{{ ARTICLE.eyebrow }}</div>
      <h1>{{ ARTICLE.title }}</h1>
      <p class="dek">{{ ARTICLE.dek }}</p>
      <div class="byline"><span class="avatar" />{{ ARTICLE.author }} <span class="dot">·</span> {{ ARTICLE.minutes }} min read</div>
      <figure class="figure">
        <div class="still" aria-hidden="true">
          <span class="pot bottle" />
          <span class="pot bowl" />
          <span class="pot cup" />
          <span class="shelf" />
        </div>
        <figcaption>{{ ARTICLE.caption }}</figcaption>
      </figure>
      <p>{{ ARTICLE.paragraphs[0] }}</p>
      <blockquote>{{ ARTICLE.quote }}</blockquote>
      <p>{{ ARTICLE.paragraphs[1] }}</p>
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
.figure {
  margin: 14px 0 0;
}
/* A still life: a bottle, a bowl and a cup on a shelf against a plain wall,
   lit from the left, in muted mixes of the look's own colors. */
.still {
  position: relative;
  aspect-ratio: 16 / 5;
  border-radius: 14px;
  overflow: hidden;
  background: linear-gradient(100deg, color-mix(in srgb, var(--fg) 14%, var(--bg)), color-mix(in srgb, var(--fg) 6%, var(--bg)));
}
.shelf {
  position: absolute;
  left: 0;
  right: 0;
  bottom: 0;
  height: 24%;
  background: linear-gradient(180deg, color-mix(in srgb, var(--fg) 22%, var(--bg)), color-mix(in srgb, var(--fg) 10%, var(--bg)));
}
.pot {
  position: absolute;
  bottom: 18%;
  z-index: 1;
  box-shadow: 14px 6px 22px -10px rgb(0 0 0 / 0.35);
}
.bottle {
  left: 26%;
  width: 11%;
  height: 62%;
  border-radius: 40% 40% 22% 22% / 18% 18% 10% 10%;
  background: linear-gradient(90deg, color-mix(in srgb, var(--fg) 62%, var(--bg)), color-mix(in srgb, var(--fg) 30%, var(--bg)));
}
.bowl {
  left: 41%;
  width: 22%;
  height: 26%;
  border-radius: 8% 8% 50% 50% / 10% 10% 90% 90%;
  background: linear-gradient(90deg, color-mix(in srgb, var(--accent) 45%, color-mix(in srgb, var(--fg) 40%, var(--bg))), color-mix(in srgb, var(--accent) 25%, color-mix(in srgb, var(--fg) 18%, var(--bg))));
}
.cup {
  left: 66%;
  width: 8%;
  height: 22%;
  border-radius: 10% 10% 26% 26%;
  background: linear-gradient(90deg, color-mix(in srgb, var(--fg) 80%, var(--bg)), color-mix(in srgb, var(--fg) 48%, var(--bg)));
}
figcaption {
  margin-top: 6px;
  font-size: 0.78em;
  color: var(--dim);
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
