---
title: "scootbar: a module repaint at a rounded, shadowed bar's end drops the shadow under the corner's edge"
status: "open"
area: "scootbar"
priority: "low"
blocked: null
---

# scootbar: a module repaint at a rounded, shadowed bar's end drops the shadow under the corner's edge

Filed 2026-12-01 from the bar shapes PR's bug bash. Serves
**daily-drive**: the built-in default bar (radius 14) under a look with a
shadow (afterglow's `soft`) has its clock at the bar's right end.

## The gap

A module's own repaint (`render::paint`'s partial path,
`Canvas::fill_shaped`) stores the bar fill scaled by the corner's coverage
over the module's span. The whole paint blends the same corner pixels over
the shadow it drew first. So after a clock tick, the antialiased pixels of
the corner the clock's span reaches into hold no shadow under them, and
differ from a whole repaint until the next one.

Measured with the render test rig (600x60 bar, radius 20, `soft` shadow,
a module at each end and one in the center; changing one module and
comparing against a fresh whole paint): an end module's repaint leaves **9
pixels** different, **34 levels** at worst; the center module's leaves
none. Capsules (`bar.shape = "islands"`/`"island"`) avoid it: a shadowed
capsule repaints whole when the changed module reaches into a corner square
(`Scene::slices_hold`), measured in `render::tests::shape_bench`.

## What to do

Either the same rule for a `span` bar (repaint whole when a changed span
reaches into a corner square of a shadowed rounded bar: one whole paint a
minute for the clock, 180 to 700 us at 1x to 2x by `depth_repaint_cost`),
or repaint the shadow under the span's corner columns before the slice's
fill. Pin it with the shape tests' `partial_matches_whole` over a `span`
bar with a shadow.

## Not in this ticket

The one-level rounding difference at a translucent corner without a
shadow (the slice scales a premultiplied pixel; the whole fill blends at
alpha times coverage).
