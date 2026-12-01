---
title: "Switch between windows of one app (Mod+grave)"
status: "open"
area: "core"
priority: "low"
blocked: null
---

# Switch between windows of one app (Mod+grave)

Filed 2026-12-01, from the window-switcher PR. Serves **daily-drive**: macOS
users expect Cmd+` to cycle windows of the focused app.

## The gap

The switcher (`crates/scoot/src/compositor/switcher.rs`) cycles every window
in `[switcher] scope`. There is no bind that keeps to the focused window's
app.

## What to do

A `switcher next --app` step (or a scope value) that filters the history by
the focused window's app id before opening, sharing everything else (keys,
commit on release, the UI). Edge cases: an empty app id; one window of the
app (flip does nothing).

## Not in this ticket

An overview / exposé mode.
