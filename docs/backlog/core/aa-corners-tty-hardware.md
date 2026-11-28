---
title: "Verify anti-aliased corners and the corner_profile reload on real --tty hardware"
status: "open"
area: "core"
priority: "low"
blocked: null
---

# Verify anti-aliased corners and the corner_profile reload on real --tty hardware

Filed 2026-11-28 from the PR that added anti-aliased window corners and
`[appearance] corner_profile`. Serves **daily-drive**: the corners must
stay clean on the damage-tracked backends a desktop actually runs.

## The gap

A ringed window's corner is cut on its smooth edge, with four fringe
elements above it (`crates/scoot/src/compositor/rounded/fringe.rs`); a
ringless one keeps the staircase. Moving focus under
`focus_ring_inactive_width = 0` switches a window between the two with no
client commit. The PR's argument is that the vanishing or appearing ring
strips and fringe elements damage every corner pixel that changes, and
`rounded::tests::damage::losing_the_ring_repaints_every_corner_pixel_that_changes`
pins that through a real `OutputDamageTracker` at buffer age 1 on pixman.
A `corner_profile` reload takes the same full-damage reset and scanout
arming as a `corner_radius` reload (pinned in `reload::tests`).

Neither has run on real `--tty` hardware: the PR was built where no dev VM
and no GPU were available. The GPU scanout tier's `DrmCompositor` keeps its
own damage tracker, so the age-1 test covers the dumb tier's mechanism
only.

## What to do

On the dev VM (`--tty`, dumb tier) and on a real GPU output (`--tty
--renderer gpu`), with `corner_radius = 12`, `focus_ring_inactive_width =
0` and two windows: move focus back and forth and screenshot both windows'
corners after each move; then reload `corner_profile` between `"circular"`
and `"continuous"` and screenshot again. A stale blend on the window that
lost its ring, or a corner still on the old curve after the reload, is a
bug: file it with the screenshot.

## Not in this ticket

`--headless` and `--nested` (full repaints every frame, covered by the
pixel suites), and the scanout tier's `corner_radius` reload
(`corner-radius-reload-scanout-hardware`).
