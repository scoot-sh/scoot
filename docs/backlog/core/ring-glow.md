---
title: "Lit focus ring (ring glow)"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# Lit focus ring (ring glow)

Filed 2026-12-01. Serves **daily-drive** (polish: the focused window reads as lit, not outlined).

## The gap

The lab draws a soft bloom of the ring color around the focused window
(`lab/src/scene/Window.vue`, token `lab.ring-glow`, 0.35 in afterglow and
linen, commented out). The compositor draws the ring as solid strips only.
Gap `ring-glow` in `lab/src/fidelity.ts`; queue item 7 of
`dev/handoff/2026-11-29-design-push.md`.

## What to do

- A look token for the glow strength (alpha, 0 = off), on by default in the
  shipped looks that want it, so the zero-config desktop shows it.
- Focused window only, only when it has a ring. Glow tables built once per
  (radius, color, strength, scale), never per frame; no hot-path allocation.
- Damage-limited: redrawn on focus change and window move only. Works on
  pixman. Benchmarked before/after (`render_frame_cost`, rounded corner
  benches).
- Lab and native match; the gap closes in `lab/src/fidelity.ts`.

## Not in this ticket

Window shadows (`window-shadows`), gradient rings.
