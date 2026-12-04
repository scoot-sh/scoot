<script setup lang="ts">
// The auth kit's options (lab_set_auth_kit): the view and every state it
// drives its components into, through lab.setAuthKit, which refuses a bad
// value and changes nothing.
import { ref } from "vue"
import { Toggle } from "@ui-sdk/vue/toggle"
import { lab } from "../agent"
import { ARMED, authKit, FIELD_STATES, PICKERS, USER_SETS, VIEWS } from "../scene/auth/kit"
import OptField from "./OptField.vue"
import OptGroup from "./OptGroup.vue"
import OptSelect from "./OptSelect.vue"

const note = ref("")
function set(o: Record<string, unknown>): boolean {
  const r = lab.setAuthKit(o)
  note.value = "error" in r ? `Not set: ${r.error}` : ""
  return r.ok
}
const opts = (list: readonly string[]) => list.map((v) => ({ value: v, label: v }))
const num = (v: string) => (v.trim() === "" ? NaN : Number(v))
const TOGGLES = [
  ["caps", "Caps Lock"],
  ["focused", "focused"],
  ["userMenuOpen", "user menu"],
  ["sessionOpen", "session menu"],
  ["hour12", "12-hour"],
  ["highContrast", "high contrast"],
] as const
</script>

<template>
  <OptGroup title="Auth kit" surface="authkit" :note="note">
    <OptSelect label="view" name="Auth kit view" :value="authKit.view" :options="opts(VIEWS)" @set="(v) => set({ view: v })" />
    <OptSelect label="field" name="Auth kit field" :value="authKit.state" :options="opts(FIELD_STATES)" @set="(v) => set({ state: v })" />
    <OptSelect label="users" name="Auth kit users" :value="authKit.users" :options="opts(USER_SETS)" @set="(v) => set({ users: v })" />
    <OptSelect label="picker" name="Auth kit picker" :value="authKit.picker" :options="opts(PICKERS)" @set="(v) => set({ picker: v })" />
    <OptSelect label="armed" name="Auth kit armed" :value="authKit.armed" :options="opts(ARMED)" @set="(v) => set({ armed: v })" />
    <Toggle v-for="[key, label] in TOGGLES" :key="key" :pressed="authKit[key]" :aria-label="`Auth kit ${label}`" class="l-chip opt" @update:pressed="(on: boolean) => set({ [key]: on })">{{ label }}</Toggle>
    <OptField label="typed" name="Auth kit typed characters" type="number" :min="0" :max="4096" :size="4" :value="authKit.chars" @set="(v, done) => done(set({ chars: num(v) }))" />
    <OptField label="lockout seconds" name="Auth kit lockout seconds" type="number" :min="0" :max="86400" :size="5" :value="authKit.lockoutSeconds" @set="(v, done) => done(set({ lockoutSeconds: num(v) }))" />
    <OptField label="sessions" name="Auth kit sessions" type="number" :min="0" :max="12" :size="3" :value="authKit.sessions" @set="(v, done) => done(set({ sessions: num(v) }))" />
    <OptField label="text scale" name="Auth kit text scale" type="number" :min="1" :max="2" :step="0.1" :size="3" :value="authKit.textScale" @set="(v, done) => done(set({ textScale: num(v) }))" />
    <OptField label="layout" name="Auth kit layout" placeholder="one" :maxlength="3" :size="4" :value="authKit.layout" @set="(v, done) => done(set({ layout: v.trim() || null }))" />
    <OptField label="message" name="Auth kit message" placeholder="none" :size="16" :value="authKit.message" @set="(v, done) => done(set({ message: v.trim() ? v : null }))" />
    <OptField label="time" name="Auth kit time" type="datetime-local" :size="25" :value="authKit.time" @set="(v, done) => done(set({ time: v || null }))" />
  </OptGroup>
</template>
