---
title: "city3d: GL city with procedurally lit windows (held for a patent review)"
status: "open"
area: "core"
priority: "low"
blocked: "the maintainer's review of US10380790B2"
---

# city3d: GL city with procedurally lit windows (held for a patent review)

Filed 2026-12-01. Serves **daily-drive**: a flagship "city" wallpaper.

## The gap

`research-places.md` (idea 7, on the `research/art-concepts` branch) proposes a GL city in perspective: instanced towers whose fragment shader lights windows by hashing each window cell. A patent covers procedural window lighting: US10380790B2, "System and methods for generating procedural window lighting effects" (also EP3238179). Nobody has read its claims.

## What to do

Hold until the maintainer has reviewed the patent. If it is cleared, build it on the general `scene3d` layer (`wallpaper-art-components`), not as a new GL layer, with integer hashes only.

The review should also look at the SVG lit-window helper behind `skyline` and `town` (`wallpaper-places`), which lights windows from a seeded JS loop, not in a shader.

## Not in this ticket

`trainwindow` (research idea 8): its window frame competes with the real windows on the desktop. Not planned.
