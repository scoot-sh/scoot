<script setup lang="ts">
// A greeter composed only from the kit, direction C in the lock's grammar
// (brief §2): the kicker and clock, then who signs in (a typed name by
// default, a configured list as opt-in, one user as the lock's avatar
// row), the field with the session chip and the message row under it, and
// the power row in the subject's corner, far from the field. The focus
// chain is live: user list → field → session → Suspend → Restart → Shut
// down, Tab and Shift+Tab, Escape backing out a level. A kit preview: the
// greeter scene is its own session's.
import { computed, onBeforeUnmount, ref, watch } from "vue"
import { OUTPUTS, state } from "../../state"
import { clockPx, columnX, compact as isCompact, FIELD_WIDTH, POWER_INSET } from "../../tokens/auth"
import { useTheme } from "../theme"
import AuthBackdrop from "./AuthBackdrop.vue"
import Avatar from "./Avatar.vue"
import Clock from "./Clock.vue"
import PasswordField from "./PasswordField.vue"
import PowerActions from "./PowerActions.vue"
import SessionPicker from "./SessionPicker.vue"
import UserPicker from "./UserPicker.vue"
import { useFocusChain } from "./chain"
import { useAuthDemo } from "./demo"
import { authKit } from "./kit"
import { sampleUsers, SESSIONS, textSide } from "./screen"
import { useAuthTheme } from "./theme"
import { useBackdrop } from "./useBackdrop"
import { BOUNDS } from "./text"
import type { PowerAction } from "./types"

const t = useTheme()
const a = useAuthTheme()
const out = computed(() => OUTPUTS[state.output])
const side = computed(() => textSide(t.value, authKit.textScale))
const small = computed(() => isCompact(out.value.h))
const users = computed(() => sampleUsers(authKit.users))
const selected = ref<string | null>("alex")
const typed = ref("alex")
watch(users, (u) => (selected.value = u[0]?.user ?? null))
const sessions = computed(() => SESSIONS.slice(0, authKit.sessions))
const session = ref(0)
watch(sessions, (s) => (session.value = Math.min(session.value, Math.max(0, s.length - 1))))

const G = computed(() => {
  const { w, h } = out.value
  return { x: columnX(w), clock: clockPx(h), top: Math.round(h * (small.value ? 0.12 : 0.19)) }
})
const anchor = computed(() => {
  const g = G.value
  if (side.value === "left") return { left: `${g.x}px`, alignItems: "flex-start" }
  if (side.value === "right") return { right: `${g.x}px`, alignItems: "flex-end" }
  return { left: "0", right: "0", alignItems: "center" }
})
const align = computed(() => (side.value === "left" ? "left" : side.value === "right" ? "right" : "center"))
const powerAt = computed(() => (side.value === "right" ? { left: `${a.value.px(POWER_INSET)}px` } : { right: `${a.value.px(POWER_INSET)}px` }))

const clockBox = ref({ w: 0, h: 0 })
const glow = computed(() => {
  const g = G.value
  const { w, h } = clockBox.value
  if (!w) return null
  const top = g.top + (side.value === "center" ? a.value.px(36) : a.value.px(18))
  const cx = side.value === "left" ? g.x + w / 2 : side.value === "right" ? out.value.w - g.x - w / 2 : out.value.w / 2
  return { x: cx, y: top + h * 0.4, r: w * 0.9 }
})
const root = ref<HTMLElement | null>(null)
const backdrop = ref<InstanceType<typeof AuthBackdrop> | null>(null)
const column = computed(() => {
  const g = G.value
  const wCol = Math.max(a.value.px(FIELD_WIDTH), clockBox.value.w || g.clock * 2.4) + 48
  const top = g.top - 24
  const bottom = Math.min(out.value.h, top + out.value.h * 0.8)
  const left = side.value === "left" ? g.x - 24 : side.value === "right" ? out.value.w - g.x - wCol + 24 : (out.value.w - wCol) / 2
  return { x: left, y: top, w: wCol, h: bottom - top }
})
const { scrim, measure } = useBackdrop({
  a,
  picture: () => backdrop.value?.picture,
  side: () => side.value,
  column: () => column.value,
  glow: () => glow.value,
  root,
  view: () => "greeter",
})

const demo = useAuthDemo(authKit)
onBeforeUnmount(demo.dispose)
const chain = useFocusChain(root, { typeIntoField: (n) => demo.type(n), canType: () => selected.value !== null })
const now = computed(() => (authKit.time ? new Date(authKit.time) : null))
// A typed name (or Other…) is not a known account yet: its failure says
// "username and password", and a lockout shows scoot's uniform line, never
// PAM's text (which would confirm the account exists). A picked user's
// lockout may show PAM's text verbatim.
const typedName = computed(() => users.value.length > 1 && (!authKit.userList || selected.value === ""))
const failText = computed(() => {
  if (authKit.state === "failed" && typedName.value) return "That username and password didn't match. Try again."
  if (authKit.state === "lockout" && typedName.value) return null
  return authKit.message
})
const rows = computed(() => (small.value ? 4 : 5))
const armed = computed({
  get: () => (authKit.armed === "none" ? null : authKit.armed),
  set: (v: "restart" | "shutdown" | null) => (authKit.armed = v ?? "none"),
})
const lastAction = ref<string | null>(null)
function onPower(k: PowerAction) {
  lastAction.value = k === "suspend" ? "Suspending… (the demo does nothing)" : k === "restart" ? "Restarting… (the demo does nothing)" : "Shutting down… (the demo does nothing)"
  setTimeout(() => (lastAction.value = null), 2400)
}
function pickUser(u: string) {
  if (u === selected.value) return
  selected.value = u
  demo.clear()
}
function backToUsers() {
  root.value?.querySelector<HTMLElement>("[role=listbox][aria-label=Users], input[aria-label=Username]")?.focus()
}
defineExpose({ measure })
</script>

<template>
  <div ref="root" class="screen" @keydown="chain.onKeydown">
    <AuthBackdrop ref="backdrop" :side="side" :scrim="scrim" :glow="glow" />
    <div class="col" :style="{ ...anchor, top: `${G.top}px` }">
      <Clock :size="G.clock" :layout="side === 'center' ? 'above' : 'kicker'" :align="align" :hour12="authKit.hour12" :now="now" @box="(b) => (clockBox = b)" />
      <div class="users" :style="{ marginTop: `${a.px(small ? 32 : 48)}px` }">
        <div v-if="users.length === 1" class="who" :style="{ gap: `${a.px(12)}px` }">
          <Avatar :user="users[0]!" :size="40" />
          <span class="name" :style="{ fontSize: `${a.px(20)}px`, color: a.fg }" data-ink :data-ink-color="a.fg">{{ users[0]!.name }}</span>
        </div>
        <UserPicker v-else-if="authKit.userList" :users="users" :selected="selected" mode="list" :rows="rows" @select="pickUser" @choose="(u) => (pickUser(u), chain.focusField())" />
        <UserPicker v-else :users="users" :selected="null" mode="typed" :typed="typed" @update:typed="(v) => (typed = v)" @choose="chain.focusField()" />
      </div>
      <div class="field" :style="{ marginTop: `${a.px(users.length === 1 ? 16 : 20)}px` }">
        <PasswordField
          :state="authKit.state"
          :chars="authKit.chars"
          :message="failText"
          :caps="authKit.caps"
          :layout="authKit.layout"
          layout-name="English (US)"
          layout-switch="Alt+Shift"
          :paste-allowed="false"
          :lockout-seconds="authKit.lockoutSeconds"
          :focused="authKit.focused"
          :compact="small"
          busy-text="Signing in…"
          :message-bound="BOUNDS.greeterMessage"
          @type="demo.type"
          @erase="demo.erase"
          @clear="demo.clear"
          @submit="demo.submit"
          @back="backToUsers"
          @expired="demo.lockoutOver"
          @caps="(on) => (authKit.caps = on)"
          @focus="authKit.focused = true"
          @blur="authKit.focused = false"
        >
          <template #below>
            <SessionPicker :sessions="sessions" :current="session" :open="authKit.sessionOpen" :up="false" @update:current="(i) => (session = i)" @update:open="(o) => (authKit.sessionOpen = o)" />
          </template>
        </PasswordField>
      </div>
    </div>
    <div class="power-slot" :style="{ ...powerAt, bottom: `${a.px(POWER_INSET)}px` }">
      <PowerActions v-model:armed="armed" :refused="lastAction" @action="onPower" />
    </div>
    <div v-if="state.badges" class="tag" :style="{ color: a.fg, [side === 'right' ? 'left' : 'right']: '20px' }">Auth kit · greeter preview, direction {{ side === "center" ? "B" : "C" }}</div>
  </div>
</template>

<style scoped>
.screen {
  position: absolute;
  inset: 0;
  overflow: hidden;
}
.col {
  position: absolute;
  display: flex;
  flex-direction: column;
}
.who {
  display: flex;
  align-items: center;
}
.name {
  font-weight: 500;
  letter-spacing: -0.01em;
  white-space: nowrap;
}
.power-slot {
  position: absolute;
}
.tag {
  position: absolute;
  top: 16px;
  font: 500 12px/1 var(--font-ui);
  opacity: 0.55;
  letter-spacing: 0.02em;
}
</style>
