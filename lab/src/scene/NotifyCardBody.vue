<script setup lang="ts">
// One Wash card's inside (NotifyStack draws the card box around it), the
// twin of scootnotify's native card (view/layout.rs): the app tile with its
// halo at the left; the summary, body, image, progress and buttons beside
// it; a quiet meta line last ("app · now", "Go to app →" under the pointer);
// the close button in the top-right corner under the pointer. `hide`
// blanks the content of a deck sheet behind the front card.
import { NATIVE_CARD as C } from "../tokens/notify"

defineProps<{
  c: {
    app: string
    summary: string
    body?: string
    emoji?: string
    urgency: "low" | "normal" | "critical"
    image?: boolean
    icon?: string
    progress?: number
    actions?: string[]
  }
  time: string
  emoji: boolean
  thumb: string
  track: string
  accentColor: string
  mark: string
  hovered?: boolean
  hide?: boolean
}>()

const CLOSE = "M5 5 19 19M19 5 5 19"
</script>

<template>
  <div class="inner" :class="{ hidden: hide, on: hovered }">
    <i v-if="mark === 'stripe'" class="stripe" />
    <button type="button" class="close" aria-label="Dismiss">
      <svg viewBox="0 0 24 24" :width="C.closeGlyph" :height="C.closeGlyph" aria-hidden="true"><path :d="CLOSE" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" fill="none" /></svg>
    </button>
    <!-- An app icon replaces the letter; on a critical card the "!" moves
         to a badge on its corner (BADGE_PX), so urgency is never color alone. -->
    <span v-if="c.icon" class="tile icon" :style="{ background: c.icon }"><b v-if="c.urgency === 'critical'" class="badge">!</b></span>
    <span v-else class="tile">{{ c.urgency === "critical" ? "!" : c.app[0]!.toUpperCase() }}</span>
    <div class="column">
      <!-- The image's own column spans the summary, body, progress and
           buttons: the card is as tall as the taller of the two. -->
      <div class="content">
        <div class="text">
          <div class="summary">{{ c.summary }}</div>
          <!-- eslint-disable-next-line vue/no-v-html -- fixed sample markup -->
          <div v-if="c.body" class="body"><span v-html="c.body" /><template v-if="c.emoji && emoji">&nbsp;{{ c.emoji }}</template></div>
          <div v-if="c.progress !== undefined" class="progress" :style="{ background: track }"><i :style="{ width: `${c.progress}%`, background: accentColor }" /></div>
          <div v-if="c.actions" class="actions">
            <button v-for="(a, k) in c.actions" :key="a" type="button" class="btn" :class="{ primary: k === 0 }">{{ a }}</button>
          </div>
        </div>
        <span v-if="c.image" class="image" :style="{ background: thumb }" />
      </div>
      <div class="meta">
        <i v-if="mark === 'dot'" class="dot" />
        <span class="when">{{ c.app }}<template v-if="time"> · {{ time }}</template></span>
        <span class="go">Go to {{ c.app }} →</span>
      </div>
    </div>
  </div>
</template>

<style scoped>
.inner {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr);
  gap: 14px;
}
.inner.hidden {
  visibility: hidden;
}
.stripe {
  position: absolute;
  left: 0;
  top: 0;
  bottom: 0;
  width: 3px;
  background: var(--accent-fill);
}
.tile {
  width: 36px;
  height: 36px;
  flex: none;
  border-radius: var(--r-tile);
  display: grid;
  place-items: center;
  background: var(--accent-fill);
  color: var(--accent-ink);
  font-weight: 700;
  /* The halo: 16 px blur pulled in 4 px at 75% (quieter on light looks). */
  box-shadow: 0 0 16px -4px var(--glow);
}
.tile.icon {
  position: relative;
}
.badge {
  position: absolute;
  top: var(--badge-out);
  right: var(--badge-out);
  width: var(--badge);
  height: var(--badge);
  border-radius: 50%;
  display: grid;
  place-items: center;
  background: var(--accent-fill);
  color: var(--accent-ink);
  /* The card's own fill parts the badge from the icon. */
  box-shadow: 0 0 0 2px var(--card-fill);
  font-size: 0.8em;
  line-height: 1;
}
.column {
  min-width: 0;
}
.content {
  display: flex;
  gap: 10px;
  align-items: center;
}
.text {
  flex: 1;
  min-width: 0;
  padding-right: 18px;
}
.summary {
  font-weight: var(--title-weight);
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}
.body {
  color: var(--body);
  display: -webkit-box;
  -webkit-line-clamp: 5;
  -webkit-box-orient: vertical;
  overflow: hidden;
}
.body :deep(b) {
  font-weight: 700;
}
.image {
  width: 44px;
  height: 44px;
  flex: none;
  border-radius: 8px;
  align-self: center;
  margin-top: 8px;
}
.progress {
  margin-top: 6px;
  height: 6px;
  border-radius: 3px;
  overflow: hidden;
}
.progress i {
  display: block;
  height: 100%;
  border-radius: 3px;
}
.actions {
  margin-top: 10px;
  display: flex;
  gap: 6px;
}
.btn {
  all: unset;
  height: 26px;
  line-height: 26px;
  padding: 0 12px;
  border-radius: var(--r-btn);
  font-size: calc(var(--meta) * 12 / 11);
}
.btn.primary {
  background: var(--primary);
}
.btn:hover {
  background: var(--hover);
}
.btn.primary:hover {
  background: var(--primary-hover);
}
.meta {
  margin-top: 8px;
  font-size: var(--meta);
  color: var(--body);
  display: flex;
  align-items: center;
  gap: 6px;
}
.dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  background: var(--accent-fill);
}
.go {
  display: none;
  color: inherit;
}
.close {
  all: unset;
  position: absolute;
  top: 8px;
  right: 8px;
  width: 26px;
  height: 26px;
  display: grid;
  place-items: center;
  color: var(--faint);
  border-radius: var(--r-tile);
  opacity: 0;
}
.inner.on .close,
:global(article:hover) .close {
  opacity: 1;
}
.close:hover {
  background: var(--hover);
  color: inherit;
}
.inner.on .go,
:global(article:hover) .go {
  display: inline;
  color: var(--fg);
}
.inner.on .when,
:global(article:hover) .when {
  display: none;
}
</style>
