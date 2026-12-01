<script setup lang="ts">
// A user's avatar: a circle, 64 px for the chosen user and 40 in a list.
// Their picture (AccountsService's icon, scaled once and cropped to the
// circle), else an initials tile in the user's own color: "one app, one
// color" becomes "one user, one color" (app_color over the login name),
// the first grapheme of the full name (first and last for "First Last"),
// Inter 600 at 40 % of the diameter, in the ink app_color found for it.
// A picture that fails to load falls back to the tile.
import { computed, ref, watch } from "vue"
import { appColor } from "../../tokens/app-color"
import { AVATAR, INITIALS_PCT } from "../../tokens/auth"
import { boundText, BOUNDS } from "./text"
import { useAuthTheme } from "./theme"
import type { AuthUser } from "./types"

const props = withDefaults(defineProps<{ user: AuthUser; size?: number }>(), { size: AVATAR })
const a = useAuthTheme()
const failed = ref(false)
watch(
  () => props.user.picture,
  () => (failed.value = false),
)

function graphemes(s: string): string[] {
  const Seg = (Intl as unknown as { Segmenter?: new (l?: string, o?: { granularity: string }) => { segment(s: string): Iterable<{ segment: string }> } }).Segmenter
  return Seg ? [...new Seg(undefined, { granularity: "grapheme" }).segment(s)].map((x) => x.segment) : [...s]
}

/** "Alex Rivera" → "AR", "ada" → "A", "" → "?". */
const initials = computed(() => {
  const name = boundText(props.user.name || props.user.user, BOUNDS.name)
  const words = name.split(" ").filter(Boolean)
  const first = words[0] ? graphemes(words[0])[0] : undefined
  const last = words.length > 1 ? graphemes(words[words.length - 1]!)[0] : undefined
  return ((first ?? "?") + (last ?? "")).toLocaleUpperCase()
})
const color = computed(() => appColor(props.user.user || props.user.name || "?", a.value.surface, a.value.fg) ?? { fill: a.value.selected, ink: a.value.fg })
const d = computed(() => a.value.px(props.size))
const style = computed(() => ({
  width: `${d.value}px`,
  height: `${d.value}px`,
  background: color.value.fill,
  color: color.value.ink,
  fontSize: `${Math.round((d.value * INITIALS_PCT) / 100)}px`,
  boxShadow: `inset 0 0 0 1px ${a.value.hairline}, ${a.value.contact}`,
}))
const showPicture = computed(() => !!props.user.picture && !failed.value)
</script>

<template>
  <span class="avatar" :style="style" role="img" :aria-label="boundText(user.name || user.user, BOUNDS.name)">
    <img v-if="showPicture" :src="user.picture!" alt="" draggable="false" @error="failed = true" />
    <span v-else class="initials" aria-hidden="true">{{ initials }}</span>
  </span>
</template>

<style scoped>
.avatar {
  position: relative;
  display: grid;
  place-items: center;
  flex: none;
  border-radius: 50%;
  overflow: hidden;
  font-weight: 600;
  letter-spacing: -0.01em;
  line-height: 1;
}
img {
  width: 100%;
  height: 100%;
  object-fit: cover;
  display: block;
}
</style>
