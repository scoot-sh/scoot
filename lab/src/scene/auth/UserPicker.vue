<script setup lang="ts">
// The greeter's user picker (brief §1.9), in the lock screen's grammar:
// who signs in is an avatar and a name on the column, never a card.
//
// - `typed` (the default): a quiet capsule, "Username", so the greeter
//   names nobody.
// - `menu` (a configured list): the chosen user as the lock's row (40 px
//   avatar, the name at 20 px) with a quiet chevron; Down, Enter, Space or
//   a click opens the others in a frosted list under it (the shared
//   surface language: frosted backdrop, rows at radius 8 inset 6, the
//   current one on the ladder's neutral selected fill). Past five rows it
//   scrolls with 24 px fade masks. Up/Down move, letters jump to the next
//   matching name, Enter picks, Escape closes.
// - `avatars` (a configured list of five or fewer): a quiet row of 40 px
//   avatars over the chosen one's name, the chosen avatar at 56 px and
//   ringed; Left/Right (or Up/Down) move, letters jump, Enter goes on.
//
// "Other…" is always last: a "+" tile.
//
// A flagged row's login line draws as fitted to the narrowest row
// (user-rows.ts fitLines, with the browser's text metrics): whole where it
// fits, else its cut line. When two rows would still draw the same line,
// the picker lists nobody and shows the typed name instead, whatever
// `mode` asks for, as scootui's UserPicker does (user-rows.ts useListHold):
// a new list decides afresh, a re-measure keeps a typed name, and an empty
// list always shows the typed name.
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue"
import { AVATAR_SMALL, FIELD_HEIGHT, FIELD_WIDTH, LIST_FADE, USER_NAME_MAX, USER_ROWS_SHOWN } from "../../tokens/auth"
import { contrastRatio, mix, rgba } from "../../tokens/color"
import { LADDER } from "../../tokens/notify"
import { FROSTED, RADIUS, ROW_INSET, ROW_RADIUS } from "../../tokens/surface"
import AuthGlyph from "./AuthGlyph.vue"
import Avatar from "./Avatar.vue"
import FocusRing from "./FocusRing.vue"
import { useAuthTheme } from "./theme"
import { LINE_SIZE } from "./login-line"
import { emWidth, fitLines, OTHER_TITLE, useListHold, userRows, watchFontLoads } from "./user-rows"
import { OTHER_USER, type AuthUser } from "./types"

const props = withDefaults(
  defineProps<{
    /** The listed users. A new array is a new list: the picker decides afresh whether a typed name holds it back, so pass a stable array (a computed or a const), never one built in a template. */
    users: AuthUser[]
    /** The chosen login name (raw: the identity, never the bounded display text); OTHER_USER is "Other…". */
    selected: string | null
    mode?: "typed" | "menu" | "avatars"
    typed?: string
    /** The menu's list is open (v-model:open). */
    open?: boolean
    /** Pin the keyboard focus ring for the component sheet. */
    forceFocus?: boolean
    /** Rows the menu shows before it scrolls. */
    rows?: number
  }>(),
  { mode: "typed", typed: "", open: false, forceFocus: false, rows: USER_ROWS_SHOWN },
)
const emit = defineEmits<{ select: [user: string]; choose: [user: string]; "update:typed": [v: string]; "update:open": [open: boolean] }>()
const a = useAuthTheme()
const root = ref<HTMLElement | null>(null)
defineExpose({ focus: () => root.value?.querySelector<HTMLElement>("[data-chain]")?.focus({ focusVisible: true } as FocusOptions) })

const OTHER = OTHER_USER
// The login line's width as drawn: the browser's text metrics, in the
// picker's font once it is mounted; without a DOM (the SSR tests), one em
// a character, as the native picker fits before its painter measures.
const mounted = ref(false)
// Bumped when a web font finishes loading, so the lines are measured again
// in the face they draw in.
const fontsLoaded = ref(0)
let stopFonts = () => {}
onMounted(() => {
  mounted.value = true
  stopFonts = watchFontLoads(document.fonts, () => fontsLoaded.value++)
})
onBeforeUnmount(() => stopFonts())
let canvas: CanvasRenderingContext2D | null | undefined
function measureLine(): (line: string) => number {
  const size = a.value.px(LINE_SIZE)
  void fontsLoaded.value
  if (typeof document === "undefined") return (l) => emWidth(l, size)
  canvas ??= document.createElement("canvas").getContext("2d")
  const ctx = canvas
  if (!ctx) return (l) => emWidth(l, size)
  const family = mounted.value && root.value ? getComputedStyle(root.value).fontFamily : "sans-serif"
  ctx.font = `400 ${size}px ${family}`
  return (l) => ctx.measureText(l).width
}
/** The rows with their drawn lines, or null when two would draw alike. */
const fitted = computed(() => fitLines(userRows(props.users), a.value.px(USER_NAME_MAX), measureLine()))
/** The list held back: two rows draw alike, or a re-measure came while a name was typed into the held-back list. */
const held = useListHold(
  () => props.users,
  () => fitted.value,
  () => props.typed,
)
/** The mode drawn: typed while the list is held back. */
const shownMode = computed(() => (props.mode === "typed" || held.value ? "typed" : props.mode))
const entries = computed(() => {
  // One row per login (user-rows.ts drops a repeated login, first wins).
  const byLogin = new Map<string, AuthUser>()
  for (const u of props.users) if (!byLogin.has(u.user)) byLogin.set(u.user, u)
  const rows = (fitted.value ?? []).map((r) => ({
    ...r,
    // The identity is the raw login; bounded text is for display only.
    key: r.user,
    user: byLogin.get(r.user)! as AuthUser | null,
  }))
  return [...rows, { key: OTHER, user: null as AuthUser | null, title: OTHER_TITLE, sub: "", cut: "", line: "" }]
})
const index = computed(() => Math.max(0, entries.value.findIndex((e) => e.key === props.selected)))
const chosen = computed(() => entries.value[index.value]!)
const cursor = ref(index.value)
watch(
  () => props.open,
  (o) => o && (cursor.value = index.value),
)
const focusVisible = ref(false)
let ids = 0
const listId = `users-${++ids}-${Math.random().toString(36).slice(2, 8)}`
const onFocus = (e: FocusEvent) => (focusVisible.value = (e.target as HTMLElement).matches?.(":focus-visible") ?? false)

function typeAhead(ch: string, from: number): number | null {
  const n = entries.value.length
  const c = ch.toLocaleLowerCase()
  for (let s = 1; s <= n; s++) {
    const e = entries.value[(from + s) % n]!
    if (e.user && e.title.toLocaleLowerCase().startsWith(c)) return (from + s) % n
  }
  return null
}
const letter = (e: KeyboardEvent) => [...e.key].length === 1 && /\p{L}/u.test(e.key) && !e.ctrlKey && !e.metaKey && !e.altKey

// --- menu ----------------------------------------------------------------------
function onMenuKey(e: KeyboardEvent) {
  const n = entries.value.length
  if (props.open) {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") cursor.value = (cursor.value + (e.key === "ArrowDown" ? 1 : -1) + n) % n
    else if (e.key === "Enter" || e.key === " ") pick(cursor.value)
    else if (e.key === "Escape") emit("update:open", false)
    else if (e.key === "Tab") return emit("update:open", false)
    else if (letter(e)) cursor.value = typeAhead(e.key, cursor.value) ?? cursor.value
    else return
  } else {
    if (e.key === "ArrowDown" || e.key === "Enter" || e.key === " ") emit("update:open", true)
    else if (letter(e)) {
      const i = typeAhead(e.key, index.value)
      if (i !== null) emit("select", entries.value[i]!.key)
    } else return
  }
  e.preventDefault()
  e.stopPropagation()
}
function pick(i: number) {
  emit("select", entries.value[i]!.key)
  emit("update:open", false)
  emit("choose", entries.value[i]!.key)
}
const row = computed(() => a.value.px(48))
const inset = computed(() => a.value.px(ROW_INSET))
const shown = computed(() => Math.min(entries.value.length, Math.max(1, props.rows)))
const viewH = computed(() => shown.value * row.value)
const scrolls = computed(() => entries.value.length > shown.value)
const listEl = ref<HTMLElement | null>(null)
const scrollTop = ref(0)
watch([cursor, () => props.open], () => {
  const top = cursor.value * row.value
  if (top < scrollTop.value) scrollTop.value = top
  else if (top + row.value > scrollTop.value + viewH.value) scrollTop.value = top + row.value - viewH.value
  nextTick(() => listEl.value && (listEl.value.scrollTop = scrollTop.value))
})
const popStyle = computed(() => {
  const A = a.value
  const blur = A.reduced || A.hc ? undefined : `blur(${FROSTED.blur}px) saturate(1.3)`
  return {
    width: `${A.px(FIELD_WIDTH)}px`,
    padding: `${inset.value}px`,
    borderRadius: `${A.px(RADIUS) + inset.value}px`,
    background: A.controlFill,
    backdropFilter: blur,
    WebkitBackdropFilter: blur,
    boxShadow: [`inset 0 0 0 1px ${A.hairline}`, A.highlight, A.dark ? `0 12px 32px ${rgba("#000000", 0.35)}` : `0 12px 32px ${rgba(A.fg, 0.12)}`].filter(Boolean).join(", "),
  }
})
const maskStyle = computed(() => {
  if (!scrolls.value) return {}
  const f = a.value.px(LIST_FADE)
  const top = scrollTop.value > 0 ? `transparent 0, #000 ${f}px` : "#000 0"
  const atEnd = scrollTop.value + viewH.value >= entries.value.length * row.value - 1
  const bottom = atEnd ? "#000 100%" : `#000 calc(100% - ${f}px), transparent 100%`
  const m = `linear-gradient(180deg, ${top}, ${bottom})`
  return { maskImage: m, WebkitMaskImage: m }
})
function rowFill(i: number): string | null {
  const A = a.value
  return i === index.value ? A.selected : i === cursor.value ? mix(A.controlSolid, A.fg, LADDER.hover) : null
}
function rowStyle(i: number) {
  const A = a.value
  return { height: `${row.value}px`, padding: `0 ${A.px(10)}px`, borderRadius: `${A.px(ROW_RADIUS)}px`, gap: `${A.px(12)}px`, background: rowFill(i) ?? "transparent" }
}
/** A row's second line: dim, unless the chosen or hovered row's fill takes it under 4.5:1 (then foreground). */
function subInk(i: number): string {
  const A = a.value
  const fill = rowFill(i)
  return fill && contrastRatio(A.dim, fill) < 4.5 ? A.fg : A.dim
}

// --- avatars ---------------------------------------------------------------------
function onAvatarsKey(e: KeyboardEvent) {
  const n = entries.value.length
  const d = e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : e.key === "ArrowLeft" || e.key === "ArrowUp" ? -1 : 0
  if (d) emit("select", entries.value[(index.value + d + n) % n]!.key)
  else if (e.key === "Enter" || e.key === " ") emit("choose", chosen.value.key)
  else if (letter(e)) {
    const i = typeAhead(e.key, index.value)
    if (i !== null) emit("select", entries.value[i]!.key)
  } else return
  e.preventDefault()
  e.stopPropagation()
}
const BIG = 56
function ringFor(selected: boolean) {
  const A = a.value
  if (!selected) return "none"
  // The chosen face is ringed in the look's ink; keyboard focus turns it into the focus ring.
  const tone = focusVisible.value || props.forceFocus ? A.accent : rgba(A.fg, 0.75)
  return A.ring(tone, "transparent").join(", ")
}

// --- typed -----------------------------------------------------------------------
const inputFocus = ref(false)
const inputStyle = computed(() => {
  const A = a.value
  const h = A.px(FIELD_HEIGHT)
  return {
    width: `${A.px(FIELD_WIDTH)}px`,
    height: `${h}px`,
    borderRadius: `${h / 2}px`,
    padding: `0 ${Math.round(h * 0.42)}px`,
    fontSize: `${A.px(15)}px`,
    color: A.fg,
    background: inputFocus.value || props.typed ? A.fieldFill : A.fieldRest,
    boxShadow: [`inset 0 0 0 1px ${inputFocus.value || props.forceFocus ? "transparent" : A.hairline}`, A.highlight].filter(Boolean).join(", "),
    "--ph": A.fg,
  }
})
</script>

<template>
  <div ref="root" class="picker" :class="[`picker-${shownMode}`, { reduced: a.reduced }]">
    <template v-if="shownMode === 'typed'">
      <input
        class="name-input"
        :style="inputStyle"
        :value="typed"
        placeholder="Username"
        aria-label="Username"
        autocomplete="username"
        autocapitalize="off"
        spellcheck="false"
        maxlength="32"
        data-chain
        @input="emit('update:typed', ($event.target as HTMLInputElement).value)"
        @keydown.enter.prevent="typed.trim() && emit('choose', typed.trim())"
        @focus="inputFocus = true"
        @blur="inputFocus = false"
      />
      <FocusRing :visible="forceFocus || inputFocus" :gap="a.fieldFill" :radius="`${a.px(FIELD_HEIGHT) / 2}px`" />
    </template>

    <template v-else-if="shownMode === 'menu'">
      <button
        type="button"
        class="who"
        :style="{ gap: `${a.px(12)}px`, padding: `${a.px(4)}px ${a.px(12)}px ${a.px(4)}px ${a.px(4)}px`, margin: `-${a.px(4)}px` }"
        role="combobox"
        aria-haspopup="listbox"
        :aria-expanded="open"
        :aria-controls="open ? listId : undefined"
        :aria-activedescendant="open ? `${listId}-${cursor}` : undefined"
        :aria-label="chosen.sub ? `User ${chosen.title} (${chosen.sub})` : `User ${chosen.title}`"
        data-chain
        data-user-picker
        @click="emit('update:open', !open)"
        @keydown="onMenuKey"
        @focus="onFocus"
        @blur="focusVisible = false"
      >
        <Avatar v-if="chosen.user" :user="chosen.user" :size="AVATAR_SMALL" />
        <span v-else class="plus" :style="{ width: `${a.px(AVATAR_SMALL)}px`, height: `${a.px(AVATAR_SMALL)}px`, color: a.fg, boxShadow: `inset 0 0 0 1px ${a.hairline}`, background: a.controlFill }"><AuthGlyph name="plus" :size="a.px(18)" /></span>
        <!-- The login line shows here whenever the menu row shows it (a look-alike), so the closed row is never the ambiguous one.
             In the foreground ink: the backdrop's scrim is solved for it, and dim falls under 4.5:1 there. -->
        <span class="who-text" :style="{ maxWidth: `${a.px(USER_NAME_MAX)}px` }">
          <span class="name" :style="{ fontSize: `${a.px(20)}px`, lineHeight: chosen.sub ? `${a.px(24)}px` : undefined, color: a.fg }" data-ink :data-ink-color="a.fg">{{ chosen.title }}</span>
          <span v-if="chosen.sub" class="sub" :style="{ fontSize: `${a.px(LINE_SIZE)}px`, lineHeight: `${a.px(15)}px`, color: a.fg }" data-ink :data-ink-color="a.fg">{{ chosen.line }}</span>
        </span>
        <span class="chev" :style="{ color: a.fg, transform: open && !a.reduced ? 'rotate(180deg)' : 'none' }"><AuthGlyph name="chevron" :size="a.px(16)" :stroke="1.7" /></span>
        <FocusRing :visible="forceFocus || focusVisible" gap="transparent" :radius="`${a.px(AVATAR_SMALL + 8) / 2}px`" />
      </button>
      <Transition name="pop" :duration="a.ms(160)">
        <div v-if="open" class="pop" :style="[popStyle, { top: `calc(100% + ${a.px(12)}px)`, '--rise': `${a.px(4)}px`, '--dur': `${a.ms(160)}ms`, '--ease': a.ease }]">
          <div :id="listId" ref="listEl" class="list" :style="{ height: `${viewH}px`, ...maskStyle }" role="listbox" aria-label="Users" @scroll="scrollTop = ($event.target as HTMLElement).scrollTop">
            <div v-for="(e, i) in entries" :id="`${listId}-${i}`" :key="e.key" class="row" :style="rowStyle(i)" role="option" :aria-selected="i === index" @pointerenter="cursor = i" @click="pick(i)">
              <Avatar v-if="e.user" :user="e.user" :size="32" />
              <span v-else class="plus" :style="{ width: `${a.px(32)}px`, height: `${a.px(32)}px`, color: a.fg, boxShadow: `inset 0 0 0 1px ${a.hairline}` }"><AuthGlyph name="plus" :size="a.px(16)" /></span>
              <span class="names">
                <span class="title" :style="{ fontSize: `${a.px(15)}px`, color: a.fg }">{{ e.title }}</span>
                <span v-if="e.sub" class="sub" :style="{ fontSize: `${a.px(LINE_SIZE)}px`, color: subInk(i) }">{{ e.line }}</span>
              </span>
              <AuthGlyph v-if="i === index" name="check" :size="a.px(16)" :stroke="1.8" :style="{ color: a.accent }" />
            </div>
          </div>
        </div>
      </Transition>
    </template>

    <template v-else>
      <div
        class="faces"
        role="listbox"
        aria-label="Users"
        aria-orientation="horizontal"
        :aria-activedescendant="`${listId}-${index}`"
        tabindex="0"
        data-chain
        data-user-picker
        :style="{ gap: `${a.px(14)}px`, height: `${a.px(BIG)}px` }"
        @keydown="onAvatarsKey"
        @focus="onFocus"
        @blur="focusVisible = false"
      >
        <span
          v-for="(e, i) in entries"
          :id="`${listId}-${i}`"
          :key="e.key"
          class="face"
          role="option"
          :aria-selected="i === index"
          :aria-label="e.user ? undefined : e.title"
          :title="e.title"
          :style="{ boxShadow: ringFor(i === index), opacity: i === index ? 1 : 0.82 }"
          @click="emit('select', e.key)"
        >
          <!-- A user's face is named by its avatar (an img with the user's name); the other entry by its title. -->
          <Avatar v-if="e.user" :user="e.user" :size="i === index ? BIG : AVATAR_SMALL" />
          <span v-else class="plus" aria-hidden="true" :style="{ width: `${a.px(i === index ? BIG : AVATAR_SMALL)}px`, height: `${a.px(i === index ? BIG : AVATAR_SMALL)}px`, color: a.fg, boxShadow: `inset 0 0 0 1px ${a.hairline}`, background: a.controlFill }"><AuthGlyph name="plus" :size="a.px(18)" /></span>
        </span>
        <!-- Keyboard focus: the shared ring around the whole row, besides the chosen face's accent ring. -->
        <FocusRing :visible="forceFocus || focusVisible" gap="transparent" :radius="`${a.px(BIG + 12) / 2}px`" class="row-ring" :style="{ inset: `-${a.px(6)}px` }" />
      </div>
      <span class="name chosen-name" :style="{ fontSize: `${a.px(20)}px`, color: a.fg, marginTop: `${a.px(14)}px` }" data-ink :data-ink-color="a.fg">{{ chosen.title }}</span>
      <span v-if="chosen.sub" class="sub" :style="{ fontSize: `${a.px(LINE_SIZE)}px`, color: a.fg, marginTop: `${a.px(2)}px` }" data-ink :data-ink-color="a.fg">{{ chosen.line }}</span>
    </template>
  </div>
</template>

<style scoped>
.picker {
  position: relative;
  display: flex;
  flex-direction: column;
  align-items: flex-start;
}
.name-input {
  display: block;
  border: 0;
  outline: none;
  font: inherit;
  box-sizing: border-box;
  letter-spacing: -0.005em;
}
.name-input::placeholder {
  color: var(--ph);
  opacity: 0.7;
}
.who {
  position: relative;
  display: inline-flex;
  align-items: center;
  border: 0;
  background: transparent;
  font: inherit;
  cursor: pointer;
  outline: none;
  border-radius: 999px;
}
.name {
  font-weight: 500;
  letter-spacing: -0.01em;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.who-text {
  display: flex;
  flex-direction: column;
  align-items: flex-start;
  min-width: 0;
}
.who-text .name {
  max-width: 100%;
}
.chev {
  display: grid;
  opacity: 0.7;
  transition: transform 160ms ease-out;
}
.plus {
  display: grid;
  place-items: center;
  border-radius: 50%;
  flex: none;
}
.pop {
  position: absolute;
  left: 0;
  z-index: 5;
}
.list {
  overflow-y: auto;
  scrollbar-width: none;
}
.list::-webkit-scrollbar {
  display: none;
}
.row {
  display: flex;
  align-items: center;
  cursor: pointer;
}
.names {
  display: flex;
  flex-direction: column;
  min-width: 0;
  flex: 1;
}
.title {
  font-weight: 500;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.sub {
  max-width: 100%;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.faces {
  position: relative;
  display: flex;
  align-items: center;
  outline: none;
}
.face {
  display: grid;
  border-radius: 50%;
  cursor: pointer;
  transition: opacity 120ms ease-out;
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
  translate: 0 calc(-1 * var(--rise));
}
.pop-leave-to {
  opacity: 0;
}
/* Reduced motion: no chevron turn, no rise; the list only fades. */
.reduced .chev {
  transition: none;
}
.reduced .pop-enter-from {
  translate: 0 0;
}
</style>
