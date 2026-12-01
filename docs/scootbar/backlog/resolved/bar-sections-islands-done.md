---
title: "scootbar: three-island sections (each section its own capsule)"
status: "resolved"
area: "resolved"
priority: null
blocked: null
resolved: "2026-12-01"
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

## Resolution (2026-12-01)

Landed with the first half of `bar-design-generator` (shape and module
chrome primitives), in the same PR:

- `[bar] shape`: `span` (default, unchanged), `islands` and `island`
  (`crates/scootbar/src/render/shape.rs`, `layout::arrange_padded`,
  `layout::arrange_island`). Each capsule has the bar's fill, radius,
  shadow and padding, and the look's `[state]` hairline and lit edge. The
  input region is the capsules (`daemon/canvas/input.rs`), so clicks
  between them fall through. Surface, margins and exclusive zone are the
  same in every shape.
- `[bar] chrome`: `none`, `chips`, `separators`; the workspaces
  `pill-shape = "underline"`. Both bar keys are look style keys
  (scoot-look `BAR_SHAPES`, `BAR_CHROMES`).
- Draw cost against the single fill: measured by
  `render::tests::shape_bench::shape_repaint_cost` (numbers in the PR).
- Islands stay off by default: the built-in default bar is unchanged.

Docs: `site/src/content/docs/scootbar/configure.md` (Islands and module
chrome), `scootbar/modules.md` (underline).
