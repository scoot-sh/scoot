#!/usr/bin/env node
// The one-gap grid, measured: reads what scripts/default-desktop-shot.sh
// writes with MEASURE=1 and prints, in logical pixels, the bar's inset, the
// space under it, the gaps between and around the windows, and the
// notification stack's top and right inset, so a preview's spacing is a
// number, not a judgment by eye.
//
//   node scripts/gap-measure.mjs DIR [LOOK]
//
// Windows and the bar come from the run's geometry (scoot's windows reply,
// scootbar's layout reply). The card stack is found on pixels: the empty
// workspace with the cards against the same workspace without them, at a
// difference large enough that a soft shadow's falloff does not count, so
// the box is the cards' own fills. Exits 1 when the spaces differ: by
// any amount for the windows and the bar (exact geometry from the
// compositor and the bar), by more than 1 px for the cards (their 1 px
// hairline and a shadow over a dark photo can read alike, so a pixel
// search can land one row off).

import { readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import { readPng } from "./png.mjs"

const [dir, only] = process.argv.slice(2)
if (!dir) {
  console.error("usage: gap-measure.mjs DIR [LOOK]")
  process.exit(2)
}

// A pixel counts as card when a channel moved more than this, when every
// channel got lighter (a shadow only ever darkens, so a light card on a
// light wallpaper still counts), or when it is the card's 1 px hairline
// (`colors.border`, within HAIRLINE): a shadow's darkening of the
// wallpaper beside the card stays out.
const CARD_DIFF = 64
const LIGHTER = 2
const HAIRLINE = 24

function box(a, b, within, border) {
  const px = (x, y) => (y * a.width + x) * 4
  let x0 = Infinity, y0 = Infinity, x1 = -1, y1 = -1
  for (let y = within.y; y < within.y + within.h; y++)
    for (let x = within.x; x < within.x + within.w; x++) {
      const o = px(x, y)
      const moved = [0, 1, 2].some((c) => Math.abs(a.data[o + c] - b.data[o + c]) > CARD_DIFF)
      const lighter = [0, 1, 2].every((c) => a.data[o + c] - b.data[o + c] > LIGHTER)
      if (moved || lighter) {
        x0 = Math.min(x0, x); x1 = Math.max(x1, x); y0 = Math.min(y0, y); y1 = Math.max(y1, y)
      }
    }
  if (x1 < 0) return null
  // The hairline: one line just outside the fill, when most of it is the
  // border color (a shadow's falloff never is, along a whole edge).
  const hair = (o) => border && [0, 1, 2].every((c) => Math.abs(a.data[o + c] - border[c]) <= HAIRLINE)
  const mostly = (points) => points.filter(([x, y]) => hair(px(x, y))).length * 2 > points.length
  const span = (from, to) => Array.from({ length: to - from + 1 }, (_, i) => from + i)
  if (y0 > 0 && mostly(span(x0, x1).map((x) => [x, y0 - 1]))) y0 -= 1
  if (y1 + 1 < a.height && mostly(span(x0, x1).map((x) => [x, y1 + 1]))) y1 += 1
  if (x0 > 0 && mostly(span(y0, y1).map((y) => [x0 - 1, y]))) x0 -= 1
  if (x1 + 1 < a.width && mostly(span(y0, y1).map((y) => [x1 + 1, y]))) x1 += 1
  return { x: x0, y: y0, w: x1 - x0 + 1, h: y1 - y0 + 1 }
}

let uneven = false
for (const f of readdirSync(dir).filter((f) => f.endsWith("-m-geometry.json")).sort()) {
  const look = f.slice(0, -"-m-geometry.json".length)
  if (only && look !== only) continue
  const geo = JSON.parse(readFileSync(join(dir, f), "utf8"))
  const W = geo.width, H = geo.height
  const bar = geo.bar?.outputs?.[0]?.bar
  const wins = geo.windows.windows.filter((w) => w.visible && !w.floating).map((w) => w.rect).sort((a, b) => a.x - b.x)
  const out = {}
  if (bar) Object.assign(out, { "bar top": bar.y, "bar left": bar.x, "bar right": W - (bar.x + bar.width) })
  const barBottom = bar ? bar.y + bar.height : 0
  if (wins.length) {
    out["under bar"] = wins[0].y - barBottom
    out["window left"] = wins[0].x
    out["window right"] = W - (wins.at(-1).x + wins.at(-1).width)
    out["window bottom"] = H - (wins[0].y + wins[0].height)
    wins.slice(1).forEach((w, i) => { out[`between ${i + 1}-${i + 2}`] = w.x - (wins[i].x + wins[i].width) })
  }
  const read = (n) => readPng(readFileSync(join(dir, `${look}-${n}.png`)))
  let toml = ""
  try { toml = readFileSync(join(dir, `${look}-m-look.toml`), "utf8") } catch {}
  const notify = toml.split(/^\[apps\.scootnotify\]/m)[1]?.split(/^\[/m)[0] ?? ""
  const hex = /"colors\.border"\s*=\s*"#([0-9a-fA-F]{6})"/.exec(notify)?.[1]
  const border = hex ? [0, 2, 4].map((i) => parseInt(hex.slice(i, i + 2), 16)) : null
  const cards = box(read("m-empty-cards"), read("m-empty-base"), { x: Math.floor(W / 2), y: barBottom, w: W - Math.floor(W / 2), h: Math.floor(H / 2) }, border)
  if (cards) Object.assign(out, { "cards top": cards.y - barBottom, "cards right": W - (cards.x + cards.w) })
  if (process.env.GAP_DEBUG) console.error(look, "cards box", cards)
  const exact = new Set(Object.entries(out).filter(([k]) => !k.startsWith("cards")).map(([, v]) => v))
  const gap = [...exact][0]
  const cardsOff = Object.entries(out).some(([k, v]) => k.startsWith("cards") && Math.abs(v - gap) > 1)
  const bad = exact.size > 1 || cardsOff
  if (bad) uneven = true
  console.log(`${look}: ${Object.entries(out).map(([k, v]) => `${k} ${v}`).join(", ")}${bad ? "  (UNEVEN)" : ""}`)
}
process.exit(uneven ? 1 : 0)
