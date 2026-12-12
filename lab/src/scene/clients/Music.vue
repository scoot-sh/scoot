<script setup lang="ts">
// A GTK music player (Amberol-like): the cover large, title and artist,
// a seek bar, transport controls and the queue. The album art crops real
// photographs of records by named photographers, the same in every look
// (covers/credits.json has each one's source and licence); chrome follows
// the look's GTK colors (headerbar from surface, accent for progress and the
// playing row).
import { computed } from "vue"
import turntable from "./covers/record-turntable.webp"
import grooves from "./covers/record-grooves.webp"
import coloredVinyl from "./covers/record-colored-vinyl.webp"
import { G } from "./glyphs"
import Glyph from "./Glyph.vue"

const props = defineProps<{ kind: string; focused: boolean; w: number; h: number; title: string }>()
const wide = computed(() => props.w >= 520)
const QUEUE = [
  { n: "Low Tide Lanterns", a: "Halden Rook", d: "3:58", on: true, art: turntable },
  { n: "Paper Satellites", a: "Halden Rook", d: "4:21", art: turntable },
  { n: "The Long Shore", a: "Mira Okonedo", d: "5:02", art: grooves },
  { n: "Copper Field Recordings", a: "Vell & Sato", d: "3:17", art: coloredVinyl },
  { n: "Night Ferry", a: "Mira Okonedo", d: "6:40", art: grooves },
]
</script>

<template>
  <div class="music" :class="{ wide }" :style="{ fontFamily: 'var(--font-sans)', fontSize: 'var(--app-size)' }">
    <header class="hb">
      <Glyph :d="G.menu" :size="16" />
      <span class="hb-title">Music</span>
      <Glyph :d="G.search" :size="16" />
    </header>
    <div class="now">
      <img class="cover" :src="turntable" alt="" />
      <div class="meta">
        <div class="eyebrow">Now playing</div>
        <div class="track">Low Tide Lanterns</div>
        <div class="artist">Halden Rook · <span>Night Shapes</span></div>
        <div class="seek"><span class="fill" /><span class="knob" /></div>
        <div class="times"><span>1:42</span><span>3:58</span></div>
        <div class="transport">
          <Glyph :d="G.shuffle" :size="16" class="soft" />
          <Glyph :d="G.prev" :size="22" />
          <span class="play"><Glyph :d="G.pause" :size="22" /></span>
          <Glyph :d="G.next" :size="22" />
          <Glyph :d="G.repeat" :size="16" class="soft" />
        </div>
      </div>
    </div>
    <div class="queue">
      <div class="q-head">Up next</div>
      <div v-for="(q, i) in QUEUE" :key="q.n" class="row" :data-on="q.on || undefined">
        <img class="thumb" :src="q.art" alt="" />
        <div class="q-text">
          <div class="q-name">{{ q.n }}</div>
          <div class="q-artist">{{ q.a }}</div>
        </div>
        <Glyph v-if="i === 1" :d="G.heart" :size="14" class="heart" />
        <span class="q-dur">{{ q.d }}</span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.music {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  background: var(--app-bg);
  color: var(--fg);
  overflow: hidden;
}
.hb {
  display: flex;
  align-items: center;
  gap: 12px;
  padding: 10px 14px;
  color: var(--dim);
  background: var(--app-panel);
  border-bottom: 1px solid color-mix(in srgb, var(--fg) 8%, transparent);
}
.hb-title {
  flex: 1;
  text-align: center;
  font-weight: 700;
  color: var(--fg);
}
.now {
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 14px;
  padding: 18px 20px 10px;
}
.wide .now {
  flex-direction: row;
  align-items: center;
  gap: 22px;
}
.cover {
  width: 168px;
  height: 168px;
  border-radius: 12px;
  box-shadow: 0 12px 28px -10px rgb(0 0 0 / 0.55);
  object-fit: cover;
  flex: none;
}
.meta {
  flex: 1;
  min-width: 0;
  width: 100%;
}
.eyebrow {
  font-size: 0.78em;
  letter-spacing: 0.08em;
  text-transform: uppercase;
  color: var(--accent);
  font-weight: 700;
}
.track {
  margin-top: 4px;
  font-size: 1.55em;
  font-weight: 700;
  line-height: 1.2;
}
.artist {
  margin-top: 2px;
  color: var(--dim);
}
.seek {
  position: relative;
  margin-top: 16px;
  height: 4px;
  border-radius: 2px;
  background: color-mix(in srgb, var(--fg) 14%, transparent);
}
.fill {
  position: absolute;
  inset: 0 57% 0 0;
  border-radius: 2px;
  background: var(--accent);
}
.knob {
  position: absolute;
  left: 43%;
  top: 50%;
  width: 12px;
  height: 12px;
  margin: -6px 0 0 -6px;
  border-radius: 50%;
  background: var(--fg);
}
.times {
  display: flex;
  justify-content: space-between;
  margin-top: 6px;
  font-size: 0.8em;
  color: var(--dim);
  font-variant-numeric: tabular-nums;
}
.transport {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 22px;
  margin-top: 8px;
}
.soft {
  color: var(--dim);
}
.play {
  display: grid;
  place-items: center;
  width: 44px;
  height: 44px;
  border-radius: 50%;
  background: var(--accent);
  color: var(--accent-fg);
}
.queue {
  flex: 1;
  margin: 6px 10px 10px;
  padding: 6px;
  border-radius: 12px;
  background: var(--app-panel);
  overflow: hidden;
}
.q-head {
  padding: 6px 8px 8px;
  font-size: 0.8em;
  font-weight: 700;
  color: var(--dim);
}
.row {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 6px 8px;
  border-radius: 8px;
}
.row[data-on] {
  background: color-mix(in srgb, var(--accent) 16%, transparent);
}
.row[data-on] .q-name {
  color: var(--accent);
}
.thumb {
  width: 34px;
  height: 34px;
  border-radius: 6px;
  object-fit: cover;
}
.q-text {
  flex: 1;
  min-width: 0;
}
.q-name {
  font-weight: 600;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.q-artist {
  font-size: 0.85em;
  color: var(--dim);
}
.heart {
  color: var(--urgent);
}
.q-dur {
  color: var(--dim);
  font-size: 0.85em;
  font-variant-numeric: tabular-nums;
}
</style>
