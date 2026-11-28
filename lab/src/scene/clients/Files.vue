<script setup lang="ts">
// A GTK file manager (Nautilus-like): a headerbar with a path bar, a
// sidebar of places, and a grid of folders and image thumbnails. The
// thumbnails are the lab looks' own wallpapers.
import { computed } from "vue"
import { PRESETS } from "../../tokens/presets"
import { G } from "./glyphs"
import Glyph from "./Glyph.vue"

defineProps<{ kind: string; focused: boolean; w: number; h: number; title: string }>()
const PLACES = [
  { d: G.clock, n: "Recent" },
  { d: G.star, n: "Starred" },
  { d: G.home, n: "Home" },
  { d: G.doc, n: "Documents" },
  { d: G.download, n: "Downloads" },
  { d: G.music, n: "Music" },
  { d: G.image, n: "Pictures", on: true },
  { d: G.trash, n: "Trash" },
]
const FOLDERS = ["Screenshots", "Camera", "Scans"]
const thumbs = computed(() =>
  PRESETS.filter((p) => p.origin === "lab" && p.assets["wallpaper.webp"])
    .slice(0, 9)
    .map((p) => ({ name: `${p.name}.webp`, url: p.assets["wallpaper.webp"]! })),
)
</script>

<template>
  <div class="files" :style="{ fontFamily: 'var(--font-sans)', fontSize: 'var(--app-size)' }">
    <aside class="side">
      <div class="side-head">Files</div>
      <div v-for="p in PLACES" :key="p.n" class="place" :data-on="p.on || undefined"><Glyph :d="p.d" :size="16" />{{ p.n }}</div>
      <div class="side-sep" />
      <div class="place"><Glyph :d="G.folder" :size="16" />scoot</div>
      <div class="place"><Glyph :d="G.folder" :size="16" />notes</div>
    </aside>
    <section class="main">
      <header class="hb">
        <Glyph :d="G.left" :size="16" class="soft" />
        <Glyph :d="G.right" :size="16" class="soft faint" />
        <div class="path"><span class="crumb">Home</span><span class="sep">/</span><span class="crumb">Pictures</span><span class="sep">/</span><span class="crumb on">Wallpapers</span></div>
        <Glyph :d="G.search" :size="16" class="soft" />
        <Glyph :d="G.grid" :size="16" class="soft" />
      </header>
      <div class="grid">
        <div v-for="f in FOLDERS" :key="f" class="item">
          <div class="folder"><Glyph :d="G.folder" :size="64" /></div>
          <div class="label">{{ f }}</div>
        </div>
        <div v-for="(th, i) in thumbs" :key="th.name" class="item" :data-on="i === 1 || undefined">
          <div class="thumb" :style="{ backgroundImage: `url(&quot;${th.url}&quot;)` }" />
          <div class="label">{{ th.name }}</div>
        </div>
      </div>
      <footer class="status">{{ FOLDERS.length + thumbs.length }} items · 2.4 MB free of 512 GB used</footer>
    </section>
  </div>
</template>

<style scoped>
.files {
  position: absolute;
  inset: 0;
  display: flex;
  color: var(--fg);
  overflow: hidden;
}
.side {
  width: 168px;
  flex: none;
  padding: 10px 8px;
  background: var(--app-panel);
  border-right: 1px solid color-mix(in srgb, var(--fg) 8%, transparent);
}
.side-head {
  padding: 4px 10px 12px;
  font-weight: 700;
}
.place {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 6px 10px;
  border-radius: 8px;
  color: color-mix(in srgb, var(--fg) 85%, transparent);
}
.place :deep(.glyph) {
  color: var(--dim);
}
.place[data-on] {
  background: color-mix(in srgb, var(--accent) 18%, transparent);
  color: var(--fg);
  font-weight: 600;
}
.place[data-on] :deep(.glyph) {
  color: var(--accent);
}
.side-sep {
  height: 1px;
  margin: 8px 10px;
  background: color-mix(in srgb, var(--fg) 10%, transparent);
}
.main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  background: var(--app-bg);
}
.hb {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 9px 12px;
  border-bottom: 1px solid color-mix(in srgb, var(--fg) 8%, transparent);
}
.soft {
  color: var(--dim);
}
.faint {
  opacity: 0.45;
}
.path {
  flex: 1;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 5px 12px;
  border-radius: 8px;
  background: color-mix(in srgb, var(--fg) 6%, transparent);
  font-size: 0.9em;
  white-space: nowrap;
  overflow: hidden;
}
.crumb {
  color: var(--dim);
}
.crumb.on {
  color: var(--fg);
  font-weight: 600;
}
.sep {
  color: var(--dim);
  opacity: 0.6;
}
.grid {
  flex: 1;
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(112px, 1fr));
  gap: 14px 10px;
  padding: 16px;
  align-content: start;
  overflow: hidden;
}
.item {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 6px;
  padding: 6px;
  border-radius: 10px;
}
.item[data-on] {
  background: color-mix(in srgb, var(--accent) 16%, transparent);
}
.folder {
  color: var(--accent);
  height: 70px;
  display: grid;
  place-items: center;
}
.thumb {
  width: 96px;
  height: 64px;
  margin: 3px 0;
  border-radius: 6px;
  background-size: cover;
  background-position: center;
  box-shadow: 0 2px 6px rgb(0 0 0 / 0.25);
}
.label {
  max-width: 100%;
  font-size: 0.82em;
  text-align: center;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.status {
  padding: 6px 14px;
  font-size: 0.8em;
  color: var(--dim);
  border-top: 1px solid color-mix(in srgb, var(--fg) 8%, transparent);
}
</style>
