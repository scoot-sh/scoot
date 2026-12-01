<script setup lang="ts">
// scootlock's password field (the brief's §1.3-1.6). Lock-local for now:
// it will be replaced by the shared auth kit (the input-components work, not
// yet merged), and takes that kit's props (state via `status`, chars, caps,
// layout, message) so the swap leaves the lock screen unchanged.
//
// A capsule: `surface` lifted half a hover step at the frosted tint
// (204/255), a 10 % hairline, a lit top edge on dark looks, the soft
// contact shadow. At rest (idle, lockout, disabled) the fill is at 40 % and
// there is no ring. Active: the 2 px accent ring 2 px outside, a 1 px
// background halo at 60 % outside that (so the ring holds 3:1 on any
// wallpaper), and a 6 px accent glow at 35 %. Checking turns the ring dim;
// a failure turns it urgent and shakes the field once. Dots are 8 px
// circles on a 14 px step, centred (on the column's edge in the editorial
// direction, which keeps one left edge); the caret is a solid 2 px accent bar
// (never blinks). The trailing slot holds the layout chip, ⇪, "!" after a
// failure, and the spinner once a check has run 300 ms.
import { computed } from "vue"
import { rgba } from "../../tokens/color"
import { FROSTED, lift } from "../../tokens/surface"
import { LADDER } from "../../tokens/notify"
import { LOCK, maskCapacity, maskDots, maskScrolled, type LockStatus } from "./layout"

const props = defineProps<{
  x: number
  y: number
  w: number
  h: number
  status: LockStatus
  chars: number
  palette: { surface: string; foreground: string; background: string; accent: string; urgent: string; dim: string }
  light: boolean
  /** Bumped on every failure, to replay the shake. */
  attempt: number
  /** Where the dots and placeholder sit: centred, or on the text column's edge (editorial). */
  align: "center" | "start"
}>()

const F = LOCK.field
const R = LOCK.ring
const slots = computed(() => {
  const s = props.status.slot
  return (s.layout ? 1 : 0) + (s.caps ? 1 : 0) + (s.alert ? 1 : 0) + (s.spinner !== "none" ? 1 : 0)
})
const capacity = computed(() => maskCapacity(props.w, slots.value))
const dots = computed(() => maskDots(props.chars, capacity.value))
// More characters than dots: the oldest have scrolled out, and the leading edge fades over 24 px.
const scrolled = computed(() => maskScrolled(props.chars, capacity.value))
const ringColor = computed(() => {
  const p = props.palette
  return props.status.ring === "urgent" ? p.urgent : props.status.ring === "dim" ? p.dim : p.accent
})
const style = computed(() => {
  const p = props.palette
  const full = (FROSTED.tint / 255) * (props.status.fill === "rest" ? LOCK.restFill : 1)
  const fill = lift(p.surface, p.foreground)
  const shadows = [`inset 0 0 0 1px ${rgba(p.foreground, LADDER.hairline / 255)}`]
  if (!props.light) shadows.push(`inset 0 1px 0 0 ${rgba("#ffffff", LADDER.highlight / 255)}`)
  if (props.status.ring !== "none") {
    const o = R.offset
    shadows.push(
      `0 0 0 ${o}px ${rgba(fill, full)}`,
      `0 0 0 ${o + R.width}px ${ringColor.value}`,
      `0 0 0 ${o + R.width + R.halo}px ${rgba(p.background, R.haloAlpha)}`,
      `0 0 ${R.glow}px ${o + R.width}px ${rgba(ringColor.value, R.glowAlpha)}`,
    )
  }
  shadows.push(`0 2px 8px ${props.light ? rgba(p.foreground, 0.08) : "rgb(0 0 0 / 0.25)"}`)
  return {
    left: props.x + "px",
    top: props.y + "px",
    width: props.w + "px",
    height: props.h + "px",
    borderRadius: props.h / 2 + "px",
    background: rgba(fill, full),
    boxShadow: shadows.join(", "),
    padding: `0 ${F.padX}px`,
    "--dot": F.dot + "px",
    "--dot-gap": F.step - F.dot + "px",
    "--caret": F.caret + "px",
    "--caret-h": Math.round(props.h * 0.42) + "px",
    "--slot": F.slot + "px",
    "--slot-gap": F.slotGap + "px",
    "--shake-ms": LOCK.shake.ms + "ms",
    "--ring": ringColor.value,
    "--justify": props.align === "center" && !scrolled.value ? "center" : "flex-start",
    "--fade": F.fade + "px",
    "--accent": p.accent,
    "--fg": p.foreground,
    "--dim": p.dim,
    "--urgent": p.urgent,
    fontSize: "15px",
  }
})
// The caps-lock glyph: an arrow up over a bar (fill only).
const CAPS = "M12 3 4 12h4.5v4h7v-4H20L12 3ZM8.5 18h7v2.5h-7Z"
</script>

<template>
  <div :key="status.ring === 'urgent' ? `f${attempt}` : 'f'" class="field" :class="{ failed: status.ring === 'urgent' }" :style="style" data-lock="field">
    <span class="body">
      <span v-if="dots" class="dots" :class="{ scrolled }"><i v-for="k in dots" :key="k" /></span>
      <i v-if="status.caret" class="caret" />
      <span v-if="!dots" class="ph">{{ status.placeholder }}</span>
    </span>
    <span v-if="slots" class="slot">
      <span v-if="status.slot.layout" class="chip">{{ status.slot.layout }}</span>
      <svg v-if="status.slot.caps" viewBox="0 0 24 24" class="g" aria-label="Caps Lock is on"><path :d="CAPS" fill="currentColor" /></svg>
      <svg v-if="status.slot.alert" viewBox="0 0 24 24" class="g alert" aria-hidden="true">
        <rect x="10.5" y="4" width="3" height="11" rx="1.5" fill="currentColor" />
        <circle cx="12" cy="19" r="1.8" fill="currentColor" />
      </svg>
      <svg v-if="status.slot.spinner !== 'none'" viewBox="0 0 24 24" class="g" :class="{ spin: status.slot.spinner === 'spin' }" aria-label="Checking">
        <path d="M12 3a9 9 0 1 1-9 9" fill="none" stroke="var(--accent)" stroke-width="3" stroke-linecap="round" />
      </svg>
    </span>
  </div>
</template>

<style scoped>
.field {
  position: absolute;
  box-sizing: border-box;
  display: flex;
  align-items: center;
  gap: var(--slot-gap);
  font-family: var(--font-ui);
}
.body {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: center;
  justify-content: var(--justify);
}
.dots {
  display: flex;
  gap: var(--dot-gap);
}
.dots.scrolled {
  -webkit-mask: linear-gradient(90deg, transparent, #000 var(--fade));
  mask: linear-gradient(90deg, transparent, #000 var(--fade));
}
.dots i {
  width: var(--dot);
  height: var(--dot);
  border-radius: 50%;
  background: var(--fg);
}
.caret {
  width: var(--caret);
  height: var(--caret-h);
  margin-left: 5px;
  border-radius: 1px;
  background: var(--accent);
}
.ph {
  color: var(--dim);
  white-space: nowrap;
  margin-left: 2px;
}
.ph:not(:first-child) {
  margin-left: 2px;
}
.slot {
  display: flex;
  align-items: center;
  gap: var(--slot-gap);
  color: var(--fg);
}
.g {
  width: var(--slot);
  height: var(--slot);
}
.alert {
  color: var(--urgent);
}
.chip {
  font-size: 11px;
  font-weight: 600;
  letter-spacing: 0.06em;
  color: var(--dim);
  font-variant-numeric: tabular-nums;
}
.failed {
  animation: lock-shake var(--shake-ms) linear both;
}
.spin {
  animation: lock-spin 0.9s linear infinite;
}
@media (prefers-reduced-motion: reduce) {
  .failed {
    animation: none;
  }
  .spin {
    animation: none;
  }
}
</style>

<style>
/* A · e^(−3.2 t/T) · sin(6π t/T), A = 10 px, sampled every 1/12 of T (layout.ts shakeAt). */
@keyframes lock-shake {
  0% { transform: translateX(0); }
  8.33% { transform: translateX(7.7px); }
  16.67% { transform: translateX(0); }
  25% { transform: translateX(-4.5px); }
  33.33% { transform: translateX(0); }
  41.67% { transform: translateX(2.6px); }
  50% { transform: translateX(0); }
  58.33% { transform: translateX(-1.6px); }
  66.67% { transform: translateX(0); }
  75% { transform: translateX(0.9px); }
  83.33% { transform: translateX(0); }
  91.67% { transform: translateX(-0.5px); }
  100% { transform: translateX(0); }
}
@keyframes lock-spin {
  to { transform: rotate(360deg); }
}
</style>
