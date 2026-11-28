<script setup lang="ts">
// btop in foot: rounded boxes in the terminal palette, meters as filled
// runs. Deterministic numbers so screenshots compare.
import { useFoot } from "./foot"

import { computed } from "vue"
const props = defineProps<{ kind: string; focused: boolean; w: number; h: number; title: string }>()
const foot = useFoot()
// Show as many core rows as the cpu box holds whole, as btop does.
const shownCores = computed(() => {
  const line = foot.value.fontPx * 1.3
  const box = ((props.h - 2 * 16) * 1.25) / 2.95 - 2 * line
  return Math.max(1, Math.min(8, Math.floor(box / line) - 3))
})
const cores = [32, 31, 27, 1, 18, 9, 44, 12]
const spark = [3, 5, 4, 6, 8, 5, 3, 2, 4, 7, 9, 6, 4, 3, 5, 8, 6, 4, 3, 2, 3, 5, 7, 6, 5, 4, 6, 8, 9, 7, 5, 3, 4, 6, 5, 3]
const mem = [
  ["Used", 2.41, 34],
  ["Avail", 4.89, 66],
  ["Cache", 5.87, 79],
  ["Free", 0.27, 4],
] as const
</script>

<template>
  <div class="btop" :style="foot.style">
    <section class="box cpu">
      <header><span class="hl">¹cpu</span><span>menu</span><span>preset *</span><span class="right">23:33:49 · 1500ms</span></header>
      <div class="cpu-body">
        <div class="graph">
          <span v-for="(v, i) in spark" :key="i" :style="{ height: `${v * 10}%`, background: v > 7 ? 'var(--c1)' : v > 4 ? 'var(--c3)' : 'var(--c2)' }" />
        </div>
        <div class="cores">
          <div class="row"><b>CPU</b><span class="meter"><i :style="{ width: '15%' }" /></span><span>15%</span><span class="muted">21°C</span></div>
          <div v-for="(c, i) in cores.slice(0, shownCores)" :key="i" class="row">
            <b>C{{ i }}</b><span class="meter"><i :style="{ width: `${c}%` }" /></span><span>{{ c }}%</span>
          </div>
          <div class="row load"><span class="muted">Load avg:</span> 0.43 0.58 0.58</div>
        </div>
      </div>
    </section>
    <section class="box mem">
      <header><span class="hl">²mem</span><span class="right">7.30 GiB</span></header>
      <div v-for="[k, v, p] in mem" :key="k" class="row">
        <span class="key">{{ k }}</span><span class="meter dots"><i :style="{ width: `${p}%` }" /></span><span>{{ v.toFixed(2) }} GiB</span>
      </div>
    </section>
    <section class="box net">
      <header><span class="hl">³net</span><span>192.168.1.64</span><span class="right">wlan0</span></header>
      <div class="row"><span style="color: var(--c2)">▼</span> 3.55 KiB/s <span class="muted">(28.4 Kibps)</span></div>
      <div class="row"><span style="color: var(--c5)">▲</span> 3.66 KiB/s <span class="muted">(29.3 Kibps)</span></div>
    </section>
  </div>
</template>

<style scoped>
.btop {
  position: absolute;
  inset: 0;
  overflow: hidden;
  display: grid;
  grid-template-rows: 1.25fr 1fr 0.7fr;
  gap: 1em;
  white-space: nowrap;
}
.box {
  position: relative;
  border: 1px solid var(--c8);
  border-radius: 0.5em;
  padding: 0.9em 0.8em 0.4em;
  min-height: 0;
}
.box header {
  position: absolute;
  top: -0.68em;
  left: 0.6em;
  right: 0.6em;
  display: flex;
  gap: 0.8em;
}
.box header span {
  background: var(--term-bg);
  padding: 0 0.25em;
}
.box header .right {
  margin-left: auto;
}
.hl {
  color: var(--accent);
  font-weight: 700;
}
.cpu-body {
  overflow: hidden;
  min-height: 0;
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 1em;
  height: calc(100% - 0.4em);
}
.graph {
  display: flex;
  align-items: flex-end;
  gap: 2px;
  height: 80%;
  align-self: center;
}
.graph span {
  flex: 1;
  border-radius: 1px;
  opacity: 0.9;
}
.row {
  display: flex;
  gap: 0.6em;
  align-items: center;
}
.row b {
  width: 2.4em;
}
.key {
  width: 3.4em;
}
.meter {
  flex: 1;
  height: 0.5em;
  background: color-mix(in srgb, var(--c8) 40%, transparent);
  border-radius: 1px;
  overflow: hidden;
}
.meter i {
  display: block;
  height: 100%;
  background: linear-gradient(90deg, var(--c2), var(--c3), var(--c1));
}
.meter.dots i {
  background: var(--c4);
}
.muted {
  color: var(--dim);
}
.load {
  margin-top: 0.2em;
}
</style>
