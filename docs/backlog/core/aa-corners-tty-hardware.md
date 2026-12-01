---
title: "Verify anti-aliased corners, the corner_profile reload and the ring glow on real --tty hardware"
status: "open"
area: "core"
priority: "low"
blocked: null
---

# Verify anti-aliased corners, the corner_profile reload and the ring glow on real --tty hardware

Filed 2026-11-28 from the PR that added anti-aliased window corners and
`[appearance] corner_profile`. Serves **daily-drive**: the corners must
stay clean on the damage-tracked backends a desktop actually runs.

## The gap

A ringed window's corner is cut on its smooth edge, with four fringe
elements above it (`crates/scoot/src/compositor/rounded/fringe.rs`); a
ringless one keeps the staircase. Moving focus under
`focus_ring_inactive_width = 0` switches a window between the two with no
client commit, and the default look (afterglow, `ring-inactive-width = 0`)
does this on every focus change. A focus change also recolors the
focused ring when `focus_ring_app_tint` is set (#1016).

What pins it, all on pixman through a real `OutputDamageTracker` at
buffer age 1:

- `rounded::tests::damage::losing_the_ring_repaints_every_corner_pixel_that_changes`
- `decorations::ring_damage::a_rounded_ring_and_its_fringe_repaint_on_focus_and_color_changes`
  and its square-ring twin (#1019)
- a `corner_profile` reload takes the same full-damage reset and scanout
  arming as a `corner_radius` reload
  (`reload::tests::a_corner_profile_reload_applies_live_and_forces_full_damage`)

None of it has run on real `--tty` hardware: #998, #1016, #1019 and the
open #1021 (continuous ring offset; an alpha-0 ring counts as no ring,
which is one more way to switch a window between the two cuts) were all
built without a dev VM. The GPU scanout tier's `DrmCompositor` keeps its
own damage tracker, so the age-1 tests cover the dumb tier's mechanism
only.

## What to do

On the dev VM (`--tty`, dumb tier) and on a real GPU output (`--tty
--renderer gpu`), with `corner_radius = 12`, `focus_ring_inactive_width =
0` and two windows (then again with `focus_ring_app_tint = 0.25`, and, once
#1021 is on main, with an inactive ring of width 1 whose
`focus_ring_inactive_color` has alpha `00`): move focus back and forth and screenshot both windows'
corners after each move; then reload `corner_profile` between `"circular"`
and `"continuous"` and screenshot again. A stale blend on the window that
lost its ring, or a corner still on the old curve after the reload, is a
bug: file it with the screenshot.

### The ring glow (#1055)

#1055 (open when this was added: `[appearance] focus_ring_glow`, `shape.ring-glow`, drawn by
`decorations/glow.rs` under every tiled window) was also built without a
dev VM. On the same `--tty` runs, with `focus_ring_glow = 0.35` (the
Afterglow default), also screenshot the glow around the focused window
after each focus move, after a `focus_ring_app_tint` recolor and after a
`scoot msg reload` that changes the strength. A glow left on the window
that lost focus, or one in the old color or strength, is a bug.

While there, measure its cost on damage-tracked output. #1055's review put
a full redraw at scale 2 about 0.2 ms slower with the glow on: paired
medians of +113 to +241 µs across runs, one spot-check +204 µs, against a
0.3 ms gate, and noisy. Headless and nested pay that on every frame; on
`--tty` the glow should repaint only when damage reaches it. Record the
per-frame cost at scale 2 on both tiers during focus changes and at idle.
If it is near the gate, file a perf entry with the numbers.

## Not in this ticket

`--headless` and `--nested` (full repaints every frame, covered by the
pixel suites), and the scanout tier's `corner_radius` reload
(`corner-radius-reload-scanout-hardware`).
