<script setup lang="ts">
// scoot-look's contrast report (refusing and report-only pairs, contrast.rs)
// plus the pairs the desktop draws text with, by WCAG 2 ratio and APCA Lc,
// for the edited slot's look (the head's slot switch, slot.ts).
import { computed } from "vue"
import { editLook, editSlotName } from "./slot"
import { formatRatio, labPairs, scootPairs, type ContrastPair } from "../tokens/contrast"
import { resolveLook } from "../tokens/resolve"

const r = computed(() => resolveLook(editLook.value))
const groups = computed(() => [
  { title: "scoot-look report", note: "Refusing pairs stop `scoot look validate` for shipped and installed looks; the over-any-wallpaper pairs refuse shipped looks only and warn for installed ones.", pairs: scootPairs(r.value, editLook.value) },
  { title: "What the desktop draws", note: "Text and state pairs from the bar, launcher and cards.", pairs: labPairs(r.value) },
])
const fails = computed(() => groups.value.flatMap((g) => g.pairs).filter((p) => !p.passWcag))
const status = (p: ContrastPair) => (p.passWcag ? "pass" : p.refuses ? "refuse" : "warn")
/** The verdict as a word, so it never rests on color alone. */
const VERDICT = { pass: "Pass", warn: "Warn", refuse: "Refuse" } as const
</script>

<template>
  <div class="stack">
    <div class="summary" role="status" :data-bad="fails.some((f) => f.refuses) || undefined" :data-warn="fails.length || undefined">
      <b>{{ fails.length === 0 ? `Every pair passes in ${editSlotName}` : `${fails.length} pair${fails.length > 1 ? "s" : ""} below the bar in ${editSlotName}` }}</b>
      <span v-if="fails.some((f) => f.refuses)">· scoot would refuse this look</span>
    </div>
    <section v-for="g in groups" :key="g.title" class="group" :aria-label="g.title">
      <h3>{{ g.title }}</h3>
      <p>{{ g.note }}</p>
      <ul class="pairs" role="list">
        <li v-for="pr in g.pairs" :key="pr.name" class="pair" :data-status="status(pr)">
          <span class="sample" :style="{ background: pr.bg, color: pr.fg }" aria-hidden="true">Aa</span>
          <div class="who">
            <span class="name">{{ pr.name }}<i v-if="pr.refuses" class="ref">refusing</i></span>
            <span class="where">{{ pr.where }}</span>
          </div>
          <div class="nums">
            <span class="wcag"><b class="verdict">{{ VERDICT[status(pr)] }}</b> <span class="l-sr-only">WCAG</span>{{ formatRatio(pr.ratio) }}<small><span aria-hidden="true">/</span><span class="l-sr-only"> of </span>{{ pr.threshold }}</small></span>
            <span class="apca" :data-ok="pr.passApca || undefined">Lc {{ pr.lc.toFixed(0) }}<small><span aria-hidden="true">/</span><span class="l-sr-only"> of </span>{{ pr.lcTarget }}</small></span>
          </div>
        </li>
      </ul>
    </section>
  </div>
</template>

<style scoped>
.stack {
  display: grid;
  gap: 14px;
}
.summary {
  padding: 14px 16px;
  border-radius: 18px;
  background: rgb(127 191 142 / 0.1);
  color: var(--lab-good);
  font-size: 14px;
}
.summary[data-warn] {
  background: rgb(229 181 103 / 0.1);
  color: var(--lab-warn);
}
.summary[data-bad] {
  background: rgb(236 127 109 / 0.1);
  color: var(--lab-bad);
}
.group {
  background: var(--lab-2);
  border-radius: 20px;
  padding: 16px 14px 10px;
}
h3 {
  margin: 0 4px;
  font-size: 15px;
  font-weight: 620;
}
p {
  margin: 4px 4px 12px;
  color: var(--lab-dim);
  font-size: 13px;
}
.pairs {
  margin: 0;
  padding: 0;
  list-style: none;
}
.pair {
  display: grid;
  grid-template-columns: 46px 1fr auto;
  gap: 12px;
  align-items: center;
  padding: 8px 4px;
}
.sample {
  height: 38px;
  border-radius: 11px;
  display: grid;
  place-items: center;
  font-weight: 650;
  font-size: 15px;
  box-shadow: inset 0 0 0 1px rgb(255 255 255 / 0.06);
}
.who {
  display: grid;
  min-width: 0;
}
.name {
  font: 500 12.5px var(--lab-mono);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.ref {
  font: 600 10px var(--lab-font);
  font-style: normal;
  margin-left: 6px;
  color: var(--lab-faint);
}
.where {
  font-size: 12px;
  color: var(--lab-faint);
}
.nums {
  display: grid;
  justify-items: end;
  font: 600 13px var(--lab-mono);
}
.verdict {
  font: 650 10.5px/1 var(--lab-font);
  letter-spacing: 0.04em;
  text-transform: uppercase;
  margin-right: 4px;
}
small {
  color: var(--lab-faint);
  font-weight: 400;
}
.pair[data-status="pass"] .wcag {
  color: var(--lab-good);
}
.pair[data-status="warn"] .wcag {
  color: var(--lab-warn);
}
.pair[data-status="refuse"] .wcag {
  color: var(--lab-bad);
}
.apca {
  font-size: 11.5px;
  color: var(--lab-warn);
}
.apca[data-ok] {
  color: var(--lab-dim);
}
</style>
