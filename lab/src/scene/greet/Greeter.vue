<script setup lang="ts">
// scootgreet's login screen (https://linear.app/yackey-labs/document/scootgreet-design-def78e92022a, ux-brief
// https://linear.app/yackey-labs/document/lock-screen-and-greeter-ux-brief-for-the-scootui-input-components-d8bf3b337bdf §2). It runs before any
// session, so Desktop.vue draws it over the look's wallpaper alone: no bar,
// no windows.
//
// In scoot-native mode it is what ships: the lock screen's card, drawn by
// LockScreen.vue from greet/login.ts, with the kit's user row over the
// avatar's place when people are listed, and the kit's power row in the
// corner away from the text, led by the session chip. The rest of this file
// is what does not ship yet (gap:greeter): the other directions.
//
// Four directions own the composition; the widgets inside are the auth
// kit's (src/scene/auth/: the clock, the password field and its message
// row, the user and session pickers, the power row), the ones the lock
// screen draws, under one auth theme; every state is greetView's
// (src/greet.ts):
//
// - editorial (C, the default): the text column in the third opposite the
//   wallpaper's subject, one left edge like a magazine cover: the date as a
//   kicker, the clock, the user, the field, the session chip and the message
//   row. A scrim baked over the wallpaper, strongest behind the text and
//   lightest over the subject, keeps the subject vivid. Power sits in the
//   subject's corner, far from the field. A centered or absent composition
//   falls back to the hero direction.
// - hero (B): centered, the clock first, the avatar and field under it.
// - card (A): the clock over a frosted card holding the user and field.
// - column: the form in a frosted 1/3 column at the left edge, where the
//   session's first column will open (an alternate of scoot's own).
//
// Native cost per element is in fidelity/gaps/greeter.ts: the scrim, glow
// and any blur are baked once per output size, everything is static between
// keystrokes, and the clock is the only idle wake (once a minute).
import { computed, ref } from "vue"
import { OUTPUTS, state } from "../../state"
import { armedOf, confirmOf, GREET_SAMPLE, greetNow, greetView, POWER_REFUSED } from "../../greet"
import { clockPx, editorialX, GREET, greetColors, greetGlow, SCRIM, sizeClass } from "../../tokens/greet"
import { columnWidth } from "../layout"
import { rgba } from "../../tokens/color"
import { cornerShape, shadowCss, useTheme } from "../theme"
import { greetDirection } from "./direction"
import Clock from "../auth/Clock.vue"
import PowerActions from "../auth/PowerActions.vue"
import SessionPicker from "../auth/SessionPicker.vue"
import UserPicker from "../auth/UserPicker.vue"
import type { AuthUser } from "../auth/types"
import { provideAuthTheme } from "../auth/theme"
import GreetForm from "./GreetForm.vue"
import LockScreen from "../lock/LockScreen.vue"
import { loginScreen } from "./login"

const t = useTheme()
// The kit's components read the look's colors from the auth theme, at text
// scale 1 and without high contrast, as on the lock mock.
provideAuthTheme(() => ({}))
const g = computed(() => state.greet)
const view = computed(() => greetView(g.value))
const shipped = computed(() => (t.value.fx("greeter") ? null : loginScreen(g.value)))
const p = computed(() => t.value.r.palette)
const c = computed(() => greetColors(p.value))
const dark = computed(() => t.value.r.polarity === "dark")
const out = computed(() => OUTPUTS[state.output])
const sz = computed(() => sizeClass(out.value.h))
const gap = computed(() => t.value.desktop.layout.gap)

// The editorial side and the direction actually drawn (editorial falls back to hero where it has no side); the badges read the same.
const direction = computed(() => greetDirection(g.value.variant, t.value.look, !!state.photo, out.value.w, out.value.h))
const side = computed(() => direction.value.side)
const drawn = computed(() => direction.value.drawn)

// The clock: the kit's, at the lab's fixed sample time on Tuesday,
// December 1 (12 h, no am/pm in the hero: brief §1.2), so captures are
// reproducible; the live minute when the lab's clock is live.
const now = computed(() => greetNow(state.clock))
const cpx = computed(() => clockPx(out.value.h))
// The clock's measured width (the kit's Clock reports it), for the glow.
const clockBox = ref({ w: 0, h: 0 })
const clockW = computed(() => clockBox.value.w || cpx.value * 2.4)
const clockAlign = computed(() => (drawn.value === "editorial" && side.value === "right" ? "right" : drawn.value === "hero" || drawn.value === "card" ? "center" : "left"))
// The refusal under the row, as scootgreet says it (screen/power.rs `refusal`).
const refusedLine = computed(() => (g.value.refused ? POWER_REFUSED[g.value.refused] : null))
// The native user row and session chip (crates/scootgreet/src/screen/pick/):
// the kit's, live, writing back to the greeter's state.
const users: AuthUser[] = GREET_SAMPLE.users.map((u) => ({ user: u.name, name: u.full }))
const sessions: string[] = [...GREET_SAMPLE.sessions]
const menuOpen = ref(false)
const armed = computed({
  get: () => armedOf(g.value.confirm),
  set: (v) => (state.greet.confirm = confirmOf(v)),
})

const scrim = computed(() => (dark.value ? SCRIM.dark : SCRIM.light))
const backdrop = computed(() => {
  const k = c.value.scrim
  const s = scrim.value
  // The kit's bloom: GLOW_DARK / GLOW_LIGHT, GLOW_RADIUS_PCT of the clock's width.
  const bloom = greetGlow(dark.value, clockW.value)
  const glow = rgba(p.value.accent, bloom.alpha / 255)
  const r = bloom.radius
  if (drawn.value === "editorial") {
    const x = editorialX(out.value.w)
    const toward = side.value === "left" ? "90deg" : "270deg"
    const cx = side.value === "left" ? x + clockW.value / 2 : out.value.w - x - clockW.value / 2
    return {
      background: `radial-gradient(${r}px ${Math.round(r * 0.62)}px at ${Math.round(cx)}px var(--g-clock-y), ${glow}, transparent 70%), linear-gradient(${toward}, ${rgba(k, s.text)} 0%, ${rgba(k, s.text)} 34%, ${rgba(k, s.subject)} 68%, ${rgba(k, s.subject)} 100%)`,
    }
  }
  if (drawn.value === "hero")
    return { background: `radial-gradient(${r}px ${Math.round(r * 0.62)}px at 50% var(--g-clock-y), ${glow}, transparent 70%), ${rgba(k, s.flat)}` }
  return { background: rgba(k, s.panel) }
})

// What the directions' own frame draws with (the scrim, the panels of the
// card and column alternates); the widgets take theirs from the auth theme.
const vars = computed(() => {
  const k = c.value
  return {
    color: k.fg,
    "--g-hairline": rgba(k.fg, 26 / 255),
    "--g-panel-a": rgba(k.panel, k.panelAlpha),
    "--g-blur": "30px",
    "--g-radius": Math.max(t.value.r.radius, 12) + "px",
    "--g-shadow": shadowCss(t.value.r.effects.shadow),
    // A lit top edge on dark looks only (white at the ladder's highlight step, 15/255).
    "--g-lit": dark.value ? "inset 0 1px 0 rgb(255 255 255 / 0.06)" : "inset 0 0 0 0 transparent",
    "--g-field-w": GREET.field.width[sz.value] + "px",
    "--g-clock-y": drawn.value === "hero" ? `${Math.round(out.value.h * 0.24 + cpx.value * 0.7)}px` : "var(--g-clock-y-ed)",
    "--g-x": editorialX(out.value.w) + "px",
    fontFamily: "var(--font-ui)",
    // gap:continuous-corners for the card and column panels (corner-shape does not inherit).
    "--g-corner-shape": cornerShape(t.value).cornerShape ?? "round",
  }
})
// The editorial stack is centered vertically; its clock sits about here.
const clockYEditorial = computed(() => Math.round(out.value.h * (g.value.users === "list" ? 0.27 : 0.34)))
const columnW = computed(() => columnWidth(out.value.w - 2 * gap.value, gap.value, GREET.column.proportion))
</script>

<template>
  <LockScreen v-if="shipped" :login="shipped" role="region" aria-label="Login" :data-greet-scenario="g.scenario">
    <!-- Natively too: the row starts at the avatar's place with the text on the left, at the field's left edge otherwise, so the menu lines up with the field (crates/scootgreet/src/screen/pick/users_row.rs). -->
    <template #who="{ avatar, field, side: textSide, rise }">
      <div v-if="shipped.listed && avatar && field" class="who-slot" :style="{ left: (textSide === 'left' ? avatar.x : field.x) + 'px', top: avatar.y - rise + 'px' }" data-greet-users>
        <UserPicker
          :users="users"
          :selected="g.user"
          mode="menu"
          :open="menuOpen"
          :rows="sz === 1 ? 4 : 5"
          @update:open="(o: boolean) => (menuOpen = o)"
          @select="(u: string) => (state.greet.user = u)"
          @choose="(u: string) => (state.greet.user = u)"
        />
      </div>
    </template>
    <!-- Natively too: the row bottom-right, bottom-left when the text takes the right, the session chip leading it with its popup above, lined up with the chip's edge away from the screen's (crates/scootgreet/src/screen/power/row.rs). -->
    <template #power="{ side: textSide }">
      <div class="power-slot" :class="textSide === 'right' ? 'at-left' : 'at-right'" data-greet-power>
        <PowerActions v-model:armed="armed" :refused="refusedLine">
          <template v-if="view.sessionChip" #lead>
            <SessionPicker
              :sessions="sessions"
              :current="g.session"
              :open="g.sessionOpen"
              up
              size="control"
              :align="textSide === 'right' ? 'left' : 'right'"
              data-greet-session
              @update:current="(i: number) => (state.greet.session = i)"
              @update:open="(o: boolean) => (state.greet.sessionOpen = o)"
            />
          </template>
        </PowerActions>
      </div>
    </template>
  </LockScreen>
  <div
    v-else
    class="greeter"
    :class="[drawn, 'side-' + side, { small: sz === 1 }]"
    :style="{ ...vars, '--g-clock-y-ed': clockYEditorial + 'px' }"
    data-surface="greeter"
    :data-greet-variant="g.variant"
    :data-greet-drawn="drawn"
    :data-greet-scenario="g.scenario"
    role="region"
    aria-label="Login"
  >
    <div class="scrim" :style="backdrop" />

    <!-- Editorial (C) -->
    <section v-if="drawn === 'editorial'" class="ed" :class="side">
      <Clock :size="cpx" layout="kicker" :align="clockAlign" hour12 :now="now" @box="(b) => (clockBox = b)" />
      <div class="ed-form">
        <GreetForm :view="view" who="rows" :compact="sz === 1" />
      </div>
    </section>

    <!-- Hero clock (B) -->
    <section v-else-if="drawn === 'hero'" class="hero">
      <Clock :size="cpx" layout="above" align="center" hour12 :now="now" @box="(b) => (clockBox = b)" />
      <div class="hero-form">
        <GreetForm :view="view" who="stack" align="center" session-up :compact="sz === 1" />
      </div>
    </section>

    <!-- Calm card (A) -->
    <section v-else-if="drawn === 'card'" class="cardwrap">
      <Clock :size="cpx" layout="below" align="center" hour12 :now="now" @box="(b) => (clockBox = b)" />
      <div class="panel calm" :style="{ width: GREET.card.width + 'px' }">
        <GreetForm :view="view" who="stack" align="center" :compact="sz === 1" />
      </div>
    </section>

    <!-- First column -->
    <section v-else class="panel colpanel" :style="{ left: gap + 'px', top: gap + 'px', bottom: gap + 'px', width: columnW + 'px' }">
      <Clock :size="cpx" layout="kicker" align="left" hour12 :now="now" @box="(b) => (clockBox = b)" />
      <div class="col-form">
        <GreetForm :view="view" who="rows" session-up :compact="sz === 1" />
      </div>
    </section>

    <!-- Suspend, Restart and Shut down: the kit's power row with its inline confirm (Cancel focused, 10 s revert). -->
    <div class="power-slot" :class="drawn === 'editorial' && side === 'right' ? 'at-left' : 'at-right'" data-greet-power>
      <PowerActions v-model:armed="armed" :refused="refusedLine" />
    </div>
  </div>
</template>

<style scoped>
.greeter {
  position: absolute;
  inset: 0;
  z-index: 70;
  isolation: isolate;
}
.scrim {
  position: absolute;
  inset: 0;
}
/* Editorial */
.ed {
  position: absolute;
  top: 0;
  bottom: 0;
  display: flex;
  flex-direction: column;
  justify-content: center;
  padding-bottom: 2%;
}
.ed.left {
  left: var(--g-x);
}
.ed.right {
  right: var(--g-x);
}
.ed-form {
  margin-top: 44px;
}
.small .ed-form {
  margin-top: 28px;
}

/* Hero */
.hero {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  padding-top: 18vh;
}
.hero-form {
  position: absolute;
  left: 50%;
  top: 58%;
  translate: -50% 0;
}

/* Card */
.cardwrap {
  position: absolute;
  inset: 0;
  display: flex;
  flex-direction: column;
  align-items: center;
  padding-top: 12%;
}
.cardwrap .panel {
  margin-top: 36px;
}
.panel {
  box-sizing: border-box;
  background: var(--g-panel-a);
  backdrop-filter: blur(var(--g-blur)) saturate(1.1);
  -webkit-backdrop-filter: blur(var(--g-blur)) saturate(1.1);
  border-radius: var(--g-radius);
  corner-shape: var(--g-corner-shape);
  box-shadow:
    var(--g-lit),
    inset 0 0 0 1px var(--g-hairline),
    var(--g-shadow);
}
.calm {
  padding: 32px 40px 24px;
  display: flex;
  justify-content: center;
}

/* Column */
.colpanel {
  position: absolute;
  display: flex;
  flex-direction: column;
  padding: 0 40px;
  justify-content: center;
}
.col-form {
  margin-top: 40px;
}

/* Not "users": the kit's picker styles that name on its own root. */
.who-slot {
  position: absolute;
  z-index: 1;
}
/* Not "power": the kit's row styles that name on its own root. */
.power-slot {
  position: absolute;
  bottom: 24px;
}
.power-slot.at-right {
  right: 24px;
}
.power-slot.at-left {
  left: 24px;
}
</style>
