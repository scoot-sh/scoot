<script setup lang="ts">
// scootlock, scoot's own lock screen: the Nix desktop profile's default
// locker, drawn in both modes. The subject-aware text side and the card
// and column directions are lab-only (gap:lock-directions; see
// lockChoice); a photo taking the left is gap:lock-subject-side. The spec is
// https://linear.app/yackey-labs/document/scootlock-visual-spec-558ee2f78234; the brief behind it is
// https://linear.app/yackey-labs/document/lock-screen-and-greeter-ux-brief-for-the-scootui-input-components-d8bf3b337bdf.
//
// One persistent backdrop per output, baked once: scootbg's blurred picture
// scaled up, the look's background as the auth kit's scrim (a horizontal
// gradient in the editorial direction, flat in the others, its text side
// raised by the solver in 13/255 steps until every ink of the text column,
// the full-foreground kicker included, reaches its ratio over the actual
// pixels at the scrim's own alpha there), and the auth kit's bloom of the
// accent behind the clock. Over it: the date, the clock, and on the output
// with input the avatar, name, and the auth kit's password field with its
// message row (PasswordField, as scootlock paints scootui's). Every other
// output shows the date and clock only. Nothing from the session is drawn.
//
// scootgreet's login screen is this screen asking for one thing at a time,
// so Greeter.vue draws it here in scoot-native mode, through `login`.
import { computed, ref, watch } from "vue"
import { OUTPUTS, state } from "../../state"
import { rgba } from "../../tokens/color"
import { FROSTED } from "../../tokens/surface"
import { LADDER } from "../../tokens/notify"
import { shadowCss, useTheme } from "../theme"
import { injectWallpaper } from "../wallpaper"
import PasswordField from "../auth/PasswordField.vue"
import Avatar from "../auth/Avatar.vue"
import { SAMPLE_PICTURE } from "../auth/screen"
import type { AuthUser } from "../auth/types"
import { boundText, BOUNDS, labelAbove } from "../auth/text"
import AuthGround from "../auth/AuthGround.vue"
import { provideAuthTheme, provideFullInk } from "../auth/theme"
import { compact as isCompact, HINT, LABEL_GAP, LABEL_LINE, lockoutText, POWER_INSET, POWER_REFUSED_WIDTH, REFUSED_PLATE } from "../../tokens/auth"
import { canvasMeasure, cssUrl, sampleRect } from "./sample"
import { glowAlpha, glowCss, type ScrimAlphas } from "../auth/backdrop"
import type { LoginScreen } from "../greet/login"
import {
  LOCK,
  clockText,
  estimate,
  fitLine,
  grounds,
  hintFails,
  litBy,
  messageRows,
  type Rect,
  lockChoice,
  lockLayout,
  lockSubject,
  scrimPair,
  scrimStops,
  solveScrim,
  solverInks,
  type Composition,
} from "./layout"

const props = defineProps<{ login?: LoginScreen }>()
const t = useTheme()
// What is shown: the lock mock's state, or the login screen's.
const m = computed(() => props.login ?? state.lock)
// The kit's field reads its colors and curve from the auth theme: the
// look's, at text scale 1 and without high contrast (scootlock has
// neither setting). A look with no motion (`[effects] motion` unset or
// "none") is reduced motion, as scootlock reads it from greet.toml, and so
// is scoot's `[accessibility] reduce-motion`, which it asks scoot for; the
// lab's switch and the page's prefers-reduced-motion add to it.
provideAuthTheme(() => ({ reducedMotion: t.value.r.effects.motion === "none" || t.value.desktop.accessibility.reduceMotion }))
const paint = injectWallpaper()
const out = computed(() => OUTPUTS[state.output])
const p = computed(() => t.value.r.palette)
const light = computed(() => t.value.r.polarity === "light")

// The subject's third: the look's [apps.scootlock] text-side, else the
// scene's composition (absent: right); a plain picture has none, and the
// text takes the left. A photo has none either, in the lab only: natively
// scootlock keeps the look's side under a photo (gap:lock-subject-side).
const subject = computed<Composition>(() =>
  lockSubject(
    t.value.look.apps?.scootlock?.["text-side"],
    paint.value.scene ?? t.value.look.lab?.["wallpaper-scene"] ?? null,
    !!state.photo,
    t.value.fx("lock-subject-side"),
  ),
)
const choice = computed(() =>
  lockChoice(m.value.variant, out.value.w, out.value.h, subject.value, {
    directions: !props.login && t.value.fx("lock-directions"),
  }),
)
const composition = computed<Composition>(() => choice.value.composition)
const variant = computed(() => choice.value.variant)
const time = computed(() => clockText(state.clock ?? new Date().toLocaleTimeString("en-US", { hour: "numeric", minute: "2-digit" })))
const date = computed(() =>
  state.clock ? "Tuesday, December 1" : new Date().toLocaleDateString("en-US", { weekday: "long", month: "long", day: "numeric" }),
)
// On an output under 720 px tall the date joins the clock's line, short.
const shortDate = computed(() => "\u00b7 " + (state.clock ? "Tue, Dec 1" : new Date().toLocaleDateString("en-US", { weekday: "short", month: "short", day: "numeric" })))
// A prompt with a label above its field, on the login screen only: the
// avatar and the name move up to leave it room (layout.rs LABEL_RISE).
const labelled = computed(() => !!props.login && props.login.state !== "lockout" && labelAbove(props.login.prompt) !== null)
const rise = computed(() => (labelled.value ? LOCK.labelRise : 0))
const labelRoom = computed(() => (labelled.value ? LABEL_LINE + LABEL_GAP : 0))
const L = computed(() =>
  lockLayout(variant.value, out.value.w, out.value.h, { output: m.value.output, composition: composition.value, radius: t.value.r.radius, time: time.value, shortDate: shortDate.value }),
)

// The field: the kit's PasswordField with the mock's state. A lockout that
// has run out (lockoutSeconds 0, or its countdown reaching 0) rests the
// field and says "You can try again now." until the state changes, as
// scootlock does until the next key. Dots show while typing and while a
// check runs (the field holds the entry until the answer).
const over = ref(false)
watch(
  () => [m.value.state, m.value.lockoutSeconds],
  () => (over.value = false),
)
const ended = computed(() => m.value.state === "lockout" && (m.value.lockoutSeconds === 0 || over.value))
const field = computed(() => {
  const l = m.value
  return {
    state: ended.value ? ("idle" as const) : l.state,
    chars: l.state === "typing" || l.state === "checking" ? l.chars : 0,
    message: ended.value ? lockoutText(0) : l.message,
    layout: l.layout ? l.layout.toUpperCase() : null,
    prompt: props.login?.prompt,
    echo: props.login?.echo ?? false,
    text: props.login?.text ?? "",
    hint: props.login ? undefined : "Type your password to unlock",
    busyText: props.login?.busyText ?? "Unlocking…",
    busy: l.checkingMs < LOCK.busy.delayMs ? ("waiting" as const) : l.checkingMs < LOCK.busy.stillMs ? ("spinning" as const) : ("stalled" as const),
  }
})

// The backdrop: scootbg's ≤320 px blurred picture, scaled up (lockblur.rs:
// sigma 3.1 % of the small image's width, about 3.1 % of the output's).
const blurPx = computed(() => Math.round(out.value.w * 0.031))
const backdrop = computed(() =>
  state.photo
    ? { backgroundImage: `url(${JSON.stringify(state.photo.url)})`, backgroundSize: "cover", backgroundPosition: "center", backgroundColor: t.value.r.wallpaper.fill }
    : paint.value.style,
)

// The scrim: the direction's profile, its text side raised by the solver
// over the picture's pixels under the text column (native: the same
// pixels), each judged at the profile's alpha at its own x.
const pair = computed(() => scrimPair(variant.value, light.value))
const atStart = ([text, subject]: [number, number]): ScrimAlphas => ({ text, subject })
const scrim = ref(atStart(pair.value))
const stopsOf = (s: ScrimAlphas, side: "left" | "right" | "center") => scrimStops(side, s.text, Math.min(s.subject, s.text), s.hold)
// The corner's part of the output: the inset, the refused line with its plate, and the buttons over it with their names.
const CORNER = { w: POWER_INSET + POWER_REFUSED_WIDTH + REFUSED_PLATE.x, h: 140, line: POWER_INSET + 24 }
provideFullInk(
  computed(() => !!scrim.value.full),
  computed(() => !!scrim.value.hint),
)
// What the login screen's corner stands on: its buttons and its list, and the line under them.
const corner = ref<{ under: [number, number, number][]; line: [number, number, number][] }>({ under: [], line: [] })
watch(
  [() => cssUrl(backdrop.value.backgroundImage), L, pair, p, variant],
  async ([url, lay, start, pal, v], _old, onCleanup) => {
    let live = true
    onCleanup(() => (live = false))
    scrim.value = atStart(start)
    corner.value = { under: [], line: [] }
    if (!url) return
    const pick = async (r: Rect | null) => (r ? litBy((await sampleRect(url, out.value.w, out.value.h, r)) ?? [], lay.glow, glowAlpha(!light.value), out.value.w, out.value.h) : [])
    // All the rows a message may take count, said or not: the scrim stays as it is when one comes.
    const [column, rows, hints] = await Promise.all([pick(lay.column), pick(messageRows(lay, 5)), pick(messageRows(lay, 3))])
    if (!live || !column.length) return
    const { x, w: wide } = lay.column
    const end = (lay.side === "right" ? out.value.w - x : x + wide) / out.value.w
    const solved = solveScrim(pal.background, pal.foreground, lay.side, start, solverInks(v), [...column, ...rows], end, pal.accent)
    const stops = stopsOf(solved, lay.side)
    const accent = solved.full ? undefined : pal.accent
    scrim.value = { ...solved, hint: solved.full || hintFails(pal.foreground, HINT.alpha, grounds(pal.background, stops, hints, accent)) }
    if (!props.login) return
    const at = async (width: number, height: number) =>
      grounds(pal.background, stops, await pick({ x: lay.side === "right" ? 0 : out.value.w - width, y: out.value.h - height, w: width, h: height }), accent)
    const [under, line] = await Promise.all([at(CORNER.w, CORNER.h), at(CORNER.w, CORNER.line)])
    if (live) corner.value = { under, line }
  },
  { immediate: true },
)
const scrimStyle = computed(() => {
  const stops = stopsOf(scrim.value, L.value.side)
  return { background: `linear-gradient(90deg, ${stops.map((s) => `${rgba(p.value.background, s.a)} ${(s.at * 100).toFixed(1)}%`).join(", ")})` }
})
// The glow: the auth kit's bloom (its stops, 51/255 dark, 28/255 light), but none where the look has no contrast to spare.
const glowStyle = computed(() => (scrim.value.full ? {} : { background: glowCss(p.value.accent, L.value.glow, !light.value) }))

const clockWeight = computed(() => (light.value ? LOCK.clock.weightLight : LOCK.clock.weightDark))
// The time in the look's fonts.display family when it names one (falling
// back to the UI face, as scootlock does when it is not installed); else in
// the display optical size where the look's face has one: scootlock
// instances Inter's opsz axis natively; another family keeps its text face,
// as natively.
const clockFamily = computed(() => {
  const display = t.value.r.fonts.display
  if (display) return `${JSON.stringify(display)}, ${family.value}`
  return /^\s*["']?Inter["',\s]/.test(family.value) ? `"Inter Variable", ${family.value}` : family.value
})
// The colon: foreground at 70 %, raised so its centre sits on the digits' (no calt natively: placed by hand).
const clockParts = computed(() => {
  const i = time.value.indexOf(":")
  return i < 0 ? [time.value, "", ""] : [time.value.slice(0, i), ":", time.value.slice(i + 1)]
})
const kickerText = computed(() => date.value.toUpperCase())

// Drawn text is measured in its own face and size (natively Text::advance),
// then fitted: the name on one line, the message on two, ellipsized past.
const family = computed(() => t.value.vars["--font-ui"] ?? "sans-serif")
const user = computed(() => boundText(m.value.user, BOUNDS.name))
const nameText = computed(() => {
  const n = L.value.name
  return n ? fitLine(user.value, n.w, canvasMeasure(`${LOCK.name.weight} ${n.size}px ${family.value}`, estimate(n.size))) : ""
})
// Without an avatar the name starts at the column's edge (layout.rs without_avatar).
const nameX = computed(() => {
  const { name, avatar, variant: drawn } = L.value
  if (!name) return 0
  if (props.login?.known !== false || !avatar || drawn === "hero") return name.x
  return name.align === "right" ? avatar.x + avatar.w : avatar.x
})
// The avatar: the auth kit's (natively scootui's AvatarPainter): the
// user's AccountsService picture (the kit's sample picture here, with
// lab.setLock({ picture: true })), else the initials tile in the login's
// own color (scoot_look::avatar_color), with the contact shadow and the
// hairline.
const lockUser = computed<AuthUser>(() => ({ user: m.value.login, name: user.value, picture: m.value.picture ? SAMPLE_PICTURE : null }))

const panelStyle = computed(() => {
  const pn = L.value.panel
  if (!pn) return null
  const sh = shadowCss(t.value.r.effects.shadow, p.value.accent)
  const shadows = [`inset 0 0 0 1px ${rgba(p.value.foreground, LADDER.hairline / 255)}`]
  if (!light.value) shadows.push(`inset 0 1px 0 0 ${rgba("#ffffff", LADDER.highlight / 255)}`)
  if (sh !== "none") shadows.push(sh)
  return {
    left: pn.x + "px",
    top: pn.y + "px",
    width: pn.w + "px",
    height: pn.h + "px",
    borderRadius: pn.radius + "px",
    background: rgba(p.value.surface, FROSTED.tint / 255),
    boxShadow: shadows.join(", "),
  }
})
const at = (x: number, align: "center" | "left" | "right") =>
  align === "center" ? { left: x + "px", translate: "-50% 0", textAlign: "center" as const } : align === "left" ? { left: x + "px" } : { right: out.value.w - x + "px", textAlign: "right" as const }
</script>

<template>
  <div class="lockscreen" :class="variant" :data-surface="login ? 'greeter' : 'lock'" :data-lock-variant="variant" :data-lock-state="m.state" :data-lock-output="m.output">
    <div class="blur" :style="[backdrop, { filter: `blur(${blurPx}px)`, inset: -2 * blurPx + 'px' }]" />
    <div class="fill" :style="scrimStyle" />
    <div class="fill" :style="glowStyle" />
    <div v-if="panelStyle" class="panel" :style="panelStyle" data-lock="panel" />
    <div
      class="date"
      :class="L.date.kind"
      :style="{ ...at(L.date.x, L.date.align), top: L.date.y + 'px', fontSize: L.date.size + 'px', lineHeight: L.date.line + 'px', color: L.date.kind === 'kicker' ? rgba(p.foreground, LOCK.kicker.alpha) : p.foreground }"
      data-lock="date"
    >
      {{ L.date.kind === "kicker" ? kickerText : L.date.kind === "merged" ? shortDate : date }}
    </div>
    <div
      class="clock"
      :style="{ ...at(L.clock.x, L.clock.align), top: L.clock.y + 'px', fontSize: L.clock.size + 'px', lineHeight: L.clock.line + 'px', color: p.foreground, fontWeight: clockWeight, fontFamily: clockFamily }"
      data-lock="clock"
    >
      {{ clockParts[0] }}<span class="colon" :style="{ color: rgba(p.foreground, scrim.full ? 1 : LOCK.clock.colonAlpha) }">{{ clockParts[1] }}</span>{{ clockParts[2] }}
    </div>
    <div v-if="L.avatar && (login?.known ?? true) && !login?.listed" class="avatar-at" :style="{ left: L.avatar.x + 'px', top: L.avatar.y - rise + 'px' }" data-lock="avatar">
      <Avatar :user="lockUser" :size="L.avatar.w" />
    </div>
    <div v-if="L.name && !login?.listed" class="name" :style="{ ...at(nameX, L.name.align), top: L.name.y - rise + 'px', fontSize: L.name.size + 'px', lineHeight: L.name.line + 'px', color: p.foreground }" data-lock="name">
      {{ nameText }}
    </div>
    <!-- A picture of the field, driven by lab.setLock (as the old mock was): inert, so it takes no focus or keys. The kit's live field is the auth kit's lock preview. -->
    <div v-if="L.field" class="field" :style="{ left: L.field.x + 'px', top: L.field.y - labelRoom + 'px' }" data-lock="field" inert>
      <PasswordField
        :state="field.state"
        :chars="field.chars"
        :message="field.message"
        :caps="m.caps"
        :layout="field.layout"
        :paste-allowed="false"
        :lockout-seconds="m.lockoutSeconds"
        :focused="true"
        :compact="isCompact(out.h)"
        :busy="field.busy"
        :prompt="field.prompt"
        :echo="field.echo"
        :text="field.text"
        :hint="field.hint"
        :busy-text="field.busyText"
        @expired="over = true"
      />
    </div>
    <!-- The login screen's user row (Greeter.vue fills it), over the avatar's place: scootgreet's screen/pick/users_row.rs. -->
    <slot name="who" :avatar="L.avatar" :field="L.field" :side="L.side" :rise="rise" :label-room="labelRoom" />
    <!-- The login screen's power row (Greeter.vue fills it), in the corner away from the text: scootgreet's screen/power/row.rs. -->
    <AuthGround v-if="login" :under="corner.under" :line="corner.line"><slot name="power" :side="L.side" /></AuthGround>
  </div>
</template>

<style scoped>
.lockscreen {
  position: absolute;
  inset: 0;
  z-index: 60;
  overflow: hidden;
  font-family: var(--font-ui);
}
.blur,
.fill {
  position: absolute;
  inset: 0;
}
.panel {
  position: absolute;
  box-sizing: border-box;
}
.date {
  position: absolute;
  white-space: nowrap;
  font-weight: 500;
}
.date.kicker {
  font-weight: 600;
  letter-spacing: 0.08em;
}
.date.merged {
  font-weight: 500;
}
.clock {
  position: absolute;
  font-variant-numeric: tabular-nums;
  letter-spacing: -0.02em;
  white-space: nowrap;
}
.colon {
  position: relative;
  top: -0.05em;
  margin: 0 -0.04em;
}
/* Not `.avatar`: a scoped class would reach the kit Avatar's own root. */
.avatar-at {
  position: absolute;
  display: flex;
}
.name {
  position: absolute;
  font-weight: 500;
  white-space: nowrap;
}
.field {
  position: absolute;
}
</style>
