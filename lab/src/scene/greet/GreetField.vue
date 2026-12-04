<script setup lang="ts">
// One field of the login form, drawn from the auth kit's props: `state`
// (idle | typing | checking | failed | lockout | disabled, the names the lock
// screen uses), `echo` and `prompt` (ux-brief §1.3-1.6):
// - idle: quiet, the fill at 40 %, hairline only, the prompt as placeholder;
// - typing: full fill, lifted 4 px, the 2 px accent ring 2 px outside with a
//   1 px background halo so it holds 3:1 on any wallpaper;
// - failed: the ring in urgent and "!" in the trailing slot (the buffer is
//   already zeroed; the shake plays once);
// - checking: the ring in dim at once, the spinner in the trailing slot;
// - lockout, disabled: not live.
// echo shows the text (a typed name, an OTP); otherwise dots, 8 px circles
// on a 14 px step. The caret is solid (no blink: a blink is two wakeups a
// second).
//
// A placeholder for scootui's "secure password field" and text entry
// (pending scootui component, docs/scootbar/backlog/scootui-input-components.md),
// built from the greeter tokens only.
import { computed } from "vue"
import type { FieldState, GreetField } from "../../greet"
import { PATH } from "./icons"

const props = defineProps<{ field: GreetField; layout?: { short: string; name: string } | null; shake?: boolean }>()
const f = computed(() => props.field)
const empty = computed(() => (f.value.echo ? !f.value.text : f.value.dots === 0))
// The look each state takes (the CSS below).
const LOOK: Record<FieldState, "rest" | "active" | "error" | "busy" | "off"> = { idle: "rest", typing: "active", failed: "error", checking: "busy", lockout: "off", disabled: "off" }
const look = computed(() => LOOK[f.value.state])
const caret = computed(() => f.value.focused && (f.value.state === "idle" || f.value.state === "typing" || f.value.state === "failed"))
const trail = computed(() => (f.value.state === "failed" ? "alert" : f.value.state === "checking" ? "spinner" : f.value.caps ? "caps" : null))
</script>

<template>
  <div
    class="gfield"
    :class="[look, { shake, empty }]"
    :data-greet-field="f.id"
    :data-state="f.state"
    :data-echo="f.echo"
    role="textbox"
    :aria-label="f.prompt"
    :aria-disabled="f.state === 'lockout' || f.state === 'disabled' || f.state === 'checking'"
  >
    <i v-if="caret && empty" class="caret" />
    <span v-if="empty" class="ph">{{ f.prompt }}</span>
    <span v-else-if="f.echo" class="text">{{ f.text }}</span>
    <span v-else class="dots" role="img" :aria-label="`${f.prompt}, hidden`"><i v-for="n in f.dots" :key="n" /></span>
    <i v-if="caret && !empty" class="caret" />
    <span class="grow" />
    <span v-if="layout && !f.echo && f.focused && (f.state === 'typing' || f.state === 'failed')" :title="layout.name"  role="img" :aria-label="`Keyboard layout: ${layout.name}`" class="lay">{{ layout.short }}</span>
    <span v-if="trail === 'caps'" class="trail" role="img" aria-label="Caps Lock is on"><svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true"><path :d="PATH.caps" fill="currentColor" /></svg></span>
    <span v-else-if="trail === 'alert'" class="trail alert" aria-hidden="true">!</span>
    <span v-else-if="trail === 'spinner'" class="trail" aria-hidden="true"><svg viewBox="0 0 20 20" width="16" height="16" class="spin"><path d="M10 2.5A7.5 7.5 0 1 1 2.5 10" stroke="currentColor" stroke-width="3" stroke-linecap="round" fill="none" /></svg></span>
  </div>
</template>

<style scoped>
.gfield {
  position: relative;
  box-sizing: border-box;
  display: flex;
  align-items: center;
  height: var(--g-field-h);
  width: var(--g-field-w);
  border-radius: 999px;
  padding: 0 16px 0 20px;
  background: var(--g-field);
  box-shadow:
    var(--g-lit),
    inset 0 0 0 1px var(--g-hairline),
    var(--g-contact);
  color: var(--g-fg);
  font-size: 15px;
  transition:
    transform 200ms,
    background 200ms;
}
.gfield.rest {
  background: var(--g-field-rest);
  box-shadow: inset 0 0 0 1px var(--g-hairline);
}
.gfield.active,
.gfield.error {
  transform: translateY(-4px);
}
.gfield.active::after,
.gfield.error::after,
.gfield.busy::after {
  content: "";
  position: absolute;
  inset: -4px;
  border-radius: 999px;
  box-shadow:
    0 0 0 2px var(--g-ring),
    0 0 0 3px var(--g-halo),
    var(--g-ring-glow, 0 0 0 0 transparent);
  pointer-events: none;
}
.gfield.active {
  --g-ring: var(--g-accent);
}
.gfield.error {
  --g-ring: var(--g-urgent);
  --g-ring-glow: 0 0 0 0 transparent;
}
.gfield.busy {
  --g-ring: var(--g-faint);
  --g-ring-glow: 0 0 0 0 transparent;
}
.gfield.off {
  background: var(--g-field-rest);
  box-shadow: inset 0 0 0 1px var(--g-hairline);
  color: var(--g-faint);
}
.ph {
  color: var(--g-faint);
  white-space: nowrap;
}
.text {
  white-space: nowrap;
  overflow: hidden;
  font-variant-numeric: tabular-nums;
  letter-spacing: 0.02em;
}
.dots {
  display: flex;
  gap: 6px;
  overflow: hidden;
}
.dots i {
  width: 8px;
  height: 8px;
  flex: none;
  border-radius: 50%;
  background: currentColor;
}
.caret {
  width: 2px;
  height: 20px;
  margin: 0 3px;
  border-radius: 1px;
  background: var(--g-accent);
  flex: none;
}
.empty .caret {
  margin: 0 3px 0 -5px;
}
.grow {
  flex: 1;
}
.lay {
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.04em;
  color: var(--g-body);
  padding: 2px 6px;
  border-radius: 6px;
  box-shadow: inset 0 0 0 1px var(--g-hairline);
  margin-left: 8px;
}
.trail {
  width: 20px;
  height: 20px;
  margin-left: 8px;
  display: grid;
  place-items: center;
  color: var(--g-fg);
}
.trail.alert {
  width: 18px;
  height: 18px;
  border-radius: 50%;
  background: var(--g-urgent);
  color: var(--g-urgent-fg);
  font-weight: 700;
  font-size: 12px;
}
.spin {
  color: var(--g-accent);
  animation: greet-spin 900ms steps(27) infinite;
}
.shake {
  animation: greet-shake 360ms linear 1;
}
@media (prefers-reduced-motion: reduce) {
  .shake,
  .spin {
    animation: none;
  }
  .gfield {
    transition: none;
  }
}
</style>

<style>
/* x(t) = 10 · e^(-3.2 t/T) · sin(6π t/T), T = 360 ms (ux-brief §1.5), sampled every 1/12. */
@keyframes greet-shake {
  0% { transform: translate(0, -4px); }
  8.3% { transform: translate(7.7px, -4px); }
  16.7% { transform: translate(0, -4px); }
  25% { transform: translate(-4.5px, -4px); }
  33.3% { transform: translate(0, -4px); }
  41.7% { transform: translate(2.6px, -4px); }
  50% { transform: translate(0, -4px); }
  58.3% { transform: translate(-1.5px, -4px); }
  66.7% { transform: translate(0, -4px); }
  75% { transform: translate(0.9px, -4px); }
  83.3% { transform: translate(0, -4px); }
  91.7% { transform: translate(-0.5px, -4px); }
  100% { transform: translate(0, -4px); }
}
/* 30 fps, one turn per 900 ms (27 steps). */
@keyframes greet-spin {
  to {
    transform: rotate(360deg);
  }
}
</style>
