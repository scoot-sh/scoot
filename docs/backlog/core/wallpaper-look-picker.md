---
title: "Wallpaper and look picker: a scootui popup over a blurred backdrop"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# Wallpaper and look picker: a scootui popup over a blurred backdrop

Filed 2026-12-01. Serves **daily-drive** (choosing a look and wallpaper) and **computer use** (the picker is fully IPC-drivable).

## The gap

Today's look picker is a plain list (`crates/scootctl/src/look/pick.rs`). There is no wallpaper picker.

## What to do

Mock several layouts in the lab (gallery grid, filmstrip, orbit, something new), pick the strongest, then build it natively as a scootui popup over a blurred backdrop: keyboard and scroll driven, fully IPC-drivable (state and rects), 0 idle wakeups, on the shared surface tokens and app colors (#1011, #1012, #1016). Uses whatever wallpaper transitions are on main.

## Not in this ticket

The transitions themselves (another session owns them).
