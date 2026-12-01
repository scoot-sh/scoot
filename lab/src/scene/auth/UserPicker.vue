<script setup lang="ts">
// The greeter's user picker (brief §1.9). By default a typed name only:
// a quiet capsule, "Username", so the greeter names nobody. With a
// configured list (opt-in): a frosted panel of 56 px rows, a 40 px avatar
// and the full name (the login name under it in `dim` only when two users
// share a full name); the chosen row takes the ladder's selected fill and
// the user's own hue washed across its left, as the launcher's selected
// row does. Past five rows it scrolls, with 24 px fade masks at a clipped
// edge. "Other…" is always the last row. Up/Down move, letters jump to the
// next matching name, Enter chooses.
import { computed, nextTick, ref, watch } from "vue"
import { appColor, rowWash } from "../../tokens/app-color"
import { AVATAR_SMALL, FIELD_HEIGHT, FIELD_WIDTH, LIST_FADE, USER_ROW, USER_ROWS_SHOWN } from "../../tokens/auth"
import { mix, rgba } from "../../tokens/color"
import { LADDER } from "../../tokens/notify"
import { ROW_INSET, ROW_RADIUS, RADIUS, WASH_REACH_PCT } from "../../tokens/surface"
import AuthGlyph from "./AuthGlyph.vue"
import { boundText, BOUNDS } from "./text"
import Avatar from "./Avatar.vue"
import FocusRing from "./FocusRing.vue"
import { useAuthTheme } from "./theme"
import type { AuthUser } from "./types"

const props = withDefaults(
  defineProps<{
    users: AuthUser[]
    /** The chosen login name; "" is "Other…". */
    selected: string | null
    /** "typed" (the default: a name field) or "list" (a configured list). */
    mode?: "typed" | "list"
    typed?: string
    /** Pin the list's keyboard focus ring for the component sheet. */
    forceFocus?: boolean
    /** Rows shown before the list scrolls. */
    rows?: number
  }>(),
  { mode: "typed", typed: "", forceFocus: false, rows: USER_ROWS_SHOWN },
)
const emit = defineEmits<{ select: [user: string]; choose: [user: string]; "update:typed": [v: string] }>()
const a = useAuthTheme()
const list = ref<HTMLElement | null>(null)
const input = ref<HTMLInputElement | null>(null)
defineExpose({ focus: () => (props.mode === "list" ? list.value?.focus({ focusVisible: true } as FocusOptions) : input.value?.focus()) })

const OTHER = ""
const entries = computed(() => {
  const names = props.users.map((u) => boundText(u.name, BOUNDS.name))
  const dupes = new Set(names.filter((n, i) => n && names.indexOf(n) !== i))
  const rows = props.users.map((u, i) => ({
    key: boundText(u.user, BOUNDS.name),
    user: u,
    title: names[i] || boundText(u.user, BOUNDS.name),
    sub: !names[i] || dupes.has(names[i]!) ? boundText(u.user, BOUNDS.name) : "",
  }))
  return [...rows, { key: OTHER, user: null as AuthUser | null, title: "Other…", sub: "" }]
})
const index = computed(() => Math.max(0, entries.value.findIndex((e) => e.key === props.selected)))
const W = computed(() => a.value.px(FIELD_WIDTH))
const row = computed(() => a.value.px(USER_ROW))
const inset = computed(() => a.value.px(ROW_INSET))
const shown = computed(() => Math.min(entries.value.length, Math.max(1, props.rows)))
const viewH = computed(() => shown.value * row.value)
const scrolls = computed(() => entries.value.length > shown.value)
const scrollTop = ref(0)
const focusVisible = ref(false)

// Keep the chosen row in view.
watch(
  [index, shown],
  () => {
    const top = index.value * row.value
    if (top < scrollTop.value) scrollTop.value = top
    else if (top + row.value > scrollTop.value + viewH.value) scrollTop.value = top + row.value - viewH.value
    nextTick(() => list.value && (list.value.scrollTop = scrollTop.value))
  },
  { immediate: true },
)

function move(d: number) {
  const n = entries.value.length
  emit("select", entries.value[(index.value + d + n) % n]!.key)
}
function typeAhead(ch: string) {
  const n = entries.value.length
  const c = ch.toLocaleLowerCase()
  for (let s = 1; s <= n; s++) {
    const e = entries.value[(index.value + s) % n]!
    if (e.user && e.title.toLocaleLowerCase().startsWith(c)) return emit("select", e.key)
  }
}
function onKey(e: KeyboardEvent) {
  if (e.key === "ArrowDown" || e.key === "ArrowUp") move(e.key === "ArrowDown" ? 1 : -1)
  else if (e.key === "Home") emit("select", entries.value[0]!.key)
  else if (e.key === "End") emit("select", OTHER)
  else if (e.key === "Enter" || e.key === " ") emit("choose", entries.value[index.value]!.key)
  else if ([...e.key].length === 1 && /\p{L}/u.test(e.key) && !e.ctrlKey && !e.metaKey && !e.altKey) typeAhead(e.key)
  else return
  e.preventDefault()
  e.stopPropagation()
}

const panelStyle = computed(() => {
  const A = a.value
  return {
    width: `${W.value}px`,
    padding: `${inset.value}px`,
    borderRadius: `${A.px(RADIUS) + inset.value}px`,
    background: A.controlFill,
    boxShadow: [`inset 0 0 0 1px ${A.hairline}`, A.highlight, A.contact].filter(Boolean).join(", "),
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
function rowStyle(i: number) {
  const A = a.value
  const e = entries.value[i]!
  const style: Record<string, string> = {
    height: `${row.value}px`,
    padding: `0 ${A.px(10)}px`,
    borderRadius: `${A.px(ROW_RADIUS)}px`,
    gap: `${A.px(12)}px`,
  }
  if (i === index.value) {
    const width = W.value - 2 * inset.value
    const color = e.user ? appColor(e.user.user, A.surface, A.fg) : null
    const wash = rowWash(color, A.selected, A.fg, width, A.px(10 + 40 + 12))
    style.background = wash
      ? `linear-gradient(90deg, ${rgba(wash.color, wash.alpha / 255)} 0, ${rgba(wash.color, 0)} ${WASH_REACH_PCT}%), ${A.selected}`
      : A.selected
  }
  return style
}
const inputStyle = computed(() => {
  const A = a.value
  const h = A.px(FIELD_HEIGHT)
  return {
    width: `${W.value}px`,
    height: `${h}px`,
    borderRadius: `${h / 2}px`,
    padding: `0 ${Math.round(h * 0.42)}px`,
    fontSize: `${A.px(15)}px`,
    color: A.fg,
    background: A.fieldFill,
    boxShadow: [`inset 0 0 0 1px ${A.hairline}`, A.highlight, A.contact].filter(Boolean).join(", "),
    "--ph": A.dim,
  }
})
const inputFocus = ref(false)
</script>

<template>
  <div v-if="mode === 'typed'" class="typed">
    <input
      ref="input"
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
    <FocusRing :visible="forceFocus || inputFocus" :gap="a.fieldSolid" :radius="`${a.px(FIELD_HEIGHT) / 2}px`" />
  </div>
  <div v-else class="panel" :style="panelStyle">
    <div
      ref="list"
      class="list"
      :style="{ height: `${viewH}px`, ...maskStyle }"
      role="listbox"
      aria-label="Users"
      :aria-activedescendant="`user-${index}`"
      tabindex="0"
      data-chain
      @keydown="onKey"
      @scroll="scrollTop = ($event.target as HTMLElement).scrollTop"
      @focus="(e) => (focusVisible = (e.target as HTMLElement).matches?.(':focus-visible') ?? false)"
      @blur="focusVisible = false"
    >
      <div
        v-for="(e, i) in entries"
        :id="`user-${i}`"
        :key="e.key || '(other)'"
        class="row"
        :style="rowStyle(i)"
        role="option"
        :aria-selected="i === index"
        @click="emit('select', e.key)"
        @dblclick="emit('choose', e.key)"
      >
        <Avatar v-if="e.user" :user="e.user" :size="AVATAR_SMALL" />
        <span v-else class="other" :style="{ width: `${a.px(AVATAR_SMALL)}px`, height: `${a.px(AVATAR_SMALL)}px`, color: a.fg, boxShadow: `inset 0 0 0 1px ${a.hairline}`, background: mix(a.controlSolid, a.fg, LADDER.hover) }">
          <AuthGlyph name="plus" :size="a.px(18)" />
        </span>
        <span class="names">
          <span class="title" :style="{ fontSize: `${a.px(e.user ? 16 : 15)}px`, color: a.fg }">{{ e.title }}</span>
          <span v-if="e.sub" class="sub" :style="{ fontSize: `${a.px(12)}px`, color: a.dim }">{{ e.sub }}</span>
        </span>
        <AuthGlyph v-if="i === index && e.user" name="check" :size="a.px(16)" :stroke="1.8" :style="{ color: a.fg, opacity: 0.8 }" />
      </div>
    </div>
    <FocusRing :visible="forceFocus || focusVisible" :gap="a.controlSolid" :radius="`${a.px(RADIUS) + inset}px`" />
  </div>
</template>

<style scoped>
.typed,
.panel {
  position: relative;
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
  opacity: 1;
}
.list {
  position: relative;
  overflow-y: auto;
  scrollbar-width: none;
  outline: none;
}
.list::-webkit-scrollbar {
  display: none;
}
.row {
  display: flex;
  align-items: center;
  cursor: pointer;
}
.other {
  display: grid;
  place-items: center;
  border-radius: 50%;
  flex: none;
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
  letter-spacing: -0.01em;
}
.sub {
  white-space: nowrap;
}
</style>
