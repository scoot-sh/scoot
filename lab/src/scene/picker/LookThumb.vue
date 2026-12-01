<script setup lang="ts">
// A look in miniature: the twin of crates/scootlaunch/src/looks/thumbs.rs
// (`shapes` and `chrome`). Its wallpaper (or the one it wears) cover-cropped,
// then its bar and the hero workspace's three windows in its palette, the
// terminal ringed in `focus`; the right part shows the wallpaper. Every
// rectangle is the native formula, in the thumbnail's own pixels.
import { computed } from "vue"
import { rgba } from "../../tokens/color"
import type { PickerLook, WallpaperChoice } from "./model"

const props = withDefaults(defineProps<{ look: PickerLook; wall?: WallpaperChoice | null; w: number; h: number; radius: number }>(), { wall: null })

type Box = { x: number; y: number; w: number; h: number; r: number; fill: string; stroke?: number }

const bg = computed(() => {
  const w = props.wall
  const url = w ? w.url : props.look.wallpaper
  const fill = w ? w.fill : props.look.fill
  return url ? { backgroundImage: `url(${JSON.stringify(url)})`, backgroundSize: "cover", backgroundPosition: "center", backgroundColor: fill } : { background: fill }
})

const boxes = computed<Box[]>(() => {
  const { w, h } = props
  const l = props.look
  const p = l.r.palette
  const term = l.r.terminal ?? []
  const t = (i: number) => term[i] ?? p.foreground
  const k = w / 1920
  const at = (v: number) => Math.max(0, Math.round(v * k))
  const gap = Math.max(2, at(12 * 1.6))
  const barH = Math.max(4, at(34 * 1.4))
  const winR = Math.max(1, at(l.r.radius * 1.4))
  const ring = Math.max(1, at(l.r.ringWidth * 1.6))
  const top = gap + barH + gap
  const body = Math.max(0, h - (top + gap))
  const span = Math.max(0, w - 3 * gap)
  const c1 = Math.round(span * 0.27)
  const c2 = Math.round(span * 0.33)
  const tt = Math.round(Math.max(0, body - gap) * 0.58)
  const line = Math.max(2, Math.round(h / 60))
  const bar = { x: gap, y: gap, w: Math.max(0, w - 2 * gap), h: barH }
  const termR = { x: gap, y: top, w: c1, h: tt }
  const music = { x: gap, y: top + tt + gap, w: c1, h: Math.max(0, body - tt - gap) }
  const browser = { x: 2 * gap + c1, y: top, w: c2, h: body }
  const out: Box[] = []
  const add = (x: number, y: number, bw: number, bh: number, r: number, fill: string) => out.push({ x, y, w: bw, h: bh, r, fill })
  add(bar.x, bar.y, bar.w, bar.h, bar.h / 2, rgba(p.background, l.r.opacity.bar))
  const pillH = Math.max(1, Math.round(bar.h * 0.34))
  const pillY = bar.y + Math.floor((bar.h - pillH) / 2)
  let x = bar.x + Math.round(bar.h * 0.4)
  for (let i = 0; i < 4; i++) {
    const pw = i === 0 ? Math.round(bar.h * 0.9) : pillH
    add(x, pillY, pw, pillH, pillH / 2, i === 0 ? p.accent : rgba(p.foreground, 89 / 255))
    x += pw + Math.max(1, Math.round(bar.h * 0.25))
  }
  const clockW = Math.round(bar.h * 1.6)
  const clockH = Math.max(1, Math.round(bar.h * 0.26))
  add(bar.x + bar.w - clockW - Math.round(bar.h * 0.4), bar.y + Math.floor((bar.h - clockH) / 2), clockW, clockH, clockH / 2, rgba(p.foreground, 179 / 255))
  const winA = Math.max(0.82, l.r.opacity.terminal)
  // The ring: a stroke `ring` wide around the terminal, then the terminal.
  out.push({ x: termR.x - ring, y: termR.y - ring, w: termR.w + 2 * ring, h: termR.h + 2 * ring, r: winR + ring, fill: p.focus, stroke: ring })
  add(termR.x, termR.y, termR.w, termR.h, winR, rgba(p.background, winA))
  add(music.x, music.y, music.w, music.h, winR, rgba(p.background, winA))
  add(browser.x, browser.y, browser.w, browser.h, winR, p.surface)
  const pad = (bw: number) => Math.max(2, Math.round(bw * 0.12))
  const tp = pad(termR.w)
  const termLines = [t(4), t(2), t(7), t(3), t(6), p.dim]
  const tw = [0.38, 0.64, 0.52, 0.7, 0.3, 0.46]
  termLines.forEach((c, i) => {
    const y = termR.y + tp + i * 3 * line
    if (y + line <= termR.y + termR.h) add(termR.x + tp, y, Math.round(Math.max(0, termR.w - 2 * tp) * tw[i]!), line, line / 2, rgba(c, 230 / 255))
  })
  const mp = pad(music.w)
  const side = Math.round(music.h * 0.6)
  const art = { x: music.x + mp, y: music.y + Math.floor(Math.max(0, music.h - side) / 2) }
  out.push({ x: art.x, y: art.y, w: side, h: side, r: Math.max(1, Math.floor(winR / 2)), fill: `linear-gradient(${p.accent}, ${p.hover})` })
  const textX = art.x + side + mp
  const textW = Math.max(0, music.x + music.w - (textX + mp))
  ;[
    [p.foreground, 0.7],
    [p.dim, 0.45],
  ].forEach(([c, f], i) => add(textX, Math.max(0, music.y + Math.floor(music.h / 2) - 2 * line) + i * 2 * line, Math.round(textW * (f as number)), line, line / 2, c as string))
  const bp = pad(browser.w)
  const hero = { x: browser.x + bp, y: browser.y + bp, w: Math.max(0, browser.w - 2 * bp), h: Math.round(browser.h * 0.3) }
  add(hero.x, hero.y, hero.w, hero.h, Math.max(1, Math.floor(winR / 2)), rgba(p.accent, 115 / 255))
  ;[0.6, 0.88, 0.8, 0.84, 0.52].forEach((f, i) => {
    const y = hero.y + hero.h + bp + i * 3 * line
    if (y + line <= browser.y + browser.h) add(browser.x + bp, y, Math.round(Math.max(0, browser.w - 2 * bp) * f), line, line / 2, i === 0 ? p.foreground : p.dim)
  })
  return out
})
</script>

<template>
  <div class="thumb" :style="{ width: `${w}px`, height: `${h}px`, borderRadius: `${radius}px`, ...bg }">
    <i
      v-for="(b, i) in boxes"
      :key="i"
      :style="{ left: `${b.x}px`, top: `${b.y}px`, width: `${b.w}px`, height: `${b.h}px`, borderRadius: `${b.r}px`, ...(b.stroke ? { boxShadow: `inset 0 0 0 ${b.stroke}px ${b.fill}` } : { background: b.fill }) }"
    />
  </div>
</template>

<style scoped>
.thumb {
  position: relative;
  overflow: hidden;
  flex: none;
}
i {
  position: absolute;
  display: block;
}
</style>
