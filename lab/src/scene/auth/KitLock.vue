<script setup lang="ts">
// A lock screen composed only from the kit, direction C (brief §2): the
// text column in the third opposite the wallpaper's subject, one edge for
// the date kicker, the clock, the user and the field; the subject keeps a
// lighter scrim. Centered (direction B) where the look has no side. A kit
// preview: the real lock scene is Lock.vue's.
import { computed, onBeforeUnmount, ref } from "vue"
import { OUTPUTS, state } from "../../state"
import { clockPx, columnX, GLOW_RADIUS_PCT, compact as isCompact, FIELD_HEIGHT, FIELD_HEIGHT_COMPACT, FIELD_WIDTH, FIELD_WIDTH_COMPACT } from "../../tokens/auth"
import { useTheme } from "../theme"
import AuthBackdrop from "./AuthBackdrop.vue"
import Avatar from "./Avatar.vue"
import Clock from "./Clock.vue"
import PasswordField from "./PasswordField.vue"
import { useFocusChain } from "./chain"
import { useAuthDemo } from "./demo"
import { authKit } from "./kit"
import { LOCK_USER, textSide } from "./screen"
import { useAuthTheme } from "./theme"
import { useBackdrop } from "./useBackdrop"
import { boundText, BOUNDS } from "./text"

const t = useTheme()
const a = useAuthTheme()
const out = computed(() => OUTPUTS[state.output])
const side = computed(() => textSide(t.value, authKit.textScale))
const small = computed(() => isCompact(out.value.h))
const G = computed(() => {
  const { w, h } = out.value
  const A = a.value
  const x = columnX(w)
  const clock = clockPx(h)
  const fieldW = A.px(small.value ? FIELD_WIDTH_COMPACT : FIELD_WIDTH)
  const fieldH = A.px(small.value ? FIELD_HEIGHT_COMPACT : FIELD_HEIGHT)
  if (side.value === "center") {
    // Direction B: date and clock upper-middle, the user and field below.
    return { x, clock, fieldW, fieldH, dateTop: Math.round(h * 0.22), whoTop: Math.round(h * (small.value ? 0.6 : 0.62)), fieldTop: Math.round(h * 0.76) - Math.round(fieldH / 2) }
  }
  return {
    x,
    clock,
    fieldW,
    fieldH,
    dateTop: Math.round(h * (small.value ? 0.42 : 0.46)),
    whoTop: Math.round(h * (small.value ? 0.67 : 0.7)) - A.px(20),
    fieldTop: Math.round(h * (small.value ? 0.74 : 0.76)) - Math.round(fieldH / 2),
  }
})
const anchor = computed(() => {
  const g = G.value
  if (side.value === "left") return { left: `${g.x}px`, alignItems: "flex-start" }
  if (side.value === "right") return { right: `${g.x}px`, alignItems: "flex-end" }
  return { left: "0", right: "0", alignItems: "center" }
})
const align = computed(() => (side.value === "left" ? "left" : side.value === "right" ? "right" : "center"))

// The glow sits behind the clock, 40 % down it, 1.3 × its width.
const clockBox = ref({ w: 0, h: 0 })
const glow = computed(() => {
  const g = G.value
  const { w, h } = clockBox.value
  if (!w) return null
  const kicker = side.value === "center" ? 0 : a.value.px(18)
  const top = g.dateTop + kicker + (side.value === "center" ? a.value.px(36) : 0)
  const cx = side.value === "left" ? g.x + w / 2 : side.value === "right" ? out.value.w - g.x - w / 2 : out.value.w / 2
  return { x: cx, y: top + h * 0.4, r: (w * GLOW_RADIUS_PCT) / 100 }
})

const root = ref<HTMLElement | null>(null)
const backdrop = ref<InstanceType<typeof AuthBackdrop> | null>(null)
const column = computed(() => {
  const g = G.value
  const wCol = Math.max(g.fieldW, clockBox.value.w || g.clock * 2.4) + 48
  const top = g.dateTop - 24
  const bottom = g.fieldTop + g.fieldH + a.value.px(56)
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
  view: () => "lock",
})

const demo = useAuthDemo(authKit)
onBeforeUnmount(demo.dispose)
const chain = useFocusChain(root, { typeIntoField: (n) => demo.type(n) })
const now = computed(() => (authKit.time ? new Date(authKit.time) : null))
defineExpose({ measure })
</script>

<template>
  <div ref="root" class="screen" @keydown="chain.onKeydown">
    <AuthBackdrop ref="backdrop" :side="side" :scrim="scrim" :glow="glow" />
    <div class="col" :style="{ ...anchor, top: `${G.dateTop}px` }">
      <div>
        <Clock :size="G.clock" :layout="side === 'center' ? 'above' : 'kicker'" :align="align" :hour12="authKit.hour12" :now="now" @box="(b) => (clockBox = b)" />
      </div>
    </div>
    <!-- The user and the field stack from the user's row, so a larger text scale pushes the field down instead of under the name. -->
    <div class="col" :style="{ ...anchor, top: `${G.whoTop}px`, gap: `${a.px(side === 'center' ? 16 : 20)}px` }">
      <div class="who" :class="{ stacked: side === 'center', rev: side === 'right' }" :style="{ gap: `${a.px(side === 'center' ? 10 : 12)}px` }">
        <Avatar :user="LOCK_USER" :size="side === 'center' ? 64 : 40" />
        <span class="name" :style="{ fontSize: `${a.px(20)}px`, color: a.fg }" data-ink :data-ink-color="a.fg">{{ boundText(LOCK_USER.name || LOCK_USER.user, BOUNDS.name) }}</span>
      </div>
      <PasswordField
        :state="authKit.state"
        :chars="authKit.chars"
        :message="authKit.message"
        :caps="authKit.caps"
        :layout="authKit.layout"
        layout-name="English (US)"
        layout-switch="Alt+Shift"
        :paste-allowed="false"
        :lockout-seconds="authKit.lockoutSeconds"
        :focused="authKit.focused"
        :compact="small"
        hint="Type your password to unlock"
        busy-text="Unlocking…"
        @type="demo.type"
        @erase="demo.erase"
        @clear="demo.clear"
        @submit="demo.submit"
        @expired="demo.lockoutOver"
        @caps="(on) => (authKit.caps = on)"
        @focus="authKit.focused = true"
        @blur="authKit.focused = false"
      />
    </div>
    <div v-if="state.badges" class="tag" :style="{ color: a.fg }">Auth kit · lock preview, direction {{ side === "center" ? "B" : "C" }}</div>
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
.who.stacked {
  flex-direction: column;
}
.who.rev {
  flex-direction: row-reverse;
}
.name {
  font-weight: 500;
  letter-spacing: -0.01em;
  white-space: nowrap;
}
.tag {
  position: absolute;
  top: 16px;
  right: 20px;
  font: 500 12px/1 var(--font-ui);
  opacity: 0.55;
  letter-spacing: 0.02em;
}
</style>
