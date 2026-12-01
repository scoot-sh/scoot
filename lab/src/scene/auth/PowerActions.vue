<script setup lang="ts">
// The greeter's power row (brief §1.11): Suspend, Restart and Shut down as
// 40 px icon buttons 12 px apart. Suspend acts at once (harmless, instantly
// reversible). Restart and Shut down arm an inline confirm that replaces the
// row in place (a 150 ms cross-fade): "Restart now?" [Cancel] [Restart],
// with **Cancel focused**. Escape cancels; an activation within 400 ms of
// arming is ignored (a double click or a double Enter never carries
// through); 10 s without input reverts to the row. It never acts on its
// own and shows no countdown. An action logind does not offer is disabled,
// with "Not available on this system" as its tooltip. The component only
// emits the action: the app performs it.
import { computed, nextTick, onBeforeUnmount, ref, watch } from "vue"
import { BUTTON_HEIGHT, CONFIRM_FADE_MS, CONFIRM_GUARD_MS, CONFIRM_REVERT_MS } from "../../tokens/auth"
import { boundText, BOUNDS } from "./text"
import Button from "./Button.vue"
import IconButton from "./IconButton.vue"
import { useAuthTheme } from "./theme"
import type { PowerAction } from "./types"

const props = withDefaults(
  defineProps<{
    can?: Partial<Record<PowerAction, boolean>>
    /** The armed confirm (v-model:armed), or null for the row. */
    armed?: "restart" | "shutdown" | null
    /** logind refused or the call failed: said in plain words beside the row. */
    refused?: string | null
    /** Pin focus rings for the component sheet. */
    forceFocus?: PowerAction | "cancel" | null
  }>(),
  { can: () => ({}), armed: null, refused: null, forceFocus: null },
)
const emit = defineEmits<{ action: [kind: PowerAction]; "update:armed": [v: "restart" | "shutdown" | null] }>()
const a = useAuthTheme()

const LABEL: Record<PowerAction, string> = { suspend: "Suspend", restart: "Restart", shutdown: "Shut down" }
const ICON = { suspend: "suspend", restart: "restart", shutdown: "shutdown" } as const
const ORDER: PowerAction[] = ["suspend", "restart", "shutdown"]
const allowed = (k: PowerAction) => props.can[k] !== false

const cancel = ref<InstanceType<typeof Button> | null>(null)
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
  (v) => {
    stopRevert()
    if (!v) return
    armedAt = performance.now()
    armRevert()
    nextTick(() => cancel.value?.focus())
  },
  { immediate: true },
)
onBeforeUnmount(stopRevert)

function press(k: PowerAction) {
  if (!allowed(k)) return
  if (k === "suspend") emit("action", k)
  else emit("update:armed", k)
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
  if (e.key === "Escape") {
    e.preventDefault()
    e.stopPropagation()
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
const refusedText = computed(() => boundText(props.refused, BOUNDS.greeterMessage))
</script>

<template>
  <div class="power" :style="{ '--fade': `${a.ms(CONFIRM_FADE_MS)}ms` }" @keydown="onKey" @pointerdown="armed && armRevert()">
    <Transition name="swap" mode="out-in">
      <div v-if="!armed" key="row" class="row" :style="{ gap: `${a.px(12)}px` }" role="group" aria-label="Power">
        <slot name="lead" />
        <IconButton
          v-for="k in ORDER"
          :key="k"
          :icon="ICON[k]"
          :label="allowed(k) ? LABEL[k] : `${LABEL[k]}: Not available on this system`"
          :disabled="!allowed(k)"
          :force="forceFocus === k ? 'focus' : undefined"
          @activate="press(k)"
        />
      </div>
      <div v-else key="confirm" class="confirm" :style="confirmStyle" role="alertdialog" :aria-label="`${LABEL[armed]} now?`">
        <span class="q" :style="{ fontSize: `${a.px(14)}px`, marginRight: `${a.px(10)}px` }" data-ink :data-ink-color="a.fg" :data-ink-fill="a.controlSolid" :data-ink-fill-alpha="a.controlAlpha">{{ LABEL[armed] }} now?</span>
        <Button ref="cancel" kind="bare" label="Cancel" :force="forceFocus === 'cancel' ? 'focus' : undefined" @activate="emit('update:armed', null)" />
        <Button kind="danger" :label="LABEL[armed]" @activate="confirm" />
      </div>
    </Transition>
    <p v-if="refusedText" class="refused" :style="{ fontSize: `${a.px(13)}px`, color: a.fg }" role="alert">{{ refusedText }}</p>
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
  margin: 8px 0 0;
  max-width: 360px;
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
