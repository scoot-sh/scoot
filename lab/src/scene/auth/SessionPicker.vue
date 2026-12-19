<script setup lang="ts">
// The greeter's session picker (brief §1.10): a quiet chip under the field,
// "scoot ▾" in `dim` at 13 px on a 28 px capsule of the surface at 60 %,
// shown only when more than one session is installed (one: nothing, no
// dead control; none: "No sessions installed" in `foreground`, with the
// searched directories in its tooltip). Activating it opens a popup in the
// bar-popup language (8 px pad, rows at radius 8 inset 6, the current one
// on the ladder's selected fill), 160 ms on the look's curve rising 4 px;
// upward when `up`. Up/Down cycles without opening while the chip has
// focus; in the popup they move, Enter picks, Escape closes. Opening up, it
// shows as many rows as fit between the chip and the screen's top inset
// (session-rows.ts, the twin of scootui's
// SessionPickerPainter::popup_rows_within) and scrolls the rest, the cursor
// kept in view: natively a popup past the window's edge would move the
// whole window.
import { computed, nextTick, ref, watch } from "vue"
import { CHIP_HEIGHT, ICON_BUTTON, POPUP_MS, POPUP_RISE, POWER_INSET } from "../../tokens/auth"
import { popupRowsWithin, SESSION_ROW, SESSION_ROW_GAP } from "./session-rows"
import { mix, rgba } from "../../tokens/color"
import { LADDER } from "../../tokens/notify"
import { PAD_COMPACT, ROW_INSET, ROW_RADIUS, RADIUS } from "../../tokens/surface"
import AuthGlyph from "./AuthGlyph.vue"
import { boundText, BOUNDS } from "./text"
import FocusRing from "./FocusRing.vue"
import { useAuthTheme } from "./theme"

const props = withDefaults(
  defineProps<{
    sessions: string[]
    current: number
    open?: boolean
    /** Open upward (the popup would cross the power row). */
    up?: boolean
    /** Pin the chip's keyboard focus ring for the component sheet. */
    forceFocus?: boolean
    searched?: string
    /** "chip": the brief's 28 px quiet chip; "control": a 40 px frosted capsule, at home beside the icon buttons. */
    size?: "chip" | "control"
    /** Which edge the popup lines up with. */
    align?: "left" | "right"
  }>(),
  { open: false, up: false, forceFocus: false, searched: "/usr/share/wayland-sessions, /usr/share/xsessions", size: "chip", align: "left" },
)
const emit = defineEmits<{ "update:current": [i: number]; "update:open": [open: boolean] }>()
const a = useAuthTheme()
const chip = ref<HTMLButtonElement | null>(null)
defineExpose({ focus: () => chip.value?.focus({ focusVisible: true } as FocusOptions) })

const names = computed(() => props.sessions.map((s) => boundText(s, BOUNDS.name) || "Unnamed session"))
const cur = computed(() => Math.max(0, Math.min(names.value.length - 1, Math.floor(props.current) || 0)))
const cursor = ref(cur.value)
watch(
  () => props.open,
  (o) => o && (cursor.value = cur.value),
)
const focusVisible = ref(false)

// The rows that fit above the chip, measured when the popup opens.
const popupEl = ref<HTMLElement | null>(null)
const fit = ref(Infinity)
function measure() {
  const el = chip.value
  if (!props.up || !el) return void (fit.value = Infinity)
  // Layout px from the screen's top (the output, unscaled by the editor's zoom).
  let top = 0
  let at: HTMLElement | null = el
  const screen = el.closest<HTMLElement>(".output")
  while (at && at !== screen) {
    top += at.offsetTop
    at = at.offsetParent as HTMLElement | null
  }
  fit.value = popupRowsWithin(top - a.value.px(POWER_INSET), a.value.px)
}
function keepInView(i: number) {
  popupEl.value?.querySelectorAll<HTMLElement>(".row")[i]?.scrollIntoView?.({ block: "nearest" })
}
watch(
  () => props.open,
  (o) => {
    if (!o) return
    measure()
    nextTick(() => keepInView(cursor.value))
  },
  { immediate: true },
)
watch(cursor, (i) => nextTick(() => keepInView(i)))

function cycle(d: number) {
  const n = names.value.length
  if (n < 2) return
  emit("update:current", (cur.value + d + n) % n)
}
function onKey(e: KeyboardEvent) {
  const n = names.value.length
  if (n < 2) return
  const k = e.key
  if (props.open) {
    if (k === "ArrowDown" || k === "ArrowUp") cursor.value = (cursor.value + (k === "ArrowDown" ? 1 : -1) + n) % n
    else if (k === "Enter" || k === " ") {
      emit("update:current", cursor.value)
      emit("update:open", false)
    } else if (k === "Escape") emit("update:open", false)
    else if (k === "Tab") {
      emit("update:open", false)
      return
    } else return
  } else {
    if (k === "ArrowDown" || k === "ArrowUp") cycle(k === "ArrowDown" ? 1 : -1)
    else if (k === "Enter" || k === " ") emit("update:open", true)
    else return
  }
  e.preventDefault()
  e.stopPropagation()
}
function pick(i: number) {
  emit("update:current", i)
  emit("update:open", false)
  nextTick(() => chip.value?.focus())
}

const chipStyle = computed(() => {
  const A = a.value
  const control = props.size === "control"
  const h = A.px(control ? ICON_BUTTON : CHIP_HEIGHT)
  return {
    height: `${h}px`,
    padding: control ? `0 ${A.px(14)}px 0 ${A.px(18)}px` : `0 ${A.px(10)}px 0 ${A.px(12)}px`,
    borderRadius: `${h / 2}px`,
    fontSize: `${A.px(control ? 14 : 13)}px`,
    gap: `${A.px(control ? 6 : 4)}px`,
    color: names.value.length === 0 || control ? A.fg : A.dim,
    background: control ? A.controlFill : rgba(A.controlSolid, A.hc ? 0.94 : 0.6),
    boxShadow: [`inset 0 0 0 1px ${A.hairline}`, control ? A.highlight : null, control ? A.contact : null].filter(Boolean).join(", "),
  }
})
const popupStyle = computed(() => {
  const A = a.value
  const pad = A.px(PAD_COMPACT)
  const shown = Math.min(names.value.length, fit.value)
  const rows = shown < names.value.length ? { maxHeight: `${2 * pad + shown * A.px(SESSION_ROW) + (shown - 1) * A.px(SESSION_ROW_GAP)}px`, overflowY: "auto" as const } : {}
  return {
    ...rows,
    [props.up ? "bottom" : "top"]: `calc(100% + ${A.px(8)}px)`,
    [props.align === "right" ? "right" : "left"]: "0",
    padding: `${pad}px`,
    borderRadius: `${A.px(RADIUS) + pad / 2}px`,
    background: rgba(A.controlSolid, A.hc ? 0.98 : 0.94),
    color: A.fg,
    boxShadow: [`inset 0 0 0 1px ${A.hairline}`, A.highlight, A.dark ? `0 8px 24px ${rgba("#000000", 0.35)}` : `0 8px 24px ${rgba(A.fg, 0.12)}`].filter(Boolean).join(", "),
    // It rises into place either way it opens.
    "--rise": `${A.px(POPUP_RISE)}px`,
    "--dur": `${A.ms(POPUP_MS)}ms`,
    "--ease": A.reduced ? "ease-out" : A.ease,
  }
})
const rowStyle = (i: number) => {
  const A = a.value
  const bg = i === cur.value ? A.selected : i === cursor.value ? mix(A.controlSolid, A.fg, LADDER.hover) : "transparent"
  return {
    height: `${A.px(32)}px`,
    padding: `0 ${A.px(ROW_INSET + 4)}px`,
    borderRadius: `${A.px(ROW_RADIUS)}px`,
    fontSize: `${A.px(13)}px`,
    background: bg,
    gap: `${A.px(10)}px`,
  }
}
</script>

<template>
  <div v-if="names.length !== 1" class="session" :class="{ reduced: a.reduced }">
    <button
      ref="chip"
      type="button"
      class="chip"
      :style="chipStyle"
      :title="names.length === 0 ? `Searched ${searched}` : `Session: ${names[cur]}`"
      :aria-haspopup="names.length > 1 ? 'listbox' : undefined"
      :aria-expanded="names.length > 1 ? open : undefined"
      :aria-label="names.length === 0 ? 'No sessions installed' : `Session ${names[cur]}`"
      :disabled="names.length === 0"
      data-chain
      @click="names.length > 1 && emit('update:open', !open)"
      @keydown="onKey"
      @focus="(e) => (focusVisible = (e.target as HTMLElement).matches?.(':focus-visible') ?? false)"
      @blur="focusVisible = false"
    >
      <span>{{ names.length === 0 ? "No sessions installed" : names[cur] }}</span>
      <AuthGlyph v-if="names.length > 1" name="chevron" :size="a.px(14)" :stroke="1.6" />
      <FocusRing :visible="forceFocus || focusVisible" :gap="a.controlSolid" :radius="`${a.px(size === 'control' ? ICON_BUTTON : CHIP_HEIGHT) / 2}px`" />
    </button>
    <Transition name="pop" :duration="a.ms(POPUP_MS)">
      <div v-if="open && names.length > 1" ref="popupEl" class="popup" :style="popupStyle" role="listbox" :aria-label="'Sessions'">
        <div
          v-for="(s, i) in names"
          :key="i"
          class="row"
          :style="rowStyle(i)"
          role="option"
          :aria-selected="i === cur"
          @pointerenter="cursor = i"
          @click="pick(i)"
        >
          <span class="name">{{ s }}</span>
          <AuthGlyph v-if="i === cur" name="check" :size="a.px(14)" :stroke="1.8" :style="{ color: a.accent }" />
        </div>
      </div>
    </Transition>
  </div>
</template>

<style scoped>
.session {
  position: relative;
  display: inline-flex;
  flex: none;
}
.chip {
  position: relative;
  display: inline-flex;
  align-items: center;
  border: 0;
  margin: 0;
  font: inherit;
  font-weight: 500;
  white-space: nowrap;
  cursor: pointer;
  outline: none;
}
.chip:disabled {
  cursor: default;
}
.popup {
  position: absolute;
  box-sizing: border-box;
  scrollbar-width: none;
  min-width: 100%;
  width: max-content;
  display: flex;
  flex-direction: column;
  gap: 2px;
  z-index: 5;
}
.popup::-webkit-scrollbar {
  display: none;
}
.row {
  flex: none;
  display: flex;
  align-items: center;
  justify-content: space-between;
  white-space: nowrap;
  cursor: pointer;
}
.name {
  flex: 1;
}
.pop-enter-active {
  transition:
    opacity var(--dur) ease-out,
    translate var(--dur) var(--ease);
}
.pop-leave-active {
  transition: opacity 100ms ease-out;
}
.pop-enter-from {
  opacity: 0;
  translate: 0 var(--rise);
}
.reduced .pop-enter-from {
  translate: 0 0;
}
.pop-leave-to {
  opacity: 0;
}
</style>
