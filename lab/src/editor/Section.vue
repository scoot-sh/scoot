<script setup lang="ts">
defineProps<{ title: string; note?: string }>()
</script>

<template>
  <section class="sec" role="region" :aria-label="title">
    <header>
      <h3>{{ title }}</h3>
      <p v-if="note">{{ note }}</p>
    </header>
    <div class="sec-body"><slot /></div>
  </section>
</template>

<style scoped>
.sec {
  background: var(--lab-2);
  border-radius: 20px;
  padding: 18px 18px 20px;
}
header {
  margin-bottom: 14px;
}
h3 {
  margin: 0;
  font-size: 15px;
  font-weight: 620;
  letter-spacing: -0.01em;
}
p {
  margin: 4px 0 0;
  color: var(--lab-dim);
  font-size: 13px;
  line-height: 1.5;
}
.sec-body {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 14px 12px;
}
.sec-body > :deep(.wide) {
  grid-column: 1 / -1;
}
</style>
