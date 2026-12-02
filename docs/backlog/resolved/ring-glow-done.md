---
title: "Lit focus ring (ring glow)"
status: "resolved"
area: "resolved"
priority: null
blocked: null
resolved: "2026-12-01"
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

## Resolution (2026-12-01)

- `[appearance] focus_ring_glow` (0.0 to 1.0, default 0.0) and the look
  token `shape.ring-glow`, rendered into the scoot fragment as
  `appearance.focus_ring_glow`. Re-applied live by `scoot msg reload`.
- The bloom is the lab's design (`box-shadow: 0 0 12px 1px`, 0.55 x the
  strength), not the 1 px inner line the fidelity entry described: the
  window's rounded rect grown 1 px and blurred 12 px (scootui's smoothstep
  fit of the Gaussian), cut to the window's own shape, in the focused
  ring's color (app tint included).
- Drawn as nine tiles minus the middle (`decorations/glow.rs`): four
  corner tiles and four one-texel edge strips stretched along the sides,
  painted once per (physical corner radius, scale, color, strength) into a
  four-entry cache of shared `MemoryRenderBuffer`s. Eight stable element
  `Id`s and one commit counter, bumped only when the images change.
- Under every tiled window and ring, over the bottom and background layers;
  a floating focused window's glow sits under its own ring.
- On in every shipped look but Matte Ink: 0.35 in Afterglow, Linen, Hearth
  and Frostline, 0.3 in Graphite, Nocturne and Sumi.
- The lab draws it natively (`Strip.vue`, under every window); the gap is
  closed in `lab/src/fidelity.ts`, with the remaining falloff difference
  named in `LAB_APPROXIMATIONS` (`ring-glow-falloff`).
- A look change's chrome cross-fade (#1053) fades the glow's strength
  with the ring colors (`focus_ring_glow` is one of the faded fields), and
  every fade step the tile cache lacks is repainted in place into one
  scratch set at the untrimmed reach, so a fade neither fills nor evicts
  the cache nor imports new textures each frame.
- Evidence (tables, gates, pixman pixels of the stretched strips, damage at
  buffer age 1, golden screenshots, benchmarks) is in the PR.
- Follow-ups from the review: no `--tty` hardware run has confirmed it yet,
  and a full redraw at scale 2 costs about 0.2 ms more.
