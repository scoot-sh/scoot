<script setup lang="ts">
// The secure password field (brief §1.3-1.6): a 360x48 capsule (320x44 on a
// compact output) with its message row under it.
//
// - Rest (`idle`): present but quiet, the fill at 40 % of its alpha, no
//   ring, a hairline, the placeholder in `foreground` at 75 %, the caret
//   at its start when focused.
// - The first key (`typing`): the key lands before any motion; the fill
//   rises to full, the crisp focus ring takes the hairline's place and the
//   field lifts 4 px,
//   200 ms on the look's curve. Back to rest: 150 ms ease-out, no lift.
// - The mask is filled circles, 8 px on a 14 px step, left-aligned after
//   the field's lead (so a new dot damages its own 8x8 and nothing moves);
//   each new one scales in over 90 ms. Past the slot they scroll, the
//   oldest fading over 24 px. The caret is solid `accent`: never a blink.
// - `checking`: the ring turns `dim` at once (the press registered); at
//   300 ms the spinner replaces the slot and the busy text shows; at 10 s
//   the spinner stops and the text says "Still checking…".
// - `failed`: the ring turns `urgent`, the slot shows "!" in `urgent`, the
//   message is `foreground`, and the field shakes (360 ms, A 10, three
//   damped oscillations). Typing clears it (the caller's job).
// - `lockout` and `disabled`: quiet and out of the focus chain.
// - Caps Lock: ⇪ in the slot and "Caps Lock is on" in the row, only while
//   focused. The layout chip only for more than one layout.
// - Reduced motion: opacity and the ring only, 120 ms; no lift, no dot
//   scale, no shake, no spinner (the text still says it).
//
// The component never holds the secret: it reports keys (`type`, `erase`,
// `clear`, `submit`) and draws `chars` dots. Paste is refused unless the
// caller's policy allows it; then only its length is reported.
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue"
import {
  BUSY_DELAY_MS,
  BUSY_STOP_MS,
  CARET,
  DOT,
  DOT_FADE,
  DOT_MS,
  DOT_STEP,
  ECHO_SIZE,
  ECHO_SIZE_COMPACT,
  FIELD_HEIGHT,
  FIELD_HEIGHT_COMPACT,
  FIELD_WIDTH,
  FIELD_WIDTH_COMPACT,
  LABEL_GAP,
  LABEL_LINE,
  LABEL_SIZE,
  LABEL_WEIGHT,
  LAYOUT_HINT_MS,
  MESSAGE_GAP,
  MESSAGE_LINE,
  REST_MS,
  REVEAL_LIFT,
  REVEAL_MS,
  SHAKE,
  shakeOffset,
  SLOT_GLYPH,
} from "../../tokens/auth"
import AuthGlyph from "./AuthGlyph.vue"
import { boundText, labelAbove, promptLabel, type Bound } from "./text"
import CapsIndicator from "./CapsIndicator.vue"
import LayoutChip from "./LayoutChip.vue"
import MessageLine from "./MessageLine.vue"
import Spinner from "./Spinner.vue"
import { useAuthTheme } from "./theme"
import type { FieldState } from "./types"

const props = withDefaults(
  defineProps<{
    state: FieldState
    /** How many mask dots: the secret's length, never its content. */
    chars: number
    /** The caret's index in characters (Left, Home): `chars` (the end) when unset. */
    caret?: number
    /**
     * A PAM `visible` prompt (an OTP, a username): plain text, no mask.
     * `text` is what was typed (not secret then); `chars` still counts it.
     */
    echo?: boolean
    text?: string
    /** Untrusted (PAM's): one plain line, capped. Overrides the built-in failure and busy text. */
    message?: string | null
    caps: boolean
    /** The layout chip's code, or null when the keymap has one layout. */
    layout: string | null
    /** The layout's full name, for the chip's tooltip and the first-focus hint. */
    layoutName?: string
    /** The switching keys from the keymap's options ("Alt+Shift"), for the first-focus hint. */
    layoutSwitch?: string
    pasteAllowed: boolean
    lockoutSeconds?: number
    focused: boolean
    /** PAM's prompt (untrusted, capped); "Password: " shows "Password". Any prompt but that and "Username" also stays as a label above the field. */
    prompt?: string
    /** The busy line: "Unlocking…" on the lock, "Signing in…" on the greeter. */
    busyText?: string
    /** The line under a focused field at rest ("Type your password to unlock"). */
    hint?: string
    compact?: boolean
    /** Pin the busy phase for the component sheet; unset, it follows the timers. */
    busy?: "waiting" | "spinning" | "stalled"
    /** How the message row bounds untrusted text: the lock's two lines of 120 characters by default, BOUNDS.greeterMessage on the greeter. */
    messageBound?: Bound
    /** Pin a moment of the failure shake (0 to 1) for the component sheet. */
    shakeAt?: number
  }>(),
  {
    message: null,
    echo: false,
    text: "",
    layoutName: undefined,
    layoutSwitch: undefined,
    lockoutSeconds: 0,
    prompt: "Password: ",
    busyText: "Unlocking…",
    hint: undefined,
    compact: false,
    busy: undefined,
    shakeAt: undefined,
    messageBound: undefined,
  },
)
const emit = defineEmits<{
  type: [count: number]
  /** An echo prompt's typed text (a key or a paste), besides its count. */
  text: [s: string]
  erase: []
  clear: []
  submit: []
  /** Escape on an empty field (the greeter backs out to the user list). */
  back: []
  caps: [on: boolean]
  /** The lockout's countdown reached zero. */
  expired: []
  focus: []
  blur: []
}>()
const a = useAuthTheme()
const capsule = ref<HTMLElement | null>(null)
const shaker = ref<HTMLElement | null>(null)
defineExpose({ focus: () => capsule.value?.focus() })

const quiet = computed(() => props.state === "lockout" || props.state === "disabled")
// A locked-out or disabled field holds nothing: no dots, whatever `chars` says.
const n = computed(() => (quiet.value || !Number.isFinite(props.chars) ? 0 : Math.max(0, Math.floor(props.chars))))
const active = computed(() => !quiet.value && (props.state !== "idle" || n.value > 0))
const interactive = computed(() => !quiet.value)
const selected = ref(false)
watch(n, (v) => v === 0 && (selected.value = false))

// --- busy: the ring dims at once, the spinner after 300 ms, stops at 10 s ----
const phase = ref<"waiting" | "spinning" | "stalled">("waiting")
let busyTimers: ReturnType<typeof setTimeout>[] = []
function clearBusy() {
  busyTimers.forEach(clearTimeout)
  busyTimers = []
}
watch(
  () => props.state,
  (s) => {
    clearBusy()
    phase.value = "waiting"
    if (s !== "checking") return
    busyTimers.push(setTimeout(() => (phase.value = "spinning"), BUSY_DELAY_MS))
    busyTimers.push(setTimeout(() => (phase.value = "stalled"), BUSY_STOP_MS))
  },
  { immediate: true },
)
const busyPhase = computed(() => (props.state === "checking" ? (props.busy ?? phase.value) : null))

// --- the failure shake --------------------------------------------------------
let shaking: Animation | null = null
function shake() {
  shaking?.cancel()
  const el = shaker.value
  if (!el || a.value.reduced || typeof el.animate !== "function") return
  const frames: Keyframe[] = []
  for (let ms = 0; ms <= SHAKE.ms; ms += 10) frames.push({ transform: `translateX(${shakeOffset(ms).toFixed(2)}px)`, offset: ms / SHAKE.ms })
  shaking = el.animate(frames, { duration: SHAKE.ms, easing: "linear" })
}
watch(
  () => props.state,
  (s, prev) => s === "failed" && prev !== "failed" && nextTick(shake),
)
onBeforeUnmount(() => {
  clearBusy()
  shaking?.cancel()
  if (hintTimer) clearTimeout(hintTimer)
})
const pinnedShake = computed(() => (props.shakeAt === undefined ? null : `translateX(${shakeOffset(Math.max(0, Math.min(1, props.shakeAt)) * SHAKE.ms).toFixed(2)}px)`))

// --- the first-focus layout hint (once, 4 s) -----------------------------------
const layoutHint = ref(false)
let hintShown = false
let hintTimer: ReturnType<typeof setTimeout> | null = null
watch(
  () => props.focused && !!props.layout,
  (on) => {
    if (!on || hintShown || !props.layoutName) return
    hintShown = true
    layoutHint.value = true
    hintTimer = setTimeout(() => (layoutHint.value = false), LAYOUT_HINT_MS)
  },
  { immediate: true },
)

// --- geometry -------------------------------------------------------------------
const G = computed(() => {
  const A = a.value
  const h = A.px(props.compact ? FIELD_HEIGHT_COMPACT : FIELD_HEIGHT)
  const w = A.px(props.compact ? FIELD_WIDTH_COMPACT : FIELD_WIDTH)
  const lead = Math.round(h * 0.42)
  const trail = Math.round(h * 0.34)
  const dot = A.px(DOT)
  const step = A.px(DOT_STEP)
  const slot = A.px(SLOT_GLYPH)
  const chip = props.layout ? A.px(22 + 8 + 4) : 0
  // The dots end where the trailing slot (and the caret's room) begins.
  const right = w - trail - slot - chip - A.px(14)
  const fit = Math.max(1, Math.floor((right - lead - dot) / step) + 1)
  return { h, w, lead, trail, dot, step, slot, right, fit, caretH: Math.round(h * 0.42) }
})
/** The dots drawn: all of them while they fit, else the newest `fit + 2` with the oldest fading out. */
const dots = computed(() => {
  const g = G.value
  const count = n.value
  if (count <= g.fit) return { first: 0, shown: count, x0: g.lead, overflow: false }
  // Never one starting left of the field: it would sit wholly in the fade's transparent part (scootui's FieldGeometry::dots).
  const shown = Math.min(g.fit + 2, Math.floor((g.right - g.dot) / g.step) + 1, count)
  return { first: count - shown, shown, x0: g.right - g.dot - (shown - 1) * g.step, overflow: true }
})
/**
 * The caret at the entry's caret (scootui's FieldGeometry::caret_x): 5 px
 * after the last dot at the end, centered in the gap between two dots
 * mid-text, 5 px before the first at the start; clamped to the dots shown
 * and never left of where it sits in an empty field.
 */
const caretX = computed(() => {
  const g = G.value
  const A = a.value
  const home = g.lead - A.px(5)
  const d = dots.value
  if (d.shown === 0) return home
  const caret = props.caret === undefined || !Number.isFinite(props.caret) ? n.value : Math.floor(props.caret)
  const at = Math.min(d.shown, Math.max(0, caret - d.first))
  let x: number
  if (at === d.shown) x = d.x0 + (d.shown - 1) * g.step + g.dot + A.px(5)
  else if (at === 0) x = d.x0 - A.px(5)
  else x = d.x0 + at * g.step - Math.floor((g.step - g.dot + A.px(CARET)) / 2)
  return Math.max(x, home)
})

// --- colors -----------------------------------------------------------------------
const ringTone = computed(() => {
  const A = a.value
  if (props.state === "failed") return A.urgent
  if (props.state === "checking") return A.dim
  return A.accent
})
const ringOn = computed(() => active.value && (props.focused || props.state === "failed" || props.state === "checking"))
const capsuleStyle = computed(() => {
  const A = a.value
  const g = G.value
  const lifted = active.value && !A.reduced
  // A hidden ring keeps its layers, transparent, so the reveal fades it in.
  // At rest a quiet frosted capsule with a hairline; focused, the brief's
  // crisp ring (2 px at a 2 px offset, the 1 px background halo) takes the
  // hairline's place, so the edge never reads double. No bloom.
  const ring = A.ring(ringTone.value, A.fieldFill, false, ringOn.value)
  const shadows = [...ring, `inset 0 0 0 1px ${ringOn.value ? "transparent" : A.hairline}`]
  if (A.highlight) shadows.push(A.highlight)
  shadows.push(active.value ? A.contact : "0 2px 8px transparent")
  const enter = active.value
  const dur = A.ms(enter ? REVEAL_MS : REST_MS)
  const curve = enter && !A.reduced ? A.ease : A.easeOut
  // The ring turns `dim` on Enter and `urgent` on a failure at once: an
  // acknowledgement, not motion. Only rest and active cross-fade it.
  const instantRing = props.state === "checking" || props.state === "failed"
  const parts = [`background-color ${dur}ms ${curve}`, `box-shadow ${instantRing ? 0 : dur}ms ${curve}`]
  if (!A.reduced) parts.push(`transform ${dur}ms ${curve}`)
  return {
    width: `${g.w}px`,
    height: `${g.h}px`,
    borderRadius: `${g.h / 2}px`,
    background: active.value ? A.fieldFill : A.fieldRest,
    boxShadow: shadows.join(", "),
    transform: pinnedShake.value ?? (lifted ? `translateY(-${A.px(REVEAL_LIFT)}px)` : "none"),
    transition: parts.join(", "),
    cursor: interactive.value ? "text" : "default",
  }
})
// A caller that names the prompt keeps it in a lockout: the login screen's own
// wait must not say that the account is locked (scootui FieldView::placeholder).
const placeholder = computed(() => promptLabel(props.prompt) || (props.state === "lockout" ? "Locked" : "Password"))
/** A prompt other than the username and the plain password stays above the field while typing ("Verification code", "New password"). */
const label = computed(() => (props.state === "lockout" ? null : labelAbove(props.prompt)))
/**
 * The echoed text: one plain line, the newest end kept in view, split at
 * the caret (scootui's paint_echo): a caret at the end sits 3 px after the
 * text, one mid-text centered on the character boundary.
 */
const echoed = computed(() => (props.echo ? boundText(props.text, { maxBytes: 256 }) : ""))
const echoAt = computed(() => {
  const chars = [...echoed.value]
  const at = props.caret === undefined || !Number.isFinite(props.caret) ? chars.length : Math.max(0, Math.min(chars.length, Math.floor(props.caret)))
  return { before: chars.slice(0, at).join(""), after: chars.slice(at).join(""), end: at === chars.length }
})
const echoCaret = computed(() => props.focused && interactive.value && props.state !== "checking" && !selected.value)
const contentOpacity = computed(() => (props.state === "disabled" ? 0.55 : 1))
// The placeholder is `foreground` at 75 %, not `dim`: the field is
// translucent, and `dim` measured 2.9:1 on a resting field and 4.1:1 on a
// full one over afterglow's bright sky. High contrast: full `foreground`.
const placeholderAlpha = computed(() => (a.value.hc ? 1 : 0.75))

// --- the trailing slot: busy > failed > lockout > caps (the chip sits before it) ---
const slot = computed<"spinner" | "alert" | "lock" | "caps" | null>(() => {
  if (props.state === "checking" && busyPhase.value !== "waiting" && !a.value.reduced) return "spinner"
  if (props.state === "failed") return "alert"
  if (props.state === "lockout") return "lock"
  if (props.caps && props.focused && interactive.value) return "caps"
  return null
})

// --- the message row ------------------------------------------------------------------
const primary = computed<{ kind: "info" | "error" | "lockout" | "hint"; text: string | null } | null>(() => {
  const s = props.state
  if (s === "lockout") return { kind: "lockout", text: props.message }
  if (s === "failed") return { kind: "error", text: props.message || "That password didn't work. Try again." }
  if (s === "checking") {
    if (busyPhase.value === "stalled") return { kind: "info", text: "Still checking…" }
    if (busyPhase.value === "spinning") return { kind: "info", text: props.message || props.busyText }
    return null
  }
  if (props.message) return { kind: "info", text: props.message }
  if (layoutHint.value && props.layoutName) return { kind: "info", text: `Layout: ${props.layoutName}${props.layoutSwitch ? ` · ${props.layoutSwitch} to switch` : ""}` }
  if (s === "idle" && n.value === 0 && props.focused && props.hint) return { kind: "hint", text: props.hint }
  return null
})
const capsLine = computed(() => props.caps && props.focused && interactive.value)

// --- keys ---------------------------------------------------------------------------
function onKey(e: KeyboardEvent) {
  if (!interactive.value) return
  if (e.getModifierState) emit("caps", e.getModifierState("CapsLock"))
  const ctrl = e.ctrlKey || e.metaKey
  if (e.key === "Tab") return
  if (ctrl && (e.key === "a" || e.key === "A")) {
    if (n.value > 0) selected.value = true
  } else if (e.key === "Enter") {
    selected.value = false
    if (n.value > 0) emit("submit")
  } else if (e.key === "Escape") {
    e.stopPropagation()
    selected.value = false
    if (n.value > 0) emit("clear")
    else emit("back")
  } else if (e.key === "Backspace") {
    if (selected.value || ctrl) emit("clear")
    else emit("erase")
    selected.value = false
  } else if ([...e.key].length === 1 && !ctrl && !e.altKey) {
    if (selected.value) emit("clear")
    selected.value = false
    emit("type", 1)
    if (props.echo) emit("text", e.key)
  } else return
  e.preventDefault()
}
function onKeyUp(e: KeyboardEvent) {
  if (interactive.value && e.getModifierState) emit("caps", e.getModifierState("CapsLock"))
}
function onPaste(e: ClipboardEvent) {
  e.preventDefault()
  if (!props.pasteAllowed || !interactive.value) return
  const pasted = (e.clipboardData?.getData("text") ?? "").replace(/[\r\n]+$/, "")
  const len = [...pasted].length
  if (len > 0) {
    if (selected.value) emit("clear")
    selected.value = false
    emit("type", len)
    if (props.echo) emit("text", pasted)
  }
}
const dotAnim = computed(() => (a.value.reduced ? "none" : `auth-dot-in ${DOT_MS}ms cubic-bezier(0.33, 1, 0.68, 1) both`))
</script>

<template>
  <div class="pf" :style="{ width: `${G.w}px` }">
    <span
      v-if="label"
      class="label"
      :style="{ fontSize: `${a.px(LABEL_SIZE)}px`, lineHeight: `${a.px(LABEL_LINE)}px`, fontWeight: LABEL_WEIGHT, marginBottom: `${a.px(LABEL_GAP)}px`, color: a.fg }" data-ink :data-ink-color="a.fg">{{ label }}</span>
    <div ref="shaker" class="shaker">
      <div
        ref="capsule"
        class="capsule"
        :style="capsuleStyle"
        role="textbox"
        :aria-label="placeholder"
        :aria-roledescription="echo ? 'text field' : 'password field'"
        :aria-invalid="state === 'failed' || undefined"
        :aria-busy="state === 'checking' || undefined"
        :aria-disabled="!interactive || undefined"
        :tabindex="interactive ? 0 : -1"
        :data-chain="interactive ? '' : undefined"
        data-field
        @keydown="onKey"
        @keyup="onKeyUp"
        @paste="onPaste"
        @focus="emit('focus')"
        @blur="emit('blur')"
      >
        <div class="content" :style="{ opacity: contentOpacity, transition: `opacity ${a.ms(REST_MS)}ms ${a.easeOut}` }">
          <Transition name="ph" :duration="a.ms(REVEAL_MS)">
            <span
              v-if="n === 0"
              class="placeholder"
              :style="{ left: `${G.lead}px`, color: a.fg, '--ph-alpha': placeholderAlpha, fontSize: `${a.px(compact ? 14 : 15)}px`, '--d': `${a.ms(REVEAL_MS)}ms`, '--e': a.easeOut }"
              data-ink
              :data-ink-color="a.fg"
              :data-ink-alpha="placeholderAlpha"
              :data-ink-exempt="state === 'disabled' || undefined"
              :data-ink-fill="a.fieldSolid"
              :data-ink-fill-alpha="active ? a.fieldAlpha : a.fieldRestAlpha"
              >{{ placeholder }}</span
            >
          </Transition>
          <div
            v-if="echo && n > 0"
            class="echo"
            :style="{ left: `${G.lead}px`, right: `${G.w - G.right}px`, color: selected ? a.accentFg : a.fg, fontSize: `${a.px(compact ? ECHO_SIZE_COMPACT : ECHO_SIZE)}px` }"
            data-ink
            :data-ink-color="a.fg"
            :data-ink-fill="a.fieldSolid"
            :data-ink-fill-alpha="a.fieldAlpha"
          >
            <span class="echo-text"
              ><span :style="selected ? { background: a.accent, borderRadius: `${a.px(4)}px` } : undefined"
                >{{ echoAt.before
                }}<span
                  v-if="echoCaret && !echoAt.end"
                  class="echo-caret mid"
                  :style="{ width: `${a.px(CARET)}px`, height: `${G.caretH}px`, marginInline: `-${a.px(CARET) / 2}px`, background: a.accent }"
                />{{ echoAt.after }}</span
              ></span
            >
            <span v-if="echoCaret && echoAt.end" class="echo-caret" :style="{ width: `${a.px(CARET)}px`, height: `${G.caretH}px`, background: a.accent }" />
          </div>
          <div
            v-else
            class="dots"
            :style="{
              color: selected ? a.accentFg : a.fg,
              WebkitMaskImage: dots.overflow ? `linear-gradient(90deg, transparent ${G.lead}px, #000 ${G.lead + a.px(DOT_FADE)}px)` : undefined,
              maskImage: dots.overflow ? `linear-gradient(90deg, transparent ${G.lead}px, #000 ${G.lead + a.px(DOT_FADE)}px)` : undefined,
            }"
          >
            <span
              v-if="selected && n > 0"
              class="selection"
              :style="{ left: `${dots.x0 - a.px(5)}px`, width: `${(dots.shown - 1) * G.step + G.dot + a.px(10)}px`, height: `${G.dot + a.px(12)}px`, background: a.accent, borderRadius: `${a.px(5)}px` }"
            />
            <i
              v-for="i in dots.shown"
              :key="dots.first + i"
              class="dot"
              :style="{ left: `${dots.x0 + (i - 1) * G.step}px`, width: `${G.dot}px`, height: `${G.dot}px`, animation: dotAnim }"
            />
          </div>
          <span
            v-if="focused && interactive && state !== 'checking' && !selected && !(echo && n > 0)"
            class="caret"
            :style="{ left: `${caretX}px`, width: `${a.px(CARET)}px`, height: `${G.caretH}px`, background: a.accent }"
          />
        </div>
        <div class="slot" :style="{ right: `${G.trail}px`, gap: `${a.px(8)}px` }">
          <LayoutChip :code="layout" :name="layoutName" />
          <span v-if="slot === 'spinner'" class="glyph" :style="{ color: a.accent }"><Spinner :size="a.px(SLOT_GLYPH)" :spinning="busyPhase === 'spinning'" /></span>
          <span v-else-if="slot === 'alert'" class="glyph" :style="{ color: a.urgent }" role="img" aria-label="Didn't work"><AuthGlyph name="alert" :size="a.px(SLOT_GLYPH)" :stroke="1.7" /></span>
          <span v-else-if="slot === 'lock'" class="glyph" :style="{ color: a.dim }" role="img" :aria-label="promptLabel(prompt) ? 'Closed' : 'Locked'"><AuthGlyph name="lock" :size="a.px(SLOT_GLYPH)" :stroke="1.6" /></span>
          <CapsIndicator :on="slot === 'caps'" />
        </div>
      </div>
    </div>
    <div class="row" :style="{ marginTop: `${a.px(MESSAGE_GAP)}px`, minHeight: `${a.px(MESSAGE_LINE)}px`, gap: `${a.px(12)}px` }">
      <slot name="below" />
      <div class="lines">
        <!-- A failure or a lockout reads first; the Caps Lock warning before anything quieter. -->
        <MessageLine v-if="primary && (primary.kind === 'error' || primary.kind === 'lockout')" :kind="primary.kind" :text="primary.text" :seconds="lockoutSeconds" :bound="messageBound" @expired="emit('expired')" />
        <MessageLine v-if="capsLine" kind="warning" text="Caps Lock is on" />
        <MessageLine v-if="primary && primary.kind !== 'error' && primary.kind !== 'lockout'" :kind="primary.kind" :text="primary.text" :bound="messageBound" />
        <!-- The caller's further lines, after the field's own (the greeter's PAM notes, up to four). -->
        <slot name="lines" />
      </div>
    </div>
  </div>
</template>

<style scoped>
.pf {
  position: relative;
  display: flex;
  flex-direction: column;
}
.shaker {
  will-change: transform;
}
.capsule {
  position: relative;
  outline: none;
  box-sizing: border-box;
  -webkit-tap-highlight-color: transparent;
}
.content,
.dots {
  position: absolute;
  inset: 0;
  pointer-events: none;
}
/* Its alpha through a variable, not an inline opacity, which would beat
   the ph-* classes and leave the fade nothing to animate. */
.placeholder {
  position: absolute;
  top: 50%;
  translate: 0 -50%;
  white-space: nowrap;
  letter-spacing: -0.005em;
  opacity: var(--ph-alpha);
}
.ph-enter-active,
.ph-leave-active {
  transition: opacity var(--d) var(--e);
}
.ph-enter-from,
.ph-leave-to {
  opacity: 0;
}
.dot {
  position: absolute;
  top: 50%;
  translate: 0 -50%;
  border-radius: 50%;
  background: currentColor;
}
.selection {
  position: absolute;
  top: 50%;
  translate: 0 -50%;
}
.label {
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.echo {
  position: absolute;
  top: 0;
  bottom: 0;
  display: flex;
  align-items: center;
  justify-content: flex-start;
  gap: 3px;
  overflow: hidden;
  white-space: pre;
  font-variant-numeric: tabular-nums;
  letter-spacing: 0.02em;
}
/* A long entry overflows at its start, so the newest characters stay in view. */
.echo-text {
  display: flex;
  justify-content: flex-end;
  flex: 0 1 auto;
  min-width: 0;
  overflow: hidden;
}
.echo-caret {
  flex: none;
  border-radius: 1px;
}
/* A caret mid-text takes no room: centered on the boundary. */
.echo-caret.mid {
  display: inline-block;
  vertical-align: middle;
}
.caret {
  position: absolute;
  top: 50%;
  translate: 0 -50%;
  border-radius: 1px;
}
.slot {
  position: absolute;
  top: 0;
  bottom: 0;
  display: flex;
  align-items: center;
}
.glyph {
  display: grid;
  place-items: center;
}
.row {
  display: flex;
  align-items: flex-start;
}
.lines {
  position: relative;
  display: flex;
  flex-direction: column;
  min-width: 0;
  flex: 1;
}
</style>

<style>
@keyframes auth-dot-in {
  from {
    scale: 0.6;
  }
}
</style>
