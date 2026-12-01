<script setup lang="ts">
// Suspend, Restart and Shut down (ux-brief §1.11): 40 px frosted icon
// buttons, bottom-right, 12 px apart. Suspend has no confirm. Restart and
// Shut down replace the row in place with an inline confirm, "Shut down
// now?" [Cancel] [Shut down], Cancel focused; no countdown, and 10 s
// without input reverts to the row (it never acts on its own).
//
// A placeholder for scootui's "power action buttons with confirm" (pending).
import type { GreetConfirm, GreetPower } from "../../greet"
import { CONFIRM_TEXT, GREET_POWER, POWER_LABEL } from "../../greet"
import { PATH } from "./icons"

defineProps<{ confirm: GreetConfirm | null }>()
const ICON: Record<GreetPower, string> = { suspend: PATH.sleep, restart: PATH.restart, poweroff: PATH.power }
</script>

<template>
  <div class="gpower" role="group" aria-label="Power" data-greet-power>
    <template v-if="confirm">
      <span class="q">{{ CONFIRM_TEXT[confirm] }}</span>
      <button type="button" class="btn cancel" data-focused>Cancel</button>
      <button type="button" class="btn danger" :data-greet-confirm="confirm">{{ POWER_LABEL[confirm] }}</button>
    </template>
    <template v-else>
      <button v-for="a in GREET_POWER" :key="a" type="button" class="icon" :aria-label="POWER_LABEL[a]" :title="POWER_LABEL[a]">
        <svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true"><path :d="ICON[a]" fill="currentColor" /></svg>
      </button>
    </template>
  </div>
</template>

<style scoped>
.gpower {
  display: flex;
  gap: 12px;
  align-items: center;
}
.icon {
  all: unset;
  width: 40px;
  height: 40px;
  border-radius: 50%;
  display: grid;
  place-items: center;
  color: var(--g-fg);
  background: var(--g-panel-a);
  backdrop-filter: blur(var(--g-blur));
  box-shadow:
    var(--g-lit),
    inset 0 0 0 1px var(--g-hairline);
}
.q {
  font-size: 15px;
  font-weight: 500;
  color: var(--g-fg);
  text-shadow: var(--g-on-wall);
  margin-right: 4px;
}
.btn {
  all: unset;
  box-sizing: border-box;
  height: 36px;
  padding: 0 16px;
  border-radius: 7px;
  font-size: 14px;
  font-weight: 500;
  display: inline-flex;
  align-items: center;
}
.cancel {
  background: var(--g-panel-a);
  backdrop-filter: blur(var(--g-blur));
  color: var(--g-fg);
  box-shadow:
    inset 0 0 0 1px var(--g-hairline),
    0 0 0 2px var(--g-halo),
    0 0 0 4px var(--g-accent),
    0 0 0 5px var(--g-halo);
}
.danger {
  background: var(--g-urgent);
  color: var(--g-urgent-fg);
}
</style>
