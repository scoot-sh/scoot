// Several bar designs at once, for the Bar tab: the generator behind
// lab.generateBar (generateBar, which draws nothing) at consecutive seeds,
// a design two seeds share shown once.

import { generateBar, type BarMood } from "./generate"
import type { BarDesign } from "./spec"

export interface BarVariant {
  /** 1-based, in seed order. */
  n: number
  seed: number
  mood: BarMood
  score: number
  design: BarDesign
  /** The critique's notes: what holds the design back. */
  notes: string[]
}

export const SEED_MAX = 0xffffffff

export type BarVariants = { ok: true; variants: BarVariant[]; first: number; last: number } | { ok: false; error: string }

/**
 * Up to `count` distinct designs from seeds `seed`, `seed + 1`, ... (past
 * 2^32 - 1 they wrap to 0), trying at most `tries` seeds. `last` is the
 * last seed tried. Refuses what generateBar refuses.
 */
export function barVariants(opts: { seed: unknown; mood?: BarMood; look?: string }, count = 6, tries = 24): BarVariants {
  const s = opts.seed
  if (typeof s !== "number" || !Number.isInteger(s) || s < 0 || s > SEED_MAX) return { ok: false, error: `seed: a whole number from 0 to ${SEED_MAX}` }
  const variants: BarVariant[] = []
  const seen = new Set<string>()
  let last = s
  for (let i = 0; i < tries && variants.length < count; i++) {
    const at = (s + i) % (SEED_MAX + 1)
    const g = generateBar({ seed: at, ...(opts.mood === undefined ? {} : { mood: opts.mood }), ...(opts.look === undefined ? {} : { look: opts.look }) })
    if (!g.ok) return g
    last = at
    const key = JSON.stringify(g.design)
    if (seen.has(key)) continue
    seen.add(key)
    variants.push({ n: variants.length + 1, seed: at, mood: g.mood, score: g.critique.score, design: g.design, notes: g.critique.notes })
  }
  return { ok: true, variants, first: s, last }
}
