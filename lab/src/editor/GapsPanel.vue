<script setup lang="ts">
// Proposed tokens, grouped by the gap effect each one switches on, with its
// CPU cost. In "scoot-native only" mode none of them draw. The wallpaper
// transitions (scootbg's own, with the chrome cross-fade) are driven, not
// switched on by a token, so their player sits first; it plays on slot A.
// The tokens are the edited slot's (the head's slot switch, slot.ts).
import { computed } from "vue"
import { setToken, getToken } from "../edit"
import { GAP_LIST as GAPS, NATIVE_EFFECTS } from "../fidelity"
import { drawnGaps, state } from "../state"
import { activeGaps, GAP_SAMPLE, LAB_LEAVES, leafTouches } from "../tokens/lab-ext"
import { labFieldKind } from "./fields"
import TokenField from "./TokenField.vue"
import TransitionPanel from "./TransitionPanel.vue"
import { editLook, editSlot, editSlotName } from "./slot"

const drawn = computed(() => drawnGaps(editLook.value))
const lookGaps = computed(() => activeGaps(editLook.value.lab))
/** The edited slot's lab tokens, which the two buttons set and clear. */
function setLab(lab: typeof editLook.value.lab) {
  editLook.value.lab = lab
}
const COST: Record<string, string> = { free: "free", cheap: "cheap", moderate: "moderate", expensive: "expensive" }
</script>

<template>
  <div class="stack">
    <div class="intro">
      <p>
        <b>native</b> effects are what scootui and the compositor draw today. <b>gap</b> effects need new work in scoot; the lab draws them only in aspirational mode, badged on the desktop.
      </p>
      <div class="try">
        <button type="button" class="l-chip l-primary" @click="setLab({ ...(editLook.lab ?? {}), ...GAP_SAMPLE })">Try a sample of gap effects</button>
        <button type="button" class="l-chip" @click="setLab(undefined)">Clear lab tokens</button>
      </div>
      <p class="mode">Now: <b>{{ state.fidelity === "native" ? "scoot-native only" : "aspirational" }}</b> · {{ lookGaps.length }} set · {{ drawn.length }} drawn in {{ editSlotName }}</p>
    </div>
    <TransitionPanel />
    <article v-for="g in GAPS" :key="g.id" class="gap" :data-on="(lookGaps as string[]).includes(g.id) || undefined">
      <header>
        <code>gap:{{ g.id }}</code>
        <span class="cost" :data-cost="g.cost">{{ COST[g.cost] }}</span>
        <span v-if="!g.rendered" class="cost">not drawn</span>
      </header>
      <h4>{{ g.title }}</h4>
      <p>{{ g.description }}</p>
      <p v-if="g.cheaperPath" class="cheap">{{ g.cheaperPath }}</p>
      <div v-if="LAB_LEAVES.some((l) => leafTouches(l, g.id))" class="fields">
        <TokenField
          v-for="leaf in LAB_LEAVES.filter((l) => leafTouches(l, g.id) && l.kind !== 'colors' && l.kind !== 'color-pair' && l.kind !== 'scene')"
          :key="leaf.key"
          :path="`lab.${leaf.key}`"
          :kind="labFieldKind(leaf)"
          :value="getToken(`lab.${leaf.key}`, editSlot)"
          :help="leaf.help"
          clearable
          :apply="(v) => setToken(`lab.${leaf.key}`, v, editSlot)"
        />
        <TokenField
          v-for="leaf in LAB_LEAVES.filter((l) => leafTouches(l, g.id) && (l.kind === 'colors' || l.kind === 'color-pair'))"
          :key="leaf.key"
          class="wide"
          :path="`lab.${leaf.key}`"
          :label="`lab.${leaf.key} (comma-separated hex)`"
          :kind="{ type: 'text' }"
          :value="(getToken(`lab.${leaf.key}`, editSlot) as string[] | undefined)?.join(', ')"
          clearable
          :apply="(v) => setToken(`lab.${leaf.key}`, v === undefined ? undefined : String(v).split(/[\s,]+/).filter(Boolean), editSlot)"
        />
      </div>
    </article>
    <article class="gap native">
      <header><code>native</code></header>
      <ul>
        <li v-for="n in NATIVE_EFFECTS" :key="n">{{ n }}</li>
      </ul>
    </article>
  </div>
</template>

<style scoped>
.stack {
  display: grid;
  gap: 12px;
}
.intro p {
  margin: 0 0 6px;
  color: var(--lab-dim);
  font-size: 13.5px;
}
.try {
  display: flex;
  gap: 8px;
  margin: 12px 0;
}
.intro b {
  color: var(--lab-text);
  font-weight: 600;
}
.gap {
  background: var(--lab-2);
  border-radius: 20px;
  padding: 16px 18px;
}
.gap[data-on] {
  box-shadow: inset 0 0 0 1.5px rgb(229 181 103 / 0.45);
}
header {
  display: flex;
  gap: 8px;
  align-items: center;
}
code {
  font: 600 12.5px var(--lab-mono);
  color: var(--lab-warn);
}
.native code {
  color: var(--lab-good);
}
.cost {
  font-size: 11px;
  font-weight: 600;
  padding: 3px 8px;
  border-radius: 999px;
  background: var(--lab-3);
  color: var(--lab-dim);
}
.cost[data-cost="expensive"] {
  color: var(--lab-bad);
}
.cost[data-cost="moderate"] {
  color: var(--lab-warn);
}
.cost[data-cost="free"],
.cost[data-cost="cheap"] {
  color: var(--lab-good);
}
h4 {
  margin: 10px 0 4px;
  font-size: 14.5px;
  font-weight: 600;
}
p {
  margin: 0;
  color: var(--lab-dim);
  font-size: 13px;
  line-height: 1.55;
}
.cheap {
  margin-top: 6px;
  color: var(--lab-faint);
}
.fields {
  margin-top: 14px;
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 12px;
}
.fields .wide {
  grid-column: 1 / -1;
}
ul {
  margin: 10px 0 0;
  padding-left: 18px;
  color: var(--lab-dim);
  font-size: 13px;
  line-height: 1.6;
}
</style>
