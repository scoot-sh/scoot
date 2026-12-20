<script setup lang="ts">
// The greeter mock's options (lab_set_greeter): its direction and
// conversation state, the user list or a typed name and which user, Caps
// Lock, the session menu and which session, a power confirm, the lockout's
// seconds and the PAM messages the info scenario shows. All through
// lab.setGreeter, which refuses a bad value and changes nothing.
import { computed, ref } from "vue"
import { Toggle } from "@ui-sdk/vue/toggle"
import { lab } from "../agent"
import { state } from "../state"
import { GREET_SAMPLE, GREET_SCENARIOS, GREET_VARIANT_TITLES, GREET_VARIANTS, PAM_INPUT_MAX, type GreetOptions } from "../greet"
import { OTHER_USER } from "../scene/auth/types"
import { pamLines } from "../editor/reference/format"
import OptField from "./OptField.vue"
import OptGroup from "./OptGroup.vue"
import OptSelect from "./OptSelect.vue"

const note = ref("")
function set(o: GreetOptions): boolean {
  const r = lab.setGreeter(o)
  note.value = "error" in r ? `Not set: ${r.error}` : ""
  return r.ok
}
const VARIANTS = GREET_VARIANTS.map((v) => ({ value: v, label: GREET_VARIANT_TITLES[v] }))
const SCENARIOS = GREET_SCENARIOS.map((v) => ({ value: v, label: v }))
// By login (the identity); "Other…" is OTHER_USER, carried here as "other" (a login never is: no list holds it).
const OTHER = "other"
const USERS = [...GREET_SAMPLE.users.map((u) => ({ value: u.name, label: u.full ? `${u.full} (${u.name})` : u.name })), { value: OTHER, label: "Other…" }]
const SESSIONS = GREET_SAMPLE.sessions.map((s, i) => ({ value: String(i), label: s }))
const CONFIRMS = [
  { value: "none", label: "none" },
  { value: "suspend", label: "Suspend" },
  { value: "restart", label: "Restart" },
  { value: "poweroff", label: "Shut down" },
]
const pam = computed(() => state.greet.pam?.join("\n") ?? null)
</script>

<template>
  <OptGroup title="Greeter" surface="greeter" :note="note">
    <OptSelect label="direction" name="Greeter direction" :value="state.greet.variant" :options="VARIANTS" @set="(v) => set({ variant: v as GreetOptions['variant'] })" />
    <OptSelect label="scenario" name="Greeter scenario" :value="state.greet.scenario" :options="SCENARIOS" @set="(v) => set({ scenario: v as GreetOptions['scenario'] })" />
    <Toggle :pressed="state.greet.users === 'list'" aria-label="Greeter user list" title="greet.toml user-list: off asks for a typed username and lists nobody" class="l-chip opt" @update:pressed="(on: boolean) => set({ users: on ? 'list' : 'typed' })">User list</Toggle>
    <OptSelect label="user" name="Greeter user" :value="state.greet.user === OTHER_USER ? OTHER : state.greet.user" :options="USERS" @set="(v) => set({ user: v === OTHER ? OTHER_USER : v })" />
    <Toggle :pressed="state.greet.caps" aria-label="Greeter Caps Lock" class="l-chip opt" @update:pressed="(on: boolean) => set({ caps: on })">Caps</Toggle>
    <Toggle :pressed="state.greet.sessionOpen" aria-label="Greeter sessions" class="l-chip opt" @update:pressed="(on: boolean) => set({ sessionOpen: on })">Sessions</Toggle>
    <OptSelect label="session" name="Greeter session" :value="String(state.greet.session)" :options="SESSIONS" @set="(v) => set({ session: Number(v) })" />
    <OptSelect label="power confirm" name="Greeter power confirm" :value="state.greet.confirm ?? 'none'" :options="CONFIRMS" @set="(v) => set({ confirm: v === 'none' ? null : (v as GreetOptions['confirm']) })" />
    <OptField
      label="lockout seconds"
      name="Greeter lockout seconds"
      type="number"
      :min="0"
      :max="86400"
      :size="6"
      :value="state.greet.lockoutSeconds"
      @set="(v, done) => done(set({ lockoutSeconds: v.trim() === '' ? NaN : Number(v) }))"
    />
    <OptField
      label="PAM messages"
      name="Greeter PAM messages"
      type="lines"
      placeholder="One per line (the info scenario); empty: the sample"
      :maxlength="PAM_INPUT_MAX.entries * (PAM_INPUT_MAX.chars + 1)"
      :value="pam"
      @set="(v, done) => done(set({ pam: pamLines(v) }))"
    />
  </OptGroup>
</template>
