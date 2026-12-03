<script setup lang="ts">
// The editor sheet: tabs for the look's tokens, per-app keys and desktop
// config, gap tokens, the seed generator, the wallpaper generator, contrast
// and the file.
import { Tabs, TabsList, TabsPanel, TabsTab, TabsIndicator } from "@ui-sdk/vue/tabs"
import { state } from "../state"
import LookPanel from "./LookPanel.vue"
import AppsPanel from "./AppsPanel.vue"
import GapsPanel from "./GapsPanel.vue"
import SeedsPanel from "./SeedsPanel.vue"
import GeneratePanel from "./GeneratePanel.vue"
import ContrastPanel from "./ContrastPanel.vue"
import FilePanel from "./FilePanel.vue"

const TABS = [
  { value: "look", label: "Look" },
  { value: "seeds", label: "Seeds" },
  { value: "generate", label: "Generate" },
  { value: "contrast", label: "Contrast" },
  { value: "apps", label: "Apps" },
  { value: "gaps", label: "Gaps" },
  { value: "file", label: "File" },
]
</script>

<template>
  <aside class="sheet">
    <Tabs default-value="look" class="tabs">
      <div class="sheet-head">
        <div class="title">
          <h2>{{ state.look.title ?? state.look.name }}</h2>
          <span>{{ state.look.description }}</span>
        </div>
        <TabsList aria-label="Editor" class="l-capsule tablist">
          <TabsIndicator class="tab-ind" />
          <TabsTab v-for="t in TABS" :key="t.value" :value="t.value" class="l-chip tab">{{ t.label }}</TabsTab>
        </TabsList>
      </div>
      <div class="scroll">
        <TabsPanel value="look"><LookPanel /></TabsPanel>
        <TabsPanel value="seeds"><SeedsPanel /></TabsPanel>
        <TabsPanel value="generate"><GeneratePanel /></TabsPanel>
        <TabsPanel value="contrast"><ContrastPanel /></TabsPanel>
        <TabsPanel value="apps"><AppsPanel /></TabsPanel>
        <TabsPanel value="gaps"><GapsPanel /></TabsPanel>
        <TabsPanel value="file"><FilePanel /></TabsPanel>
      </div>
    </Tabs>
  </aside>
</template>

<style scoped>
.sheet {
  margin: 12px 12px 12px 0;
  border-radius: 30px;
  background: var(--lab-1);
  box-shadow: 0 30px 80px -30px rgb(0 0 0 / 0.8);
  overflow: hidden;
  min-height: 0;
}
.tabs {
  display: grid;
  grid-template-rows: auto minmax(0, 1fr);
  height: 100%;
}
.sheet-head {
  padding: 22px 18px 12px;
  display: grid;
  gap: 16px;
}
.title {
  padding: 0 6px;
}
h2 {
  margin: 0;
  font-size: 22px;
  font-weight: 650;
  letter-spacing: -0.02em;
}
.title span {
  color: var(--lab-dim);
  font-size: 13.5px;
}
.tablist {
  position: relative;
  display: flex;
  width: 100%;
  min-width: 0;
  gap: 2px;
  justify-content: space-between;
  background: var(--lab-2);
  backdrop-filter: none;
  box-shadow: none;
}
.tab-ind {
  position: absolute;
  left: var(--active-tab-left);
  width: var(--active-tab-width);
  top: 5px;
  bottom: 5px;
  border-radius: 999px;
  background: var(--lab-4);
  transition:
    left 280ms cubic-bezier(0.3, 1.15, 0.5, 1),
    width 280ms cubic-bezier(0.3, 1.15, 0.5, 1);
}
.tab {
  position: relative;
  padding: 0 5px;
  font-size: 13.5px;
  background: transparent !important;
}
.scroll {
  overflow: auto;
  padding: 4px 18px 28px;
  scrollbar-width: thin;
  scrollbar-color: var(--lab-4) transparent;
}
</style>
