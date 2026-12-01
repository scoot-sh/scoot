---
title: "Bar: workspaces module colors cross-fade with the palette"
status: "open"
area: "scootbar"
priority: "low"
blocked: null
---

# Bar: workspaces module colors cross-fade with the palette

Filed 2026-12-01. Serves **daily-drive**: the bar should change as one piece on a look change.

## The gap

The bar's palette (`[colors]`) cross-fades with the wallpaper on a look change (`crates/scootbar/src/daemon/fade.rs`), but `workspaces.active-color` and `workspaces.inactive-color` are module settings, not theme tokens: a look that sets them (afterglow, frostline, graphite, hearth and linen set `inactive-color`) restarts the module through the full reload, and those numbers change at once while the rest of the bar fades. Between afterglow (`#8e918d`) and linen (`#8f887f`) the difference is small; between frostline (`#b0b9d0`) and linen it is visible.

## What to do

Let the workspaces module paint its explicit colors through the same fade: either make them style (theme-like tokens the fade steps) or hand the module the fade's progress and both ends. Keep the style-only fast path fail-closed (`style_only` in `daemon/respond.rs`).

## Not in this ticket

Other module-level colors (none today).
