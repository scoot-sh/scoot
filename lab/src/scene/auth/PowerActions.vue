<script setup lang="ts">
// The greeter's power row (brief §1.11): Suspend, Restart and Shut down as
// 40 px icon buttons 12 px apart. Each arms an inline confirm, Suspend too
// (focus reaches the row by Tab from the field, so a Tab then Enter from
// habit must land on a Cancel, never on an action), that replaces the
// row in place (a 150 ms cross-fade): "Restart now?" [Cancel] [Restart],
// with **Cancel focused**. Escape cancels; an activation within 400 ms of
// arming is ignored (a double click or a double Enter never carries
// through); 10 s without input reverts to the row. It never acts on its
// own and shows no countdown. While it is open it takes every key but Tab
// (Tab walks Cancel, then the action); focus leaving it closes it, and
// when it closes with focus inside, focus goes back to the button that
// opened it. An action logind does not offer is disabled, with "Not
// available on this system" as its tooltip; withdrawing the armed one
// closes its confirm. The component only emits the action: the app
// performs it. Native twin: scootui's entry::PowerActions (the state) and
// PowerPainter (the paint).
import { computed, nextTick, onBeforeUnmount, ref, useSlots, watch } from "vue"
import { BUTTON_HEIGHT, CONFIRM_FADE_MS, CONFIRM_GUARD_MS, CONFIRM_REVERT_MS, POWER_REFUSED_WIDTH, REFUSED_PLATE } from "../../tokens/auth"
import { boundText, BOUNDS } from "./text"
import Button from "./Button.vue"
import IconButton from "./IconButton.vue"
import { useAuthTheme } from "./theme"
import type { PowerAction } from "./types"

const props = withDefaults(
  defineProps<{
    can?: Partial<Record<PowerAction, boolean>>
    /** The armed confirm (v-model:armed), or null for the row. */
    armed?: PowerAction | null
    /** logind refused or the call failed: said in plain words beside the row. */
    refused?: string | null
    /** Pin focus rings for the component sheet. */
    forceFocus?: PowerAction | "cancel" | null
  }>(),
  { can: () => ({}), armed: null, refused: null, forceFocus: null },
)
const emit = defineEmits<{ action: [kind: PowerAction]; "update:armed": [v: PowerAction | null] }>()
const a = useAuthTheme()

const LABEL: Record<PowerAction, string> = { suspend: "Suspend", restart: "Restart", shutdown: "Shut down" }
const ICON = { suspend: "suspend", restart: "restart", shutdown: "shutdown" } as const
const ORDER: PowerAction[] = ["suspend", "restart", "shutdown"]
const allowed = (k: PowerAction) => props.can[k] !== false
// A focus label stays between the row's ends, the lead slot's start when there is one (natively PowerPainter::paint's span).
const slots = useSlots()
const tipAlign = (k: PowerAction) => (k === "shutdown" ? "end" : k === "suspend" && !slots.lead ? "start" : "center")

const cancel = ref<InstanceType<typeof Button> | null>(null)
const confirmEl = ref<HTMLElement | null>(null)
const rowButtons: Partial<Record<PowerAction, InstanceType<typeof IconButton> | null>> = {}
/** The button to focus once the row is back: the confirm closed with focus in it. */
let refocus: PowerAction | null = null
let armedAt = 0
let revert: ReturnType<typeof setTimeout> | null = null
function stopRevert() {
  if (revert) clearTimeout(revert)
  revert = null
}
function armRevert() {
  stopRevert()
  revert = setTimeout(() => emit("update:armed", null), CONFIRM_REVERT_MS)
}
watch(
  () => props.armed,
  (v, old) => {
    stopRevert()
    if (!v) {
      // Runs before the DOM update, while the confirm still holds focus.
      if (old && confirmEl.value?.contains(document.activeElement)) refocus = old
      return
    }
    armedAt = performance.now()
    armRevert()
    // Mounted armed, the confirm is in the DOM by the next tick. Armed from
    // the row, `out-in` mounts it only once the row has faded out, so
    // onEnter focuses Cancel as it is inserted.
    nextTick(() => cancel.value?.focus())
  },
  { immediate: true },
)
onBeforeUnmount(stopRevert)
// logind withdrew the armed action: close its confirm.
watch(
  () => !!props.armed && !allowed(props.armed),
  (gone) => gone && emit("update:armed", null),
)
const rootEl = ref<HTMLElement | null>(null)
/**
 * The row or the confirm was just inserted (the Transition's `enter`, the
 * same patch as the insert, so no frame shows it with focus on the body):
 * focus Cancel, or give focus back to the opener. Only while focus is still
 * the widget's (on the body, the row just removed, or inside): if the user
 * moved it elsewhere during the fade-out, a confirm arming closes instead,
 * as focus leaving it does, and a closing one gives nothing back.
 */
function onEnter(el: Element) {
  const at = document.activeElement
  const ours = !at || at === document.body || !!rootEl.value?.contains(at)
  // The entering element's own buttons, read from the DOM: the components'
  // refs are set after the patch, later than this hook.
  const focus = (b: HTMLElement | null | undefined) => b?.focus({ focusVisible: true } as FocusOptions)
  if (props.armed) {
    if (ours) focus(el.querySelector<HTMLElement>("button[data-confirm-cancel]"))
    else emit("update:armed", null)
    return
  }
  const back = refocus
  refocus = null
  if (back && ours) focus(el.querySelector<HTMLElement>(`button[aria-label="${LABEL[back]}"]`))
}
function onFocusOut(e: FocusEvent) {
  // Focus moved to another control (a Tab out, a click on the field):
  // the confirm closes, as an open stop left in the native chain does.
  const to = e.relatedTarget as Node | null
  if (props.armed && to && !confirmEl.value?.contains(to)) emit("update:armed", null)
}

function press(k: PowerAction) {
  if (!allowed(k)) return
  emit("update:armed", k)
}
function confirm() {
  if (!props.armed || performance.now() - armedAt < CONFIRM_GUARD_MS) return
  const k = props.armed
  emit("update:armed", null)
  emit("action", k)
}
function onKey(e: KeyboardEvent) {
  if (!props.armed) return
  armRevert()
  // An open confirm takes every key but Tab: nothing typed here reaches
  // the field, and Escape closes it rather than leaving for the field.
  if (e.key === "Tab") return
  e.stopPropagation()
  if (e.key === "Escape") {
    e.preventDefault()
    emit("update:armed", null)
  }
}

const confirmStyle = computed(() => {
  const A = a.value
  // One calm capsule: the question, a bare Cancel and the tinted action,
  // concentric inside it.
  const pad = A.px(4)
  return {
    padding: `${pad}px ${pad}px ${pad}px ${A.px(18)}px`,
    gap: `${A.px(4)}px`,
    borderRadius: `${(A.px(BUTTON_HEIGHT) + 2 * pad) / 2}px`,
    background: A.controlFill,
    color: A.fg,
    boxShadow: [`inset 0 0 0 1px ${A.hairline}`, A.highlight, A.contact].filter(Boolean).join(", "),
    "--fade": `${A.ms(CONFIRM_FADE_MS)}ms`,
  }
})
// The line's words stay where they are, whatever stands behind them.
const refusedPlate = computed(() => {
  const A = a.value
  const [x, y] = [A.px(REFUSED_PLATE.x), A.px(REFUSED_PLATE.y)]
  return A.refusedFill ? { background: A.refusedFill, padding: `${y}px ${x}px`, margin: `${A.px(8) - y}px ${-x}px ${-y}px 0`, borderRadius: `${A.px(REFUSED_PLATE.radius)}px` } : {}
})
const refusedText = computed(() => boundText(props.refused, BOUNDS.greeterMessage))
</script>

<template>
  <div ref="rootEl" class="power" :style="{ '--fade': `${a.ms(CONFIRM_FADE_MS)}ms` }" @keydown="onKey" @pointerdown="armed && armRevert()">
    <Transition name="swap" mode="out-in" @enter="onEnter">
      <div v-if="!armed" key="row" class="row" :style="{ gap: `${a.px(12)}px` }" role="group" aria-label="Power">
        <slot name="lead" />
        <IconButton
          v-for="k in ORDER"
          :key="k"
          :ref="(c) => (rowButtons[k] = c as InstanceType<typeof IconButton> | null)"
          :icon="ICON[k]"
          :label="allowed(k) ? LABEL[k] : `${LABEL[k]}: Not available on this system`"
          :disabled="!allowed(k)"
          tip-above
          :tip-align="tipAlign(k)"
          :force="forceFocus === k ? 'focus' : undefined"
          @activate="press(k)"
        />
      </div>
      <div v-else key="confirm" ref="confirmEl" class="confirm" :style="confirmStyle" @focusout="onFocusOut" role="alertdialog" :aria-label="`${LABEL[armed]} now?`">
        <span class="q" :style="{ fontSize: `${a.px(14)}px`, marginRight: `${a.px(10)}px` }" data-ink :data-ink-color="a.fg" :data-ink-fill="a.controlSolid" :data-ink-fill-alpha="a.controlAlpha">{{ LABEL[armed] }} now?</span>
        <Button ref="cancel" kind="bare" label="Cancel" data-confirm-cancel :force="forceFocus === 'cancel' ? 'focus' : undefined" @activate="emit('update:armed', null)" />
        <Button kind="danger" :label="LABEL[armed]" @activate="confirm" />
      </div>
    </Transition>
    <p v-if="refusedText" class="refused" :style="{ fontSize: `${a.px(13)}px`, maxWidth: `${a.px(POWER_REFUSED_WIDTH)}px`, color: a.fg, ...refusedPlate }" role="alert">{{ refusedText }}</p>
  </div>
</template>

<style scoped>
.power {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: flex-end;
}
.row,
.confirm {
  display: flex;
  align-items: center;
}
.q {
  font-weight: 500;
  white-space: nowrap;
}
.refused {
  box-sizing: content-box;
  margin: 8px 0 0;
  text-align: right;
}
.swap-enter-active,
.swap-leave-active {
  transition: opacity calc(var(--fade) / 2) ease-out;
}
.swap-enter-from,
.swap-leave-to {
  opacity: 0;
}
</style>
