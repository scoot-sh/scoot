<script setup lang="ts">
// The auth kit showcase (the `authkit` surface): the component sheet, or a
// direction-C lock or greeter preview built only from the kit. It provides
// the kit's theme (the look plus the access settings) and re-measures the
// text contrast whenever what is drawn changes.
import { nextTick, ref, watch } from "vue"
import { state } from "../../state"
import KitGreeter from "./KitGreeter.vue"
import KitLock from "./KitLock.vue"
import KitSheet from "./KitSheet.vue"
import { authKit } from "./kit"
import { provideAuthTheme } from "./theme"

const a = provideAuthTheme(() => ({ highContrast: authKit.highContrast, textScale: authKit.textScale }))
const view = ref<{ measure: () => Promise<void> } | null>(null)
// Text moves when the state, the look or the output changes: measure after
// the transitions settle (the reveal is 200 ms).
let pending: ReturnType<typeof setTimeout> | null = null
watch(
  () => [JSON.stringify(authKit), state.output, a.value.fg, a.value.bg, a.value.k],
  () => {
    if (pending) clearTimeout(pending)
    pending = setTimeout(() => nextTick(() => view.value?.measure()), 400)
  },
)
</script>

<template>
  <div class="authkit" data-surface="authkit" :style="{ fontFamily: 'var(--font-ui)' }">
    <KitSheet v-if="authKit.view === 'sheet'" ref="view" />
    <KitLock v-else-if="authKit.view === 'lock'" ref="view" />
    <KitGreeter v-else ref="view" />
  </div>
</template>

<style scoped>
.authkit {
  position: absolute;
  inset: 0;
  z-index: 62;
  overflow: hidden;
  user-select: none;
}
</style>
