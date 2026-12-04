<script setup lang="ts">
// The notification stack's options: how many cards show
// (lab_set_notifications), the deck held fanned out (lab_set_notify_fan)
// and the card the pointer rests on (lab_set_notify_hover).
import { computed, ref } from "vue"
import { Toggle } from "@ui-sdk/vue/toggle"
import { lab } from "../agent"
import { state } from "../state"
import OptGroup from "./OptGroup.vue"
import OptSelect from "./OptSelect.vue"

const note = ref("")
const said = (r: { ok: boolean; error?: string }) => (note.value = r.ok ? "" : `Not set: ${r.error}`)
const COUNTS = [1, 2, 3, 4].map((n) => ({ value: String(n), label: `${n} card${n > 1 ? "s" : ""}` }))
// A hovered card past the shown count is no card at all: the menu offers the shown ones.
const hovers = computed(() => [{ value: "-1", label: "none" }, ...Array.from({ length: state.notifyCount }, (_, i) => ({ value: String(i), label: i === 0 ? "card 1 (newest)" : `card ${i + 1}` }))])
const hover = computed(() => String(state.notifyHover < state.notifyCount ? state.notifyHover : -1))
</script>

<template>
  <OptGroup title="Notifications" surface="notifications" :note="note">
    <OptSelect label="shown" name="Notifications shown" :value="String(state.notifyCount)" :options="COUNTS" @set="(v) => said(lab.setNotifications(Number(v)))" />
    <Toggle :pressed="state.notifyFan" aria-label="Notifications fan open" class="l-chip opt" @update:pressed="(on: boolean) => said(lab.setNotifyFan(on))">fan open</Toggle>
    <OptSelect label="pointer on" name="Notifications pointer on" :value="hover" :options="hovers" @set="(v) => said(lab.setNotifyHover(Number(v)))" />
  </OptGroup>
</template>
