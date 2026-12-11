<script setup lang="ts">
// The lock screen mock's options (lab_set_lock): every one goes through
// lab.setLock, which refuses a bad value and changes nothing.
import { ref } from "vue"
import { Toggle } from "@ui-sdk/vue/toggle"
import { lab } from "../agent"
import { state } from "../state"
import { LOCK_STATES, LOCK_VARIANTS } from "../scene/lock/layout"
import { MESSAGE_LIMIT, USER_LIMIT, type LockOptions } from "../scene/lock/options"
import OptField from "./OptField.vue"
import OptGroup from "./OptGroup.vue"
import OptSelect from "./OptSelect.vue"

const note = ref("")
const opts = (list: readonly string[]) => list.map((v) => ({ value: v, label: v }))
function set(o: LockOptions): boolean {
  const r = lab.setLock(o)
  note.value = "error" in r ? `Not set: ${r.error}` : ""
  return r.ok
}
const int = (v: string) => (v.trim() === "" ? NaN : Number(v))
</script>

<template>
  <OptGroup title="Lock" surface="lock" :note="note">
    <OptSelect label="variant" name="Lock variant" :value="state.lock.variant" :options="opts(LOCK_VARIANTS)" @set="(v) => set({ variant: v as LockOptions['variant'] })" />
    <OptSelect label="state" name="Lock state" :value="state.lock.state" :options="opts(LOCK_STATES)" @set="(v) => set({ state: v as LockOptions['state'] })" />
    <OptSelect
      label="output"
      name="Lock output"
      :value="state.lock.output"
      :options="[
        { value: 'focused', label: 'focused (the field)' },
        { value: 'other', label: 'other (clock only)' },
      ]"
      @set="(v) => set({ output: v as LockOptions['output'] })"
    />
    <Toggle :pressed="state.lock.caps" aria-label="Lock Caps Lock" class="l-chip opt" @update:pressed="(on: boolean) => set({ caps: on })">Caps Lock</Toggle>
    <OptField label="typed" name="Lock typed characters" type="number" :min="0" :max="256" :size="4" :value="state.lock.chars" @set="(v, done) => done(set({ chars: int(v) }))" />
    <OptField label="lockout seconds" name="Lock lockout seconds" type="number" :min="1" :max="3600" :size="5" :value="state.lock.lockoutSeconds" @set="(v, done) => done(set({ lockoutSeconds: int(v) }))" />
    <OptField label="checking ms" name="Lock checking ms" type="number" :min="0" :max="60000" :step="100" :size="6" :value="state.lock.checkingMs" @set="(v, done) => done(set({ checkingMs: int(v) }))" />
    <OptField label="layout" name="Lock layout" placeholder="one" :maxlength="12" :size="5" :value="state.lock.layout" @set="(v, done) => done(set({ layout: v.trim() || null }))" />
    <OptField label="user" name="Lock user" :maxlength="USER_LIMIT" :size="12" :value="state.lock.user" @set="(v, done) => done(set({ user: v }))" />
    <OptField label="login" name="Lock login" :maxlength="32" :size="8" :value="state.lock.login" @set="(v, done) => done(set({ login: v }))" />
    <Toggle :pressed="state.lock.picture" aria-label="Lock picture" class="l-chip opt" @update:pressed="(on: boolean) => set({ picture: on })">picture</Toggle>
    <OptField label="message" name="Lock message" placeholder="the state's own" :maxlength="MESSAGE_LIMIT" :size="18" :value="state.lock.message" @set="(v, done) => done(set({ message: v.trim() ? v : null }))" />
  </OptGroup>
</template>
