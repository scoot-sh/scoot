<script setup lang="ts">
// A GTK chat client (Fractal-like): rooms with letter avatars in a sidebar,
// a conversation of bubbles, and a composer. Avatars take a per-person
// OKLCH hue (as the shared app color does for apps); the own bubbles take the
// accent.
import { computed } from "vue"
import { oklchToHex } from "../../tokens/color"
import { useTheme } from "../theme"
import { G } from "./glyphs"
import Glyph from "./Glyph.vue"

const props = defineProps<{ kind: string; focused: boolean; w: number; h: number; title: string }>()
const t = useTheme()
const showSide = computed(() => props.w >= 560)
const light = computed(() => t.value.r.polarity === "light")
function hue(name: string): string {
  let h = 0
  for (const ch of name) h = (h * 31 + ch.charCodeAt(0)) >>> 0
  return oklchToHex({ l: light.value ? 0.62 : 0.72, c: 0.12, h: h % 360 })
}
const ROOMS = [
  { n: "scoot", last: "Ines: the ring clamps at gap/2", unread: 3, on: true },
  { n: "Mira Okonedo", last: "photos from the hut ↑" },
  { n: "wayland-dev", last: "ext-workspace landed", unread: 12 },
  { n: "Halden", last: "see you thursday" },
  { n: "design", last: "Linen v2 is up" },
]
const MSGS = [
  { who: "Ines Varga", text: "Pushed the column minimap. It only redraws on focus or scroll." },
  { who: "Ines Varga", text: "Bar idles at 0 % CPU on the test box." },
  { who: "me", text: "Nice. Does it follow the look's accent?" },
  { who: "Kofi Mensah", text: "It does, and the agent ring uses its own color so you can tell them apart." },
  { who: "me", text: "Shipping it with the new looks then 🚀" },
]
</script>

<template>
  <div class="chat" :style="{ fontFamily: 'var(--font-sans)', fontSize: 'var(--app-size)' }">
    <aside v-if="showSide" class="side">
      <div class="side-head"><span>Chats</span><Glyph :d="G.plus" :size="16" class="soft" /></div>
      <div v-for="r in ROOMS" :key="r.n" class="room" :data-on="r.on || undefined">
        <span class="av" :style="{ background: hue(r.n) }">{{ r.n[0]!.toUpperCase() }}</span>
        <div class="r-text">
          <div class="r-name">{{ r.n }}</div>
          <div class="r-last">{{ r.last }}</div>
        </div>
        <span v-if="r.unread" class="badge">{{ r.unread }}</span>
      </div>
    </aside>
    <section class="main">
      <header class="hb">
        <span class="av sm" :style="{ background: hue('scoot') }">S</span>
        <div class="hb-text"><div class="hb-name"># scoot</div><div class="hb-sub">48 members · 6 online</div></div>
        <Glyph :d="G.search" :size="16" class="soft" />
      </header>
      <div class="log">
        <div class="day">Today</div>
        <div v-for="(m, i) in MSGS" :key="i" class="msg" :data-me="m.who === 'me' || undefined">
          <span v-if="m.who !== 'me' && MSGS[i - 1]?.who !== m.who" class="av sm" :style="{ background: hue(m.who) }">{{ m.who[0] }}</span>
          <span v-else-if="m.who !== 'me'" class="av sm ghost" />
          <div class="bubble-wrap">
            <div v-if="m.who !== 'me' && MSGS[i - 1]?.who !== m.who" class="who" :style="{ color: hue(m.who) }">{{ m.who }}</div>
            <div class="bubble">{{ m.text }}</div>
          </div>
        </div>
      </div>
      <div class="composer">
        <Glyph :d="G.clip" :size="16" class="soft" />
        <span class="field">Message #scoot</span>
        <span class="send"><Glyph :d="G.send" :size="14" /></span>
      </div>
    </section>
  </div>
</template>

<style scoped>
.chat {
  position: absolute;
  inset: 0;
  display: flex;
  color: var(--fg);
  overflow: hidden;
}
.side {
  width: 220px;
  flex: none;
  padding: 10px 8px;
  background: var(--app-panel);
  border-right: 1px solid color-mix(in srgb, var(--fg) 8%, transparent);
}
.side-head {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 4px 10px 12px;
  font-weight: 700;
}
.soft {
  color: var(--dim);
}
.room {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 7px 8px;
  border-radius: 10px;
}
.room[data-on] {
  background: color-mix(in srgb, var(--accent) 16%, transparent);
}
.av {
  width: 34px;
  height: 34px;
  border-radius: 50%;
  flex: none;
  display: grid;
  place-items: center;
  color: #fff;
  font-weight: 700;
  font-size: 0.95em;
}
.av.sm {
  width: 28px;
  height: 28px;
  font-size: 0.82em;
}
.av.ghost {
  visibility: hidden;
}
.r-text {
  flex: 1;
  min-width: 0;
}
.r-name {
  font-weight: 600;
}
.r-last {
  font-size: 0.85em;
  color: var(--dim);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.badge {
  min-width: 20px;
  height: 20px;
  padding: 0 6px;
  border-radius: 10px;
  background: var(--accent);
  color: var(--accent-fg);
  font-size: 0.75em;
  font-weight: 700;
  display: grid;
  place-items: center;
}
.main {
  flex: 1;
  min-width: 0;
  display: flex;
  flex-direction: column;
  background: var(--app-bg);
}
.hb {
  display: flex;
  align-items: center;
  gap: 10px;
  padding: 9px 14px;
  border-bottom: 1px solid color-mix(in srgb, var(--fg) 8%, transparent);
}
.hb-text {
  flex: 1;
}
.hb-name {
  font-weight: 700;
}
.hb-sub {
  font-size: 0.8em;
  color: var(--dim);
}
.log {
  flex: 1;
  display: flex;
  flex-direction: column;
  justify-content: flex-end;
  gap: 6px;
  padding: 14px;
  overflow: hidden;
}
.day {
  align-self: center;
  padding: 2px 10px;
  margin-bottom: 6px;
  border-radius: 999px;
  font-size: 0.75em;
  color: var(--dim);
  background: color-mix(in srgb, var(--fg) 7%, transparent);
}
.msg {
  display: flex;
  align-items: flex-end;
  gap: 8px;
  max-width: 86%;
}
.msg[data-me] {
  align-self: flex-end;
}
.who {
  font-size: 0.8em;
  font-weight: 700;
  margin: 0 0 2px 4px;
}
.bubble {
  padding: 8px 12px;
  border-radius: 16px 16px 16px 6px;
  background: color-mix(in srgb, var(--fg) 8%, var(--bg));
  line-height: 1.4;
}
.msg[data-me] .bubble {
  border-radius: 16px 16px 6px 16px;
  background: var(--accent);
  color: var(--accent-fg);
}
.composer {
  display: flex;
  align-items: center;
  gap: 10px;
  margin: 0 12px 12px;
  padding: 8px 8px 8px 14px;
  border-radius: 999px;
  background: color-mix(in srgb, var(--fg) 7%, transparent);
}
.field {
  flex: 1;
  color: var(--dim);
}
.send {
  display: grid;
  place-items: center;
  width: 28px;
  height: 28px;
  border-radius: 50%;
  background: var(--accent);
  color: var(--accent-fg);
}
</style>
