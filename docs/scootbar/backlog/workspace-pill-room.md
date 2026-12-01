---
title: "Workspaces: a circle or square pill can reach the next number's ink"
status: "open"
area: "scootbar"
priority: "low"
blocked: null
---

# Workspaces: a circle or square pill can reach the next number's ink

Filed 2026-12-01 from PR #1021's bug bash. Serves **daily-drive**: the
active workspace pill should never cover or touch the next number.

## The gap

`pill_geometry` (`crates/scootbar/src/modules/workspaces/mod.rs`) gives the
active pill a natural extent of the number's ink plus half of
`[bar] padding` on each side, and a `room` that runs from the previous
number's ink end to the next number's ink start. `Pill::extent`
(`workspaces/pill.rs`) grows a `circle` or `square` pill to the row's
height, capped only by that room. So the grown pill can end exactly on a
neighbour's ink, with no clearance. With a small `item-gap` and a large
`padding`, the natural extent alone can pass the neighbour's ink, for
every shape.

#1021 fixes the case a shipped look hits (afterglow, hearth and linen's
`pill` shape at padding 14) by setting `workspaces.item-gap = 4` in those
looks, not by changing the geometry. Its report says no shipped look hits
the circle or square case. `square` is the module's default shape, so a
user `bar.toml` with a small `item-gap` and a large `padding` can still
hit it.

## What to do

Keep a minimum clearance (for example one device pixel, or a quarter of
a space) between the pill and the neighbours' ink: shrink `room` by it,
and when even the natural extent does not fit, clip the extent to the
room rather than overlap. Keep the draw and `hit_target` reading the same
`Geometry`. Pin with tests for `circle`, `square` and `pill` at
`item-gap = 1` and `padding` 4 to 20, at scale 1 and 1.5, first and last
items included. Match the lab's workspace row in the same PR.

## Not in this ticket

Changing any shipped look's `item-gap` or `padding`.
