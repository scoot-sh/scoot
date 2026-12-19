<script setup lang="ts">
// The auth kit's component sheet: every component in every state, over the
// look's blurred wallpaper and scrim, with the contrast of each text
// measured against the pixels composited behind it. Laid out on a
// 2240x1260 canvas, scaled to fit the output.
import { computed, onBeforeUnmount, ref } from "vue"
import { OUTPUTS, state } from "../../state"
import { formatRatio } from "../../tokens/contrast"
import { AVATAR, AVATAR_SMALL } from "../../tokens/auth"
import AuthBackdrop from "./AuthBackdrop.vue"
import Avatar from "./Avatar.vue"
import Button from "./Button.vue"
import Clock from "./Clock.vue"
import IconButton from "./IconButton.vue"
import MessageLine from "./MessageLine.vue"
import PasswordField from "./PasswordField.vue"
import PowerActions from "./PowerActions.vue"
import SessionPicker from "./SessionPicker.vue"
import UserPicker from "./UserPicker.vue"
import { useFocusChain } from "./chain"
import { useAuthDemo } from "./demo"
import { reactive } from "vue"
import { LOCK_USER, SAMPLE_PICTURE, sampleUsers, SESSIONS } from "./screen"
import { useAuthTheme } from "./theme"
import { authReport, useBackdrop } from "./useBackdrop"
import type { ButtonState, PowerAction } from "./types"
import type { AuthKitState } from "./kit"

const a = useAuthTheme()
const out = computed(() => OUTPUTS[state.output])
// The sheet is laid out on a 2240x1260 canvas and scaled to the output.
const SHEET = { w: 2240, h: 1260 }
const zoom = computed(() => Math.min(out.value.w / SHEET.w, out.value.h / SHEET.h))
const root = ref<HTMLElement | null>(null)
const backdrop = ref<InstanceType<typeof AuthBackdrop> | null>(null)
const { scrim, measure } = useBackdrop({
  a,
  picture: () => backdrop.value?.picture,
  side: () => "center",
  column: () => ({ x: 40, y: 40, w: out.value.w - 80, h: out.value.h - 80 }),
  glow: () => null,
  root,
  view: () => "sheet",
})
defineExpose({ measure })

const now = new Date("2026-12-01T14:07")
const STATES: ButtonState[] = ["rest", "hover", "pressed", "focus", "disabled", "busy"]
const KINDS = ["primary", "quiet", "danger"] as const
const few = sampleUsers("few")
const many = sampleUsers("many")
// Look-alikes (scootui's picker_previews.rs draws the same list): a name that
// reads as another user's login, and a login with a zero width space in it.
const lookalikes = [
  { user: "admin", name: "Administrator" },
  { user: "mallory", name: "admin" },
  { user: "ad\u200bmin", name: "Admin" },
]
const lookalikesOpen = ref(false)
// Long look-alikes (picker_previews.rs's long_lookalikes): three service
// accounts under one name, two differing only in their last digit and one
// only by a zero width space, all too wide for the row: each line is cut
// around where it differs.
const longLookalikes = [
  { user: "build-runner.integration-pipeline.worker-0001", name: "Build runner" },
  { user: "build-runner.integration-pipeline.worker-0002", name: "Build runner" },
  { user: "build-runner.integration-pipeline.worker-0001\u200b", name: "Build runner" },
]
const longLookalikesOpen = ref(false)

// The live focus chain: its own little screen state and stand-in PAM.
const chainKit = reactive<AuthKitState>({
  view: "sheet",
  state: "idle",
  chars: 0,
  caps: false,
  layout: "EN",
  message: null,
  lockoutSeconds: 30,
  focused: false,
  users: "few",
  picker: "menu",
  userMenuOpen: false,
  sessions: 3,
  sessionOpen: false,
  armed: "none",
  hour12: false,
  highContrast: false,
  textScale: 1,
  time: null,
})
const chainRoot = ref<HTMLElement | null>(null)
const demo = useAuthDemo(chainKit)
onBeforeUnmount(demo.dispose)
const chain = useFocusChain(chainRoot, { typeIntoField: (n) => demo.type(n) })
const chainSession = ref(0)
const chainArmed = computed({
  get: () => (chainKit.armed === "none" ? null : chainKit.armed),
  set: (v: PowerAction | null) => (chainKit.armed = v ?? "none"),
})
const label = computed(() => ({ color: a.value.fg, opacity: a.value.hc ? 1 : 0.9 }))
const head = computed(() => ({ color: a.value.fg }))
const lowest = computed(() => [...authReport.inks].sort((x, y) => x.ratio / x.need - y.ratio / y.need).slice(0, 4))
const failing = computed(() => authReport.inks.filter((i) => i.ratio < i.need).length)
</script>

<template>
  <div ref="root" class="sheet-screen">
    <AuthBackdrop ref="backdrop" side="center" :scrim="scrim" :glow="null" />
    <div class="sheet" :style="{ zoom, width: `${SHEET.w}px`, height: `${SHEET.h}px`, marginTop: `${(out.h / zoom - SHEET.h) / 2}px` }">
      <header class="top">
        <h1 :style="head" data-ink :data-ink-color="a.fg" data-ink-large>Auth kit</h1>
        <p :style="label" data-ink :data-ink-color="a.fg" :data-ink-alpha="label.opacity">
          The lock screen's and greeter's input components, from the look's tokens. Lab-only unless noted: the password field, its Caps Lock indicator and layout chip are native (scootui's FieldPainter), and so are the buttons, the clock and the message line; the rest are gap:auth-*.
        </p>
      </header>

      <section class="c c1">
        <h2 :style="head" data-ink :data-ink-color="a.fg">Password field</h2>
        <div class="item">
          <span class="lbl" :style="label" data-ink :data-ink-color="a.fg" :data-ink-alpha="label.opacity">idle · focused, at rest</span>
          <PasswordField state="idle" :chars="0" :caps="false" :layout="null" :paste-allowed="false" :focused="true" hint="Type your password to unlock" />
        </div>
        <div class="item">
          <span class="lbl" :style="label" data-ink :data-ink-color="a.fg" :data-ink-alpha="label.opacity">typing</span>
          <PasswordField state="typing" :chars="9" :caps="false" :layout="null" :paste-allowed="false" :focused="true" />
        </div>
        <div class="item">
          <span class="lbl" :style="label" data-ink :data-ink-color="a.fg" :data-ink-alpha="label.opacity">typing · Caps Lock · two layouts</span>
          <PasswordField state="typing" :chars="6" :caps="true" layout="EN" layout-name="English (US)" :paste-allowed="false" :focused="true" />
        </div>
        <div class="item">
          <span class="lbl" :style="label" data-ink :data-ink-color="a.fg" :data-ink-alpha="label.opacity">checking · after 300 ms</span>
          <PasswordField state="checking" :chars="9" :caps="false" :layout="null" :paste-allowed="false" :focused="true" busy="spinning" />
        </div>
        <div class="item">
          <span class="lbl" :style="label" data-ink :data-ink-color="a.fg" :data-ink-alpha="label.opacity">failed · shakes 360 ms, then holds</span>
          <PasswordField state="failed" :chars="0" :caps="false" :layout="null" :paste-allowed="false" :focused="true" />
        </div>
      </section>

      <section class="c c2">
        <h2 :style="head" data-ink :data-ink-color="a.fg">Prompts and holds</h2>
        <div class="item">
          <span class="lbl" :style="label" data-ink :data-ink-color="a.fg" :data-ink-alpha="label.opacity">lockout · typed username: scoot's uniform line</span>
          <PasswordField state="lockout" :chars="0" :caps="false" :layout="null" :paste-allowed="false" :focused="false" :lockout-seconds="600" />
        </div>
        <div class="item">
          <span class="lbl" :style="label" data-ink :data-ink-color="a.fg" :data-ink-alpha="label.opacity">lockout · known account: PAM's text, verbatim</span>
          <PasswordField state="lockout" :chars="0" :caps="false" :layout="null" :paste-allowed="false" :focused="false" :lockout-seconds="600" message="Account temporarily locked due to 3 failed logins (10 minutes left to unlock)" />
        </div>
        <div class="item">
          <span class="lbl" :style="label" data-ink :data-ink-color="a.fg" :data-ink-alpha="label.opacity">disabled</span>
          <PasswordField state="disabled" :chars="0" :caps="false" :layout="null" :paste-allowed="false" :focused="false" />
        </div>
        <div class="item">
          <span class="lbl" :style="label" data-ink :data-ink-color="a.fg" :data-ink-alpha="label.opacity">PAM visible prompt · one-time code, echoed</span>
          <PasswordField state="typing" :chars="4" echo text="4829" prompt="Verification code: " :caps="false" :layout="null" :paste-allowed="true" :focused="true" message="Enter the code from your authenticator app" />
        </div>
        <div class="item">
          <span class="lbl" :style="label" data-ink :data-ink-color="a.fg" :data-ink-alpha="label.opacity">expired password · PAM asks for a new one</span>
          <PasswordField state="typing" :chars="11" prompt="New password: " :caps="false" :layout="null" :paste-allowed="false" :focused="true" message="Your password has expired. Choose a new one." />
        </div>
        <h2 :style="head" data-ink :data-ink-color="a.fg">Focus chain · live</h2>
        <div ref="chainRoot" class="chain" @keydown="chain.onKeydown">
          <PasswordField
            :state="chainKit.state"
            :chars="chainKit.chars"
            :message="chainKit.message"
            :caps="chainKit.caps"
            :layout="chainKit.layout"
            layout-name="English (US)"
            :paste-allowed="false"
            :lockout-seconds="chainKit.lockoutSeconds"
            :focused="chainKit.focused"
            busy-text="Signing in…"
            prompt="Password: "
            @type="demo.type"
            @erase="demo.erase"
            @clear="demo.clear"
            @submit="demo.submit"
            @expired="demo.lockoutOver"
            @caps="(on) => (chainKit.caps = on)"
            @focus="chainKit.focused = true"
            @blur="chainKit.focused = false"
          >
            <template #below>
              <SessionPicker :sessions="SESSIONS.slice(0, 3)" :current="chainSession" :open="chainKit.sessionOpen" @update:current="(i) => (chainSession = i)" @update:open="(o) => (chainKit.sessionOpen = o)" />
            </template>
          </PasswordField>
          <div class="chain-power"><PowerActions v-model:armed="chainArmed" /></div>
        </div>
        <p class="hint" :style="label" data-ink :data-ink-color="a.fg" :data-ink-alpha="label.opacity">Click the field, then Tab / Shift+Tab, ↑↓ on the session, Enter, Esc. Eight characters unlock.</p>
      </section>

      <section class="c c3">
        <h2 :style="head" data-ink :data-ink-color="a.fg">Buttons</h2>
        <div class="btn-grid">
          <span v-for="k in KINDS" :key="k" class="lbl" :style="label" data-ink :data-ink-color="a.fg" :data-ink-alpha="label.opacity">{{ k }}</span>
          <template v-for="s in STATES" :key="s">
            <Button v-for="k in KINDS" :key="k + s" :kind="k" :label="s[0]!.toUpperCase() + s.slice(1)" :force="s" />
          </template>
        </div>
        <h2 :style="head" data-ink :data-ink-color="a.fg">Icon buttons</h2>
        <div class="ibtn-row">
          <div v-for="s in (['rest', 'hover', 'pressed', 'focus', 'disabled'] as ButtonState[])" :key="s" class="ibtn-cell">
            <span class="lbl" :style="label" data-ink :data-ink-color="a.fg" :data-ink-alpha="label.opacity">{{ s }}</span>
            <IconButton icon="shutdown" label="Shut down" :force="s" />
          </div>
        </div>
        <h2 :style="head" data-ink :data-ink-color="a.fg">Power · confirm armed</h2>
        <PowerActions armed="shutdown" force-focus="cancel" />
      </section>

      <section class="c c4">
        <h2 :style="head" data-ink :data-ink-color="a.fg">Avatars</h2>
        <div class="avatars">
          <Avatar :user="{ ...LOCK_USER, picture: SAMPLE_PICTURE }" :size="AVATAR" />
          <Avatar :user="LOCK_USER" :size="AVATAR" />
          <Avatar :user="few[1]!" :size="AVATAR_SMALL" />
          <Avatar :user="many[3]!" :size="AVATAR_SMALL" />
          <Avatar :user="many[4]!" :size="AVATAR_SMALL" />
          <Avatar :user="many[7]!" :size="AVATAR_SMALL" />
        </div>
        <h2 :style="head" data-ink :data-ink-color="a.fg">User picker</h2>
        <span class="lbl" :style="label" data-ink :data-ink-color="a.fg" :data-ink-alpha="label.opacity">default · a typed name, nobody listed</span>
        <UserPicker :users="[]" :selected="null" mode="typed" typed="" />
        <span class="lbl" :style="label" data-ink :data-ink-color="a.fg" :data-ink-alpha="label.opacity">opt-in list · avatar row (five or fewer) · focused</span>
        <UserPicker :users="many.slice(0, 4)" selected="ada" mode="avatars" :force-focus="true" />
        <span class="lbl" :style="label" data-ink :data-ink-color="a.fg" :data-ink-alpha="label.opacity">opt-in list · the chosen row opens a frosted list · scrolls past five</span>
        <div class="menu-demo"><UserPicker :users="many" selected="sam2" mode="menu" :open="true" :rows="4" /></div>
        <span class="lbl" :style="label" data-ink :data-ink-color="a.fg" :data-ink-alpha="label.opacity">look-alikes · the login shows, on the closed row too, invisibles revealed</span>
        <UserPicker v-model:open="lookalikesOpen" :users="lookalikes" :selected="lookalikes[2]!.user" mode="menu" />
        <span class="lbl" :style="label" data-ink :data-ink-color="a.fg" :data-ink-alpha="label.opacity">long look-alikes · a line too wide keeps where it differs</span>
        <UserPicker v-model:open="longLookalikesOpen" :users="longLookalikes" :selected="longLookalikes[2]!.user" mode="menu" />
      </section>

      <section class="c c5">
        <h2 :style="head" data-ink :data-ink-color="a.fg">Clock</h2>
        <div class="clocks">
          <Clock :size="96" layout="kicker" :now="now" />
          <div class="clock-row">
            <Clock :size="56" layout="below" :now="now" :hour12="true" />
            <Clock :size="40" layout="inline" :now="now" />
          </div>
        </div>
        <h2 :style="head" data-ink :data-ink-color="a.fg">Session picker</h2>
        <div class="sessions">
          <SessionPicker :sessions="SESSIONS.slice(0, 4)" :current="0" />
          <SessionPicker :sessions="SESSIONS.slice(0, 4)" :current="0" :force-focus="true" />
          <SessionPicker :sessions="[]" :current="0" />
        </div>
        <div class="session-open">
          <SessionPicker :sessions="SESSIONS.slice(0, 4)" :current="0" :open="true" />
        </div>
        <h2 :style="head" data-ink :data-ink-color="a.fg">Message line</h2>
        <div class="msgs">
          <MessageLine kind="info" text="Unlocking…" />
          <MessageLine kind="error" text="That password didn't work. Try again." />
          <MessageLine kind="lockout" :seconds="600" />
          <MessageLine kind="warning" text="Caps Lock is on" />
          <MessageLine kind="hint" text="Type your password to unlock" />
          <MessageLine kind="error" text="Account temporarily locked due to 3 failed logins (10 minutes left to unlock)&#8238; and a very long PAM message that goes on" />
        </div>
        <div class="contrast" :style="{ background: a.controlFill, boxShadow: `inset 0 0 0 1px ${a.hairline}`, color: a.fg }">
          <div><b>Contrast</b> · scrim α {{ authReport.scrim.text.toFixed(2) }}{{ authReport.sampled ? (authReport.reached ? ", solved" : ", at the cap") : ", not sampled" }}</div>
          <div>{{ authReport.inks.length }} texts measured over the pixels behind them: {{ failing ? `${failing} below their bar` : "all pass" }}</div>
          <div class="worst-list">Lowest: <span v-for="i in lowest" :key="i.label" class="worst">{{ i.label }} {{ formatRatio(i.ratio) }}</span></div>
        </div>
      </section>
    </div>
  </div>
</template>

<style scoped>
.sheet-screen {
  position: absolute;
  inset: 0;
  overflow: hidden;
}
.sheet {
  position: relative;
  display: grid;
  grid-template-columns: repeat(5, 380px);
  grid-template-rows: auto 1fr;
  column-gap: 48px;
  padding: 40px 0 0 64px;
  box-sizing: border-box;
}
.top {
  grid-column: 1 / -1;
  margin-bottom: 20px;
}
h1 {
  margin: 0;
  font-size: 28px;
  font-weight: 600;
  letter-spacing: -0.02em;
}
.top p {
  margin: 6px 0 0;
  font-size: 14px;
}
h2 {
  margin: 0 0 12px;
  font-size: 13px;
  font-weight: 600;
  letter-spacing: 0.08em;
  text-transform: uppercase;
}
h2:not(:first-child) {
  margin-top: 34px;
}
.c {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
}
.lbl {
  font-size: 12px;
  font-weight: 500;
  margin: 0 0 8px;
  display: block;
}
.item {
  margin-bottom: 22px;
}
.btn-grid {
  display: grid;
  grid-template-columns: repeat(3, 116px);
  gap: 12px 12px;
  justify-items: start;
}
.ibtn-row {
  display: flex;
  gap: 22px;
}
.ibtn-cell {
  display: flex;
  flex-direction: column;
  align-items: center;
  height: 96px;
}
.chain {
  display: flex;
  flex-direction: column;
  gap: 10px;
}
.chain-power {
  display: flex;
}
.hint {
  font-size: 12px;
  margin: 8px 0 0;
}
.avatars {
  display: flex;
  align-items: center;
  gap: 14px;
}
.c3 .lbl {
  margin-top: 4px;
}
.c4 :deep(.picker) {
  margin-bottom: 18px;
}
.menu-demo {
  height: 300px;
}
.clocks {
  display: flex;
  flex-direction: column;
  gap: 18px;
}
.clock-row {
  display: flex;
  align-items: flex-end;
  gap: 40px;
}
.sessions {
  display: flex;
  gap: 12px;
  align-items: center;
}
.session-open {
  margin-top: 12px;
  height: 168px;
}
.msgs {
  display: flex;
  flex-direction: column;
  gap: 4px;
  max-width: 400px;
}
.contrast {
  margin-top: 18px;
  padding: 10px 14px;
  border-radius: 12px;
  font-size: 12px;
  line-height: 1.6;
  max-width: 400px;
}
.worst {
  display: inline-block;
  margin-right: 10px;
  opacity: 0.8;
  font-variant-numeric: tabular-nums;
}
</style>
