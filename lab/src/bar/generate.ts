// The seeded bar-design generator: draw candidates inside a mood's rules,
// score each with a small critique (section balance, what one island can
// hold, the chips' contrast on the state ladder, paint cost, end padding
// against the radius) and keep the best. Deterministic for a seed, mood and
// look: the same inputs give the same bar.toml.

import { contrastRatio, mix } from "../tokens/color"
import { PRESETS } from "../tokens/presets"
import { resolveLook } from "../tokens/resolve"
import { GAP } from "../tokens/surface"
import { LADDER } from "../scene/bar/shape"
import type { BarChrome, BarShape, PillShape } from "../tokens/desktop"
import { barCost, barToml, validateBar, type BarCost, type BarDesign, type BarModule } from "./spec"

export const BAR_MOODS = ["calm", "dense", "floating", "flush"] as const
export type BarMood = (typeof BAR_MOODS)[number]

export interface GenerateBarOptions {
  /** A whole number from 0 to 2^32 - 1. */
  seed: number
  /** Default: drawn from the seed. */
  mood?: BarMood
  /** A preset whose palette the chips are judged on; default afterglow. */
  look?: string
}

/** The output the critique lays a design out on (the lab's laptop output, 1x). */
export const OUTPUT_WIDTH = 1920
/** How many candidates are drawn per call. */
export const CANDIDATES = 24

/**
 * Each module's width at 1x, px, as the lab's bar draws its sample content
 * (a 13 px font): the title at its typical length rather than its 360 px
 * cap, the connected-only bluetooth and media as if shown.
 */
const WIDTH: Record<BarModule, number> = {
  workspaces: 92,
  minimap: 56,
  "window-title": 240,
  // Shown only while work goes on, and while an agent works.
  activities: 0,
  agent: 0,
  network: 22,
  volume: 52,
  battery: 52,
  bluetooth: 22,
  media: 160,
  brightness: 52,
  tray: 64,
  notifications: 22,
  clock: 72,
  power: 22,
}

/** mulberry32: a small, fast, well-mixed 32-bit generator. */
export function rng(seed: number): () => number {
  let a = seed >>> 0
  return () => {
    a = (a + 0x6d2b79f5) >>> 0
    let t = a
    t = Math.imul(t ^ (t >>> 15), t | 1)
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61)
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

type Rand = () => number
const pick = <T>(r: Rand, xs: readonly T[]): T => xs[Math.floor(r() * xs.length)]!
const between = (r: Rand, lo: number, hi: number) => lo + Math.floor(r() * (hi - lo + 1))

/** The default bar's right section, in order (default-bar.toml). */
const RIGHT: BarModule[] = ["network", "volume", "battery", "bluetooth", "media", "brightness", "tray", "notifications", "clock", "power"]

/** One candidate inside a mood's rules. */
function draw(r: Rand, mood: BarMood): { design: BarDesign; rules: string[] } {
  const rules: string[] = []
  let left: BarModule[] = ["workspaces", "minimap", "window-title"]
  let center: BarModule[] = []
  let right: BarModule[] = [...RIGHT]
  let shape: BarShape
  let chrome: BarChrome
  let margin: BarDesign["margin"] = "gap"
  let radius: number
  let padding: number
  let spacing: number
  let opacity: number
  switch (mood) {
    case "dense": {
      rules.push("dense keeps every module")
      if (r() < 0.5) {
        right = right.filter((m) => m !== "media")
        left = [...left, "media"]
        rules.push("media moves left beside the title, as the lab's full layout has it")
      }
      if (r() < 0.4) {
        right = right.filter((m) => m !== "clock")
        center = ["clock"]
        rules.push("the clock takes the center")
      }
      shape = pick(r, ["span", "span", "islands"] as const)
      chrome = pick(r, ["chips", "separators"] as const)
      margin = shape === "span" ? pick(r, ["gap", "flush"] as const) : "gap"
      radius = margin === "flush" ? 0 : between(r, 8, 14)
      padding = between(r, 6, 10)
      spacing = between(r, 2, 6)
      opacity = pick(r, [0.86, 0.9, 0.94])
      rules.push(`dense separates its many modules with ${chrome}`)
      break
    }
    case "calm": {
      left = ["workspaces", "window-title"]
      // Modules that come and go (media while something plays, bluetooth
      // while a device is connected, brightness only with a backlight) sit
      // at the right section's inner end, so the steady ones keep the edge.
      right = ["media", "bluetooth", "brightness", "network", "volume", "battery", "tray", "notifications", "clock", "power"]
      rules.push("calm drops the minimap, and moves media, bluetooth and brightness (each shown only some of the time) to the right section's inner end")
      if (r() < 0.35) {
        right = right.filter((m) => m !== "clock")
        center = ["clock"]
        rules.push("the clock takes the center")
      }
      shape = pick(r, ["span", "span", "island"] as const)
      chrome = pick(r, ["none", "none", "separators"] as const)
      radius = between(r, 10, 14)
      padding = between(r, 10, 16)
      spacing = between(r, 4, 10)
      opacity = pick(r, [0.8, 0.86, 0.9])
      break
    }
    case "floating": {
      shape = pick(r, ["islands", "islands", "island"] as const)
      chrome = pick(r, ["none", "chips", "none"] as const)
      radius = between(r, 10, 14)
      padding = between(r, 8, 14)
      spacing = between(r, 2, 8)
      opacity = pick(r, [0.8, 0.86, 0.92])
      if (shape === "island") {
        left = ["workspaces", "window-title"]
        right = ["network", "volume", "battery", "bluetooth", "notifications", "clock"]
        rules.push("one island holds only what fits its capsule: the minimap, media, brightness and tray go")
      }
      rules.push(`floating draws ${shape} on the gap margin`)
      break
    }
    case "flush": {
      margin = "flush"
      shape = "span"
      chrome = pick(r, ["none", "separators"] as const)
      radius = 0
      padding = between(r, 6, 12)
      spacing = between(r, 2, 8)
      opacity = pick(r, [0.92, 0.96, 1])
      rules.push("flush runs one square bar edge to edge")
      break
    }
  }
  // Workspace pills follow the chrome and radius.
  let workspaces: PillShape
  if (chrome === "chips") workspaces = radius === 0 ? "square" : pick(r, radius >= 10 ? (["pill", "rect"] as const) : (["rect", "square"] as const))
  else if (radius === 0) workspaces = pick(r, ["square", "underline"] as const)
  else workspaces = pick(r, radius >= 10 ? (["pill", "underline", "circle"] as const) : (["rect", "underline"] as const))
  if (workspaces === "underline") rules.push("underlined workspaces, never inside chips")
  if (chrome === "chips") rules.push(radius === 0 ? "chips on a square bar are square" : "chips round to the bar's radius")
  // The chip of an agent at work stands at the inner end, where its coming and going moves nothing else.
  right = ["agent", ...right]
  // So do the rings of work that goes on where the clock has the center, which they would push about.
  if (center.length === 0) center = ["activities"]
  else right = ["activities", ...right]
  const titleDot = mood !== "flush" || r() < 0.5
  return { design: { version: 1, left, center, right, shape, chrome, margin, radius, padding, spacing, opacity, workspaces, titleDot }, rules }
}

export interface BarCritique {
  score: number
  /** Each 0 to 1, higher better. */
  parts: { balance: number; fit: number; chips: number; cost: number; ends: number }
  /** Laid-out content widths, px at 1x. */
  widths: { left: number; center: number; right: number; total: number; available: number }
  chipContrast: number | null
  cost: BarCost
  notes: string[]
}

const WEIGHTS = { balance: 0.3, fit: 0.3, chips: 0.2, cost: 0.1, ends: 0.1 }
const clamp01 = (x: number) => Math.max(0, Math.min(1, x))

/** The scored critique of one design against a palette (`background`, `foreground`). */
export function critiqueBar(d: BarDesign, palette: { background: string; foreground: string }): BarCritique {
  const notes: string[] = []
  const gap = d.chrome === "chips" ? Math.max(d.spacing, 4) : d.chrome === "separators" ? Math.max(d.spacing, 1) : d.spacing
  const chipPad = d.chrome === "chips" ? 12 : 0
  const width = (all: BarModule[]) => {
    // What is there only now and then takes no room at rest.
    const s = all.filter((m) => WIDTH[m] > 0)
    return s.length ? s.reduce((a, m) => a + WIDTH[m] + chipPad, 0) + gap * (s.length - 1) : 0
  }
  const left = width(d.left)
  const center = width(d.center)
  const right = width(d.right)
  const available = OUTPUT_WIDTH - (d.margin === "gap" ? 2 * GAP : 0) - 2 * d.padding
  const sections = [left, center, right].filter((w) => w > 0).length
  const total = left + center + right + 12 * Math.max(0, sections - 1)

  let balance: number
  if (d.shape === "island") balance = 1
  else balance = left + right === 0 ? 1 : 1 - Math.abs(left - right) / (left + right)
  if (d.shape !== "island" && center > 0 && (available - center) / 2 < Math.max(left, right) + 12) {
    balance *= 0.3
    notes.push("a side section runs into the centered one")
  }
  let fit: number
  if (d.shape === "island") {
    // One capsule over most of the output stops being an island.
    fit = clamp01((0.55 * available - total) / (0.15 * available))
    if (fit < 1) notes.push(`the island is ${total} px wide; it reads as one capsule up to ${Math.round(0.4 * available)} px, and not at all past ${Math.round(0.55 * available)} px`)
  } else fit = total <= available ? 1 : 0
  if (total > available) notes.push("the content is wider than the bar")

  let chipContrast: number | null = null
  let chips = 1
  if (d.chrome === "chips") {
    const chip = mix(palette.background, palette.foreground, LADDER.hover)
    chipContrast = Number(contrastRatio(chip, palette.background).toFixed(3))
    // The hover step is meant to be quiet; under 1.08 it vanishes.
    chips = clamp01((chipContrast - 1.04) / 0.08)
    if (chips < 1) notes.push(`chips are faint on this palette (${chipContrast}:1 against the bar)`)
  }
  const cost = barCost(d)
  const costScore = clamp01(1 - cost.fullUs / 250)
  // A rounded end's padding sits near its radius (capsule ends pad by radius - padding / 2).
  const ends = d.radius === 0 ? 1 : clamp01(1 - Math.abs(d.padding - d.radius * 0.8) / 12)
  const parts = { balance, fit, chips, cost: costScore, ends }
  const score = Object.entries(WEIGHTS).reduce((a, [k, w]) => a + w * parts[k as keyof typeof parts], 0)
  const round = (x: number) => Math.round(x * 1000) / 1000
  return {
    score: round(score),
    parts: { balance: round(balance), fit: round(fit), chips: round(chips), cost: round(costScore), ends: round(ends) },
    widths: { left, center, right, total, available },
    chipContrast,
    cost,
    notes,
  }
}

export type GenerateBarResult =
  | { ok: true; seed: number; mood: BarMood; look: string; design: BarDesign; toml: string; critique: BarCritique; reasons: string[]; warnings: string[]; candidates: number }
  | { ok: false; error: string }

/** A coherent bar design from a seed: the best-scored of CANDIDATES drawn in the mood's rules. */
export function generateBar(opts: unknown): GenerateBarResult {
  if (typeof opts !== "object" || opts === null || Array.isArray(opts)) return { ok: false, error: "takes { seed, mood?, look? }" }
  const o = opts as Record<string, unknown>
  for (const k of Object.keys(o)) if (!["seed", "mood", "look"].includes(k)) return { ok: false, error: `${k.slice(0, 40)}: not an option (seed, mood, look)` }
  const seed = o.seed
  if (typeof seed !== "number" || !Number.isInteger(seed) || seed < 0 || seed > 0xffffffff) return { ok: false, error: "seed: a whole number from 0 to 4294967295" }
  if (o.mood !== undefined && !(BAR_MOODS as readonly unknown[]).includes(o.mood)) return { ok: false, error: `mood: one of ${BAR_MOODS.join(", ")}` }
  const lookName = o.look === undefined ? "afterglow" : o.look
  const preset = typeof lookName === "string" ? PRESETS.find((p) => p.name === lookName) : undefined
  if (!preset) return { ok: false, error: `look: a preset name (${PRESETS.map((p) => p.name).join(", ")})` }
  const palette = resolveLook(preset.look).palette
  const r = rng(seed)
  const mood = (o.mood as BarMood | undefined) ?? pick(r, BAR_MOODS)
  let best: { design: BarDesign; rules: string[]; critique: BarCritique; warnings: string[] } | null = null
  for (let i = 0; i < CANDIDATES; i++) {
    const c = draw(r, mood)
    const v = validateBar(c.design)
    if (!v.ok) continue // the rules never draw an invalid design; a guard, not a path
    const critique = critiqueBar(c.design, palette)
    if (!best || critique.score > best.critique.score) best = { ...c, critique, warnings: v.warnings }
  }
  if (!best) return { ok: false, error: "no valid candidate" }
  const { design, critique } = best
  const reasons = [
    ...best.rules,
    `scored ${critique.score} (balance ${critique.parts.balance}, fit ${critique.parts.fit}, chips ${critique.parts.chips}, cost ${critique.parts.cost}, ends ${critique.parts.ends}), best of ${CANDIDATES}`,
    `cost: ${critique.cost.note}`,
    ...critique.notes,
  ]
  return { ok: true, seed, mood, look: preset.name, design, toml: barToml(design), critique, reasons, warnings: best.warnings, candidates: CANDIDATES }
}
