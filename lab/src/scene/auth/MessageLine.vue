<script setup lang="ts">
// The message row under the field: information ("Unlocking…"), an error
// (a failed attempt), a lockout with its countdown, or a quiet hint. On
// the backdrop the text is always `foreground` (`urgent` and `accent`
// fail on a scrimmed wallpaper); errors and warnings take weight 500, a
// hint is lighter and at 86 %. The text is untrusted (PAM's): bounded by
// ./text.ts boundText, two lines of 120 characters on the lock by default
// (so pam_faillock's wait time shows), clamped at two lines when drawn.
//
// The countdown wakes once a minute while a minute or more is left and
// once a second only in the last minute, then says the wait is over.
// Native twin: scootui's MessageLine (crates/scootui/src/entry/message.rs),
// whose fades are the same ease-out cubic.
import { computed, onBeforeUnmount, ref, watch } from "vue"
import { HINT, INFO_WEIGHT, lockoutText, MESSAGE_IN_MS, MESSAGE_LINE, MESSAGE_OUT_MS, MESSAGE_SIZE, MESSAGE_WEIGHT } from "../../tokens/auth"
import { boundText, BOUNDS, type Bound } from "./text"
import { useAuthTheme, useHintInk } from "./theme"

const props = defineProps<{
  kind: "info" | "error" | "lockout" | "hint" | "warning"
  text?: string | null
  /** Lockout: seconds left (counts down live). */
  seconds?: number
  /** How the untrusted text is bounded (./text.ts): the lock's two lines of 120 characters by default, BOUNDS.greeterMessage on the greeter. */
  bound?: Bound
}>()
const emit = defineEmits<{ expired: [] }>()
const a = useAuthTheme()
const full = useHintInk()

const left = ref(Math.max(0, Math.floor(props.seconds ?? 0)))
let timer: ReturnType<typeof setTimeout> | null = null
function stop() {
  if (timer) clearTimeout(timer)
  timer = null
}
function arm() {
  stop()
  if (props.kind !== "lockout" || left.value <= 0) return
  // To the next whole minute while a minute or more is left, else a second.
  const step = left.value > 60 ? left.value % 60 || 60 : 1
  timer = setTimeout(() => {
    left.value = Math.max(0, left.value - step)
    if (left.value === 0) emit("expired")
    arm()
  }, step * 1000)
}
watch(
  () => [props.kind, props.seconds] as const,
  () => {
    left.value = Math.max(0, Math.floor(props.seconds ?? 0))
    arm()
  },
  { immediate: true },
)
onBeforeUnmount(stop)

const line = computed(() => {
  const b = props.bound ?? BOUNDS.lockMessage
  // PAM's own lockout text, when the caller passes it (only for a known
  // account: the lock screen, a picked user), else scoot's uniform line.
  if (props.kind === "lockout") return props.text ? boundText(props.text, b) : lockoutText(left.value)
  return boundText(props.text, b)
})
const style = computed(() => ({
  // A hint is quieter by alpha, never by `dim`: `dim` is tuned for a
  // surface and can fail on a wallpaper; and at full where 86 % would not
  // read 4.5:1 over it (the backdrop's solver says so).
  color: a.value.fg,
  opacity: props.kind === "hint" && !a.value.hc && !full?.value ? HINT.alpha : 1,
  fontWeight: props.kind === "hint" || props.kind === "info" ? INFO_WEIGHT : MESSAGE_WEIGHT,
  fontSize: `${a.value.px(MESSAGE_SIZE)}px`,
  lineHeight: `${a.value.px(MESSAGE_LINE)}px`,
}))
const dur = computed(() => ({ enter: a.value.ms(MESSAGE_IN_MS), leave: a.value.ms(MESSAGE_OUT_MS) }))
</script>

<template>
  <Transition :duration="dur" name="msg">
    <p v-if="line" :key="line" class="msg" :style="[style, { '--in': `${dur.enter}ms`, '--out': `${dur.leave}ms` }]" :role="kind === 'error' || kind === 'lockout' ? 'alert' : 'status'" data-ink :data-ink-color="style.color" :data-ink-alpha="style.opacity">{{ line }}</p>
  </Transition>
</template>

<style scoped>
/* Up to two lines (the lock's bound keeps a line break, so pam_faillock's
   wait time shows); past that, an ellipsis. */
.msg {
  margin: 0;
  white-space: pre-line;
  overflow: hidden;
  display: -webkit-box;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 2;
  line-clamp: 2;
  max-width: 100%;
  letter-spacing: -0.003em;
}
.msg-enter-active {
  transition: opacity var(--in) cubic-bezier(0.33, 1, 0.68, 1);
}
.msg-leave-active {
  transition: opacity var(--out) cubic-bezier(0.33, 1, 0.68, 1);
  position: absolute;
}
.msg-enter-from,
.msg-leave-to {
  opacity: 0;
}
</style>
