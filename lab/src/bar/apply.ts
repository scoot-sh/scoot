// Put a bar design on the lab's stage, and read it back as bar.toml. The
// stage's bar is the slot's desktop bar config, parsed from the design's
// bar.toml exactly as a preset's bar.toml is, so what the lab draws is what
// that file makes native scootbar draw.

import { state } from "../state"
import type { Slot } from "../edit"
import { desktopFromExamples, type DesktopConfig } from "../tokens/desktop"
import { generateBar } from "./generate"
import { barCost, barToml, validateBar, type BarDesign } from "./spec"

/** The design each slot last composed, and the bar config it set (to tell whether it was edited since). */
const composed: Partial<Record<Slot, { design: BarDesign; bar: string }>> = {}

function desktopOf(slot: Slot): DesktopConfig | null {
  return slot === "a" ? state.desktop : (state.compare?.desktop ?? null)
}

const badSlot = (slot: unknown) => slot !== "a" && slot !== "b"

/** Validate a design and draw it in a slot's bar. */
export function composeBar(spec: unknown, slot: Slot = "a") {
  if (badSlot(slot)) return { ok: false as const, error: 'slot must be "a" or "b"' }
  const v = validateBar(spec)
  if (!v.design) return { ok: false as const, error: v.errors.join("; "), errors: v.errors, warnings: v.warnings }
  const desktop = desktopOf(slot)
  if (!desktop) return { ok: false as const, error: "slot b is empty: lab.compare(name) first" }
  const toml = barToml(v.design)
  const bar = desktopFromExamples({ bar: toml }).bar
  desktop.bar = bar
  // The stage draws the slot's own bar.toml only in the "example" layout.
  // The layout is shared by both slots, so only slot a switches it: slot b
  // must not change what slot a draws.
  const warnings = [...v.warnings]
  if (slot === "a") state.barLayout = "example"
  else if (state.barLayout !== "example") warnings.push(`the stage shows the "${state.barLayout}" bar layout, not slot b's bar: lab.setBarLayout("example") to see it`)
  composed[slot] = { design: v.design, bar: JSON.stringify(bar) }
  return { ok: true as const, design: v.design, warnings, cost: barCost(v.design), toml }
}

/** Generate a design and draw it in a slot's bar. */
export function generateAndCompose(opts: unknown, slot: Slot = "a") {
  if (badSlot(slot)) return { ok: false as const, error: 'slot must be "a" or "b"' }
  const g = generateBar(opts)
  if (!g.ok) return g
  const c = composeBar(g.design, slot)
  if (!c.ok) return c
  return { ...g, warnings: c.warnings }
}

/** The slot's composed design as bar.toml; refused when the bar was changed since. */
export function exportBar(slot: Slot = "a") {
  if (badSlot(slot)) return { ok: false as const, error: 'slot must be "a" or "b"' }
  const c = composed[slot]
  const desktop = desktopOf(slot)
  if (!c || !desktop) return { ok: false as const, error: `slot ${slot} has no composed bar: lab.generateBar or lab.composeBar first` }
  if (JSON.stringify(desktop.bar) !== c.bar) return { ok: false as const, error: `slot ${slot}'s bar changed since it was composed (a look or token edit): compose it again` }
  return { ok: true as const, design: c.design, toml: barToml(c.design) }
}
