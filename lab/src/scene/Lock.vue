<script setup lang="ts">
// The lock screen: scootlock's design (gap:scootlock, ./lock/LockScreen.vue)
// in aspirational mode, the swaylock-effects lock that ships today
// (./lock/Swaylock.vue) in native mode.
import LockScreen from "./lock/LockScreen.vue"
import Swaylock from "./lock/Swaylock.vue"
import { useTheme } from "./theme"

const t = useTheme()
</script>

<template>
  <LockScreen v-if="t.fx('scootlock')" />
  <Swaylock v-else />
</template>
