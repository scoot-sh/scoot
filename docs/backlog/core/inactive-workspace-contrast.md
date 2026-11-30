---
title: "Hold the workspaces' inactive color to a bar on an opaque bar"
status: "open"
area: "core"
priority: "low"
blocked: null
---

# Hold the workspaces' inactive color to a bar on an opaque bar

Filed 2026-11-30. Serves **daily-drive**: inactive workspace numbers are read
at a glance all day.

## The gap

`[apps.scootbar] "workspaces.inactive-color"` draws the inactive workspace
labels. On a translucent bar, `contrast::check` measures it over any
wallpaper (`inactive workspace/bar over any wallpaper`, 3.0, reported;
`crates/scoot-look/src/contrast/wallpaper.rs`). On an opaque bar nothing
measures it at all. Nocturne's inactive color (`#565c84`) reads 2.79:1 on its opaque bar
(`#16161f`), under the 3.0 every other quiet bar ink
is held to. Found while measuring the photo wallpaper set (PR for 2u-C).

## What to do

- Add a reported `inactive workspace/bar` pair for an opaque bar (3.0, the
  bar's colors from `ladder::bar_colors`), mirrored in
  `lab/src/tokens/wallpaper-contrast.ts` / `contrast.ts`.
- Retune nocturne's inactive color to pass, and add it to
  `shipped_contrast_warnings_are_the_known_pairs` or fix it first.

## Not in this ticket

The active workspace pill (accent fill, accent-fg text) is already a
refusing pair.
