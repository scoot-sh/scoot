---
title: "scootbar: three-island sections (each section its own capsule)"
status: "open"
area: "scootbar"
priority: "low"
blocked: null
---

# scootbar: three-island sections (each section its own capsule)

Filed 2026-11-30 from item 2u. Serves **daily-drive** (polish).

## The gap

The built-in default draws one full-width bar. The lab's `gap:bar-islands`
effect (`lab/src/fidelity.ts`) draws each section as its own capsule on a
transparent bar, which scootbar cannot do: it fills one rounded rectangle
across the surface.

## What to do

A `[bar] shape = "islands"` option: the surface stays full width and
transparent; each non-empty section gets its own fill, radius, shadow and
padding. Hit-testing and the input region follow the islands, so clicks
between them reach the windows below when the bar floats. Measure the
draw cost against the single fill (three fills plus three shadows).

## Not in this ticket

Making islands the default.
