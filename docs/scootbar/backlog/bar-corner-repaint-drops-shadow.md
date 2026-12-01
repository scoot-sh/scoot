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
none. Capsules (`bar.shape = "islands"`/`"island"`) do not have it: a
capsule's slice clears its columns, then paints the shadows
(`Shadow::paint_within`) and the fill (`Canvas::fill_rounded_gradient_within`)
cut to them, exactly as the whole paint makes those pixels.

## What to do

Give the `span` bar's partial path the capsules' slice (clear the span's
columns in the bar's rows, `paint_within`, `fill_rounded_gradient_within`
over the bar rect) when the bar is rounded and shadowed, which also lets a
`gradient` bar repaint a slice instead of the whole bar. Pin it with the
shape tests' `partial_matches_whole` over a shadowed `span` bar, and
measure the tick against today's (`render::tests::shape_bench`). It
changes the default bar's partial pixels (toward the whole paint's), so it
is its own PR.

## Not in this ticket

The one-level rounding difference at a translucent corner without a
shadow (the slice scales a premultiplied pixel; the whole fill blends at
alpha times coverage).
