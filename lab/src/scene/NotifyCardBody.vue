<script setup lang="ts">
// One notification card's inside (NotifyStack draws the card box around it):
// the header row, the hairline, the summary and body, the image, progress and
// buttons. `hide` blanks the content of a deck sheet behind the front card.
import { NATIVE_CARD as C } from "../tokens/notify"

defineProps<{
  c: {
    app: string
    column?: number
    summary: string
    body?: string
    emoji?: string
    urgency: "low" | "normal" | "critical"
    image?: boolean
    progress?: number
    live?: boolean
    actions?: string[]
  }
  time: string
  aspire: boolean
  spatial: boolean
  emoji: boolean
  thumb: string
  track: string
  accentColor: string
  mark: string
  hide?: boolean
}>()

const CLOSE = "M5 5 19 19M19 5 5 19"
</script>

<template>
  <div class="inner" :class="{ hidden: hide }">
    <i v-if="mark === 'stripe'" class="stripe" />
    <header class="head">
      <span class="tile">{{ c.urgency === "critical" ? "!" : c.app[0]!.toUpperCase() }}</span>
      <i v-if="mark === 'dot'" class="dot" />
      <span class="app">{{ c.app }}<template v-if="spatial && c.column"><span class="source"><svg viewBox="0 0 15 9" width="15" height="9" aria-hidden="true"><rect v-for="k in 4" :key="k" :x="(k - 1) * 4" y="1" width="3" height="7" rx="1" :class="{ on: k === c.column }" /></svg>column {{ c.column }}</span></template></span>
      <span v-if="spatial && c.live" class="live" title="updates in place"><i />live</span>
      <span class="time">{{ time }}</span>
      <button type="button" class="close" aria-label="Dismiss">
        <svg viewBox="0 0 24 24" :width="C.closeGlyph" :height="C.closeGlyph" aria-hidden="true"><path :d="CLOSE" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" fill="none" /></svg>
      </button>
    </header>
    <i class="rule" />
    <div class="content">
      <div class="text">
        <div class="summary">{{ c.summary }}</div>
        <!-- eslint-disable-next-line vue/no-v-html -- fixed sample markup -->
        <div v-if="c.body" class="body"><span v-html="c.body" /><template v-if="c.emoji && emoji">&nbsp;{{ c.emoji }}</template></div>
      </div>
      <span v-if="c.image && aspire" class="image" :style="{ background: thumb }" />
    </div>
    <div v-if="c.progress !== undefined" class="progress" :style="{ background: track }"><i :style="{ width: `${c.progress}%`, background: accentColor }" /></div>
    <div v-if="c.actions" class="actions">
      <button v-for="(a, k) in c.actions" :key="a" type="button" class="btn" :class="{ primary: k === 0 }">{{ a }}</button>
    </div>
  </div>
</template>

<style scoped>
.inner {
  display: flex;
  flex-direction: column;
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
.head {
  height: 20px;
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: var(--meta);
  line-height: 20px;
}
.tile {
  width: 20px;
  height: 20px;
  flex: none;
  border-radius: var(--r-tile);
  display: grid;
  place-items: center;
  background: var(--accent-fill);
  color: var(--accent-ink);
  font-weight: 700;
}
.dot {
  width: 8px;
  height: 8px;
  margin-right: -2px;
  border-radius: 50%;
  background: var(--accent-fill);
}
.app {
  flex: 1;
  min-width: 0;
  color: var(--body);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.time {
  color: var(--faint);
  font-variant-numeric: tabular-nums;
}
.close {
  all: unset;
  width: 22px;
  height: 22px;
  margin-right: -4px;
  display: grid;
  place-items: center;
  color: var(--faint);
  border-radius: var(--r-tile);
}
.close:hover {
  background: var(--hover);
  color: inherit;
}
.rule {
  display: block;
  height: 1px;
  margin: 6px 0 8px;
  background: var(--hair);
}
.content {
  display: flex;
  gap: 10px;
  align-items: flex-start;
}
.text {
  flex: 1;
  min-width: 0;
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
.source {
  margin-left: 8px;
  color: var(--faint);
  display: inline-flex;
  align-items: center;
  gap: 5px;
}
.source rect {
  fill: var(--hair);
}
.source rect.on {
  fill: var(--accent-fill);
}
.live {
  display: inline-flex;
  align-items: center;
  gap: 5px;
  color: var(--accent-fill);
  font-size: var(--meta);
}
.live i {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--accent-fill);
  box-shadow: 0 0 6px var(--accent-fill);
}
</style>
