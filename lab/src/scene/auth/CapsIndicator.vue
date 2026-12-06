<script setup lang="ts">
// Caps Lock in the password field's trailing slot: the ⇪ glyph, 16 px, in
// `foreground` (a warning, not an error: never `urgent`, never color
// alone; the field's message row says "Caps Lock is on" beside it). It
// appears at once (information, not motion) and fades out over 120 ms,
// ease-out cubic (scootui's FieldClock).
import { SLOT_GLYPH, MESSAGE_OUT_MS } from "../../tokens/auth"
import AuthGlyph from "./AuthGlyph.vue"
import { useAuthTheme } from "./theme"

defineProps<{ on: boolean }>()
const a = useAuthTheme()
</script>

<template>
  <Transition :duration="{ enter: 0, leave: MESSAGE_OUT_MS }" name="caps">
    <span v-if="on" class="caps" role="img" aria-label="Caps Lock is on" title="Caps Lock is on" :style="{ color: a.fg, width: `${a.px(SLOT_GLYPH)}px`, '--e': a.easeOut }">
      <AuthGlyph name="caps" :size="a.px(SLOT_GLYPH)" :stroke="1.6" />
    </span>
  </Transition>
</template>

<style scoped>
.caps {
  display: grid;
  place-items: center;
  flex: none;
}
.caps-leave-active {
  transition: opacity 120ms var(--e);
}
.caps-leave-to {
  opacity: 0;
}
</style>
