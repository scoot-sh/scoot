<script setup lang="ts">
// The editor sheet: tabs for the look's tokens, the seed generator, the
// wallpaper generator, the scene JSON editor, the bar designer, contrast,
// per-app keys and desktop config, gap tokens, the file, and the read-only
// reference. The head's slot switch picks the look the token tabs edit
// (slot.ts).
import { computed } from "vue"
import { Tabs, TabsList, TabsPanel, TabsTab, TabsIndicator } from "@ui-sdk/vue/tabs"
import { SegmentedControl, SegmentedControlIndicator, SegmentedControlItem } from "@ui-sdk/vue/segmented-control"
import type { Slot } from "../edit"
import { editLook, editSlot, setEditSlot, slotNote } from "./slot"
import LookPanel from "./LookPanel.vue"
import AppsPanel from "./AppsPanel.vue"
import GapsPanel from "./GapsPanel.vue"
import SeedsPanel from "./SeedsPanel.vue"
import GeneratePanel from "./GeneratePanel.vue"
import ContrastPanel from "./ContrastPanel.vue"
import FilePanel from "./FilePanel.vue"
import ScenePanel from "./ScenePanel.vue"
import BarPanel from "./BarPanel.vue"
import ReferencePanel from "./ReferencePanel.vue"

const TABS = [
  { value: "look", label: "Look" },
  { value: "seeds", label: "Seeds" },
  { value: "generate", label: "Generate" },
  { value: "scene", label: "Scene" },
  { value: "bar", label: "Bar" },
  { value: "contrast", label: "Contrast" },
  { value: "apps", label: "Apps" },
  { value: "gaps", label: "Gaps" },
  { value: "file", label: "File" },
  { value: "reference", label: "Reference" },
]
const slot = computed({ get: () => editSlot.value, set: (v: Slot | null) => v && setEditSlot(v) })
</script>

<template>
  <aside class="sheet" data-lab-chrome>
    <Tabs default-value="look" class="tabs">
      <div class="sheet-head">
        <div class="title">
          <div class="head-row">
            <h2>{{ editLook.title ?? editLook.name }}</h2>
            <div class="slot">
              <span class="slot-label" aria-hidden="true">Editing</span>
              <SegmentedControl v-model="slot" aria-label="Edit slot" class="l-seg">
                <SegmentedControlIndicator class="l-seg-ind" />
                <SegmentedControlItem value="a" class="l-chip" aria-label="Edit slot A">Slot A</SegmentedControlItem>
                <SegmentedControlItem value="b" class="l-chip" aria-label="Edit slot B">Slot B</SegmentedControlItem>
              </SegmentedControl>
            </div>
          </div>
          <span>{{ editLook.description }}</span>
        </div>
        <!-- Read out, not shown: the switch and the title show the slot. -->
        <p class="l-sr-only" role="status" aria-label="Edit slot result">{{ slotNote }}</p>
        <TabsList aria-label="Editor" class="l-capsule tablist">
          <TabsIndicator class="tab-ind" />
          <TabsTab v-for="t in TABS" :key="t.value" :value="t.value" class="l-chip tab">{{ t.label }}</TabsTab>
        </TabsList>
      </div>
      <div class="scroll">
        <TabsPanel value="look"><LookPanel /></TabsPanel>
        <TabsPanel value="seeds"><SeedsPanel /></TabsPanel>
        <TabsPanel value="generate"><GeneratePanel /></TabsPanel>
        <TabsPanel value="scene"><ScenePanel /></TabsPanel>
        <TabsPanel value="bar"><BarPanel /></TabsPanel>
        <TabsPanel value="contrast"><ContrastPanel /></TabsPanel>
        <TabsPanel value="apps"><AppsPanel /></TabsPanel>
        <TabsPanel value="gaps"><GapsPanel /></TabsPanel>
        <TabsPanel value="file"><FilePanel /></TabsPanel>
        <TabsPanel value="reference"><ReferencePanel /></TabsPanel>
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
.head-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
}
.head-row h2 {
  min-width: 0;
  overflow-wrap: anywhere;
}
.title {
  padding: 0 6px;
  min-width: 0;
}
.slot {
  display: flex;
  align-items: center;
  gap: 8px;
  flex: none;
}
.slot-label {
  color: var(--lab-dim);
  font-size: 12.5px;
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
/* Two rows once the tabs outgrow one: each row fills the sheet's width,
   and the indicator follows the active tab's row. */
.tablist {
  position: relative;
  display: flex;
  flex-wrap: wrap;
  width: 100%;
  min-width: 0;
  gap: 2px;
  border-radius: 23px;
  background: var(--lab-2);
  backdrop-filter: none;
  box-shadow: none;
}
.tab-ind {
  position: absolute;
  left: var(--active-tab-left);
  width: var(--active-tab-width);
  top: var(--active-tab-top);
  height: var(--active-tab-height);
  border-radius: 999px;
  background: var(--lab-4);
  transition:
    left 280ms cubic-bezier(0.3, 1.15, 0.5, 1),
    top 280ms cubic-bezier(0.3, 1.15, 0.5, 1),
    width 280ms cubic-bezier(0.3, 1.15, 0.5, 1);
}
.tab {
  position: relative;
  flex: 1 1 auto;
  justify-content: center;
  padding: 0 8px;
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
