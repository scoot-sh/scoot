<script setup lang="ts">
// The options of every surface that is on and has some, on one row under
// the header's capsules. Nothing renders while none is on, so the desktop
// at rest keeps its size.
import { state } from "../state"
import AuthKitOptions from "./AuthKitOptions.vue"
import GreeterOptions from "./GreeterOptions.vue"
import LockOptions from "./LockOptions.vue"
import NotifyOptions from "./NotifyOptions.vue"
import PickerOptions from "./PickerOptions.vue"
</script>

<template>
  <div v-if="state.surfaces.greeter || state.surfaces.lock || state.surfaces.notifications || state.surfaces.authkit || state.surfaces.picker" class="surface-opts">
    <GreeterOptions v-if="state.surfaces.greeter" />
    <LockOptions v-if="state.surfaces.lock" />
    <NotifyOptions v-if="state.surfaces.notifications" />
    <AuthKitOptions v-if="state.surfaces.authkit" />
    <PickerOptions v-if="state.surfaces.picker" />
  </div>
</template>

<style>
.surface-opts {
  flex-basis: 100%;
  display: flex;
  flex-wrap: wrap;
  gap: 10px;
}
.opt-group {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 4px;
  min-height: 46px;
  padding: 5px 6px 5px 16px;
  border-radius: 23px;
  background: var(--lab-glass);
  backdrop-filter: blur(24px) saturate(1.5);
  -webkit-backdrop-filter: blur(24px) saturate(1.5);
  box-shadow:
    0 10px 30px -12px rgb(0 0 0 / 0.55),
    inset 0 1px 0 rgb(255 255 255 / 0.05);
}
.opt-title {
  font-size: 13px;
  font-weight: 620;
  margin-right: 6px;
}
.l-chip.opt {
  height: 32px;
  padding: 0 12px;
  font-size: 13px;
  gap: 6px;
}
.opt-k {
  color: var(--lab-faint);
  font-size: 12.5px;
}
.l-chip.opt[aria-pressed="true"] .opt-k,
.l-chip.opt[data-pressed] .opt-k {
  color: var(--lab-dim);
}
.l-chip.opt-field {
  cursor: default;
  padding-right: 4px;
}
.l-chip.opt-field:hover {
  background: transparent;
}
.l-chip.opt-field.lines {
  height: auto;
  min-height: 32px;
  align-items: flex-start;
  padding-top: 4px;
  padding-bottom: 4px;
}
.l-chip.opt-field.lines .opt-k {
  padding-top: 4px;
}
.opt-input {
  all: unset;
  box-sizing: border-box;
  height: 26px;
  padding: 0 8px;
  border-radius: 9px;
  background: var(--lab-3);
  color: var(--lab-text);
  font: 12.5px var(--lab-mono);
  transition: box-shadow 140ms ease;
}
textarea.opt-input {
  height: auto;
  padding: 4px 8px;
  line-height: 1.45;
  white-space: pre-wrap;
  resize: vertical;
}
.opt-input::placeholder {
  color: var(--lab-faint);
}
.opt-input:hover {
  background: var(--lab-4);
}
.opt-input:focus-visible {
  box-shadow: 0 0 0 2px var(--lab-accent);
}
.opt-input::-webkit-calendar-picker-indicator {
  filter: invert(0.8);
}
.opt-note {
  margin: 0 8px;
  font-size: 12.5px;
  color: var(--lab-bad);
}
</style>
