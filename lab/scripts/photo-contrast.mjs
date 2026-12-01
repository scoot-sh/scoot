#!/usr/bin/env node
// Measured text contrast over photo wallpapers: reads the shots
// scripts/default-desktop-shot.sh writes with MEASURE=1 and reports, per
// surface, the worst text and mark contrast against the pixels actually
// composited behind them (src/photo/measure.ts has the method).
//
//   node scripts/photo-contrast.mjs DIR [DIR...] [--json OUT.json]
//
// Each DIR holds one run's LOOK-m-*.png, LOOK-desktop.png,
// LOOK-center.png, LOOK-m-geometry.json and LOOK-m-look.toml (any number
// of looks). Exits 1 when any ink falls under its bar: body text 4.5:1
// (`foreground`), inactive text and marks 3:1 (`dim`, the workspaces'
// inactive color, `accent`) on the bar, 4.5:1 for `dim` on the
// floating surfaces (its `dim/surface` bar in scoot-look).

import { existsSync, readdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { diffBox, hexRgb, measureSurface } from "../src/photo/measure.ts"

// scootnotify Look::settle_frost (twin of src/tokens/resolve.ts frostDim,
// pinned in tests/surface.test.ts), inline: node cannot load resolve.ts's
// extensionless imports. Colors as #rrggbb.
const hex = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16))
const lum = (h) => {
  const [r, g, b] = hex(h).map((v) => (v / 255 <= 0.03928 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4))
  return 0.2126 * r + 0.7152 * g + 0.0722 * b
}
const ratio = (a, b) => (Math.max(lum(a), lum(b)) + 0.05) / (Math.min(lum(a), lum(b)) + 0.05)
const mix = (a, b, k) => "#" + hex(a).map((c, i) => Math.floor((c * (255 - k) + hex(b)[i] * k + 127) / 255).toString(16).padStart(2, "0")).join("")
function frostDim(p, tint255) {
  const extreme = lum(p.surface) < lum(p.foreground) ? "#ffffff" : "#000000"
  const worst = [p.surface, mix(p.surface, p.foreground, 20)].map((f) => mix(extreme, f, tint255))
  const reads = (ink) => worst.every((w) => ratio(ink, w) >= 4.5)
  if (reads(p.dim)) return p.dim
  for (let k = 1; k <= 255; k++) {
    const ink = mix(p.dim, p.foreground, k)
    if (reads(ink)) return ink
  }
  return p.foreground
}
import { readPng } from "./png.mjs"

const args = process.argv.slice(2)
let jsonOut = null
const dirs = []
for (let i = 0; i < args.length; i++) {
  if (args[i] === "--json") jsonOut = args[++i]
  else dirs.push(args[i])
}
if (!dirs.length) {
  console.error("usage: photo-contrast.mjs DIR [DIR...] [--json OUT.json]")
  process.exit(2)
}

const ink = (name, hex, threshold, min) => ({ name, rgb: hexRgb(hex), threshold, min })
// The fewest foreground marks each surface must show (src/photo/measure.ts
// `Ink.min`): text that fades into its backdrop is no longer found at all,
// so finding too little of it fails instead of passing on nothing. Every
// zero-config surface draws far more than this (the clock alone is several
// glyphs; each card a title, a body and a meta line).
const MIN_MARKS = { bar: 4, window: 20, cards: 20, launcher: 10, center: 10 }
const fmt = (r) => (r === Infinity ? "-" : (Math.floor(r * 100 + 1e-9) / 100).toFixed(2))

const rows = []
let failed = false
for (const dir of dirs) {
  for (const f of readdirSync(dir).filter((f) => f.endsWith("-m-geometry.json")).sort()) {
    const look = f.slice(0, -"-m-geometry.json".length)
    const geo = JSON.parse(readFileSync(join(dir, f), "utf8"))
    const img = (n) => readPng(readFileSync(join(dir, `${look}-${n}.png`)))
    const toml = existsSync(join(dir, `${look}-m-look.toml`)) ? readFileSync(join(dir, `${look}-m-look.toml`), "utf8") : ""
    const p = geo.resolved.palette
    const inactive = /"workspaces\.inactive-color"\s*=\s*"(#[0-9a-fA-F]{6})"/.exec(toml)?.[1] ?? p.dim
    const barInks = [ink("foreground", p.foreground, 4.5, MIN_MARKS.bar), ink("dim", p.dim, 3), ink("inactive", inactive, 3), ink("accent", p.accent, 3)]
    // A frosted look's floating surfaces draw the settled dim
    // (scootnotify Look::settle_frost, twin src/tokens/resolve.ts frostDim):
    // measure that, not the palette's.
    const fx = geo.resolved.effects ?? {}
    const floatDim = fx.backdrop === "frosted" ? frostDim(p, Math.round((fx["backdrop-tint"] ?? 0.8) * 255)) : p.dim
    const floatInks = (min) => [ink("foreground", p.foreground, 4.5, min), ink("dim", floatDim, 4.5)]
    const termInks = [ink("foreground", p.foreground, 4.5, MIN_MARKS.window)]
    const shots = Object.fromEntries(["m-bare", "m-base", "m-cards", "desktop", "m-launch-gone", "center", "m-empty-base", "m-empty-cards", "m-empty-launch"].map((n) => [n, img(n)]))
    const W = geo.width, H = geo.height
    const bar = geo.bar?.outputs?.[0]?.bar
    const surfaces = []
    // A surface the run should have and has not is a failure, never a skip.
    const gone = (name, why) => {
      failed = true
      rows.push({ dir, look, surface: name, alpha: NaN, ink: "(surface)", threshold: 0, marks: 0, measured: Infinity, bound: Infinity, backdrop: null, pass: false, why })
    }
    if (!bar) gone("bar", "no bar in the layout reply")
    if (bar) {
      const corner = { corner: Math.min(24, bar.height) }
      surfaces.push(["bar", "m-base", "m-bare", bar, barInks, corner])
      surfaces.push(["bar (empty workspace)", "m-empty-base", "m-bare", bar, barInks, corner])
    }
    const visible = geo.windows.windows.filter((w) => w.visible)
    if (!visible.length) gone("windows", "no visible window")
    for (const w of visible) {
      const inset = 4
      surfaces.push([`window ${w.app_id}`, "m-base", "m-bare", { x: w.rect.x + inset, y: w.rect.y + inset, width: w.rect.width - 2 * inset, height: w.rect.height - 2 * inset }, termInks, { corner: 24 }])
    }
    // Cards and the launcher have no rectangles over IPC: where the shot
    // differs from the one under it (their shadows included; a shadow is
    // backdrop to the fit, never text).
    // Below the bar: the bell's badge changes with the cards.
    const top = bar ? bar.y + bar.height + 1 : 0
    const right = { x: W / 2, y: top, width: W / 2, height: H - top }
    const middle = { x: W / 5, y: H / 8, width: (W * 3) / 5, height: (H * 3) / 4 }
    // Found over the empty workspace, where nothing else changes when they
    // map (over windows, the focused window's ring changes with them).
    const op = geo.resolved.opacity
    const popupBody = { minAlpha: Math.max(0.3, op.popups - 0.15), erode: true, tile: 16 }
    const cardBox = diffBox(shots["m-empty-cards"], shots["m-empty-base"], right)
    const launchBox = diffBox(shots["m-empty-launch"], shots["m-empty-cards"], middle)
    if (cardBox) {
      surfaces.push(["cards", "m-cards", "m-base", cardBox, floatInks(MIN_MARKS.cards), popupBody])
      surfaces.push(["cards (empty workspace)", "m-empty-cards", "m-empty-base", cardBox, floatInks(MIN_MARKS.cards), popupBody])
    } else gone("cards", "the cards shot does not differ from the one under it")
    if (launchBox) {
      surfaces.push(["launcher", "desktop", "m-cards", launchBox, floatInks(MIN_MARKS.launcher), popupBody])
      surfaces.push(["launcher (empty workspace)", "m-empty-launch", "m-empty-cards", launchBox, floatInks(MIN_MARKS.launcher), popupBody])
    } else gone("launcher", "the launcher shot does not differ from the one under it")
    if (geo.center?.origin && geo.center?.size) {
      const [x, y] = geo.center.origin
      const [w, h] = geo.center.size
      surfaces.push(["center", "center", "m-base", { x, y, width: w, height: h }, floatInks(MIN_MARKS.center), { minAlpha: popupBody.minAlpha, corner: 24 }])
    } else gone("center", "no center geometry")
    for (const [name, shot, under, rect, inks, opts = {}] of surfaces) {
      const v = measureSurface(shots[shot], shots[under], rect, inks, opts)
      for (const k of v.inks) {
        if (!k.marks && !k.missing) continue
        if (!k.pass) failed = true
        rows.push({ dir, look, surface: name, alpha: v.alpha, ink: k.ink.name, threshold: k.ink.threshold, marks: k.marks, measured: k.measured, bound: k.bound, backdrop: k.boundBackdrop, pass: k.pass, why: k.missing ? `${k.marks} marks, needs ${k.ink.min}` : undefined })
      }
      const worstOther = v.other.reduce((a, m) => (m.ratio < a.ratio ? m : a), { ratio: Infinity })
      if (v.other.length) rows.push({ dir, look, surface: name, alpha: v.alpha, ink: "other marks", threshold: 3, marks: v.other.length, measured: worstOther.ratio, bound: worstOther.ratio, backdrop: worstOther.backdropRgb ?? null, where: worstOther.bbox, pass: true, info: true })
    }
  }
}

const pad = (s, n) => String(s).padEnd(n)
console.log([pad("dir", 28), pad("look", 11), pad("surface", 28), pad("alpha", 6), pad("ink", 12), pad("bar", 4), pad("marks", 6), pad("measured", 9), pad("bound", 7), "verdict"].join(" "))
for (const r of rows)
  console.log([pad(r.dir.split("/").slice(-1)[0], 28), pad(r.look, 11), pad(r.surface, 28), pad(Number.isFinite(r.alpha) ? r.alpha.toFixed(2) : "-", 6), pad(r.ink, 12), pad(r.threshold, 4), pad(r.marks, 6), pad(fmt(r.measured), 9), pad(fmt(r.bound), 7), r.info ? "(info)" : r.pass ? "ok" : r.why ? `FAIL (${r.why})` : "FAIL"].join(" "))
if (jsonOut) writeFileSync(jsonOut, JSON.stringify(rows, null, 1) + "\n")
process.exit(failed ? 1 : 0)
