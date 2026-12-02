---
title: "Wallpaper and look picker: a scootui popup over a blurred backdrop"
status: "resolved"
area: "resolved"
priority: null
blocked: null
resolved: "2026-12-01"
---

# Wallpaper and look picker: a scootui popup over a blurred backdrop

Filed 2026-12-01. Serves **daily-drive** (choosing a look and wallpaper) and **computer use** (the picker is fully IPC-drivable).

## The gap

Today's look picker is a plain list (`crates/scootctl/src/look/pick.rs`). There is no wallpaper picker.

## What to do

Mock several layouts in the lab (gallery grid, filmstrip, orbit, something new), pick the strongest, then build it natively as a scootui popup over a blurred backdrop: keyboard and scroll driven, fully IPC-drivable (state and rects), 0 idle wakeups, on the shared surface tokens and app colors (#1011, #1012, #1016). Uses whatever wallpaper transitions are on main.

## Not in this ticket

The transitions themselves (another session owns them).

## Resolution (2026-12-01)

Landed in PR #1050 (branch `feat/wallpaper-look-picker`). The picker is a columns layout, chosen over grid, filmstrip and orbit with screenshots in the PR. It runs as `scootlaunch --looks` (driven by `scootlaunch --looks-msg`) from `scoot look pick` and Super+Shift+P, and adds `scoot look apply --wallpaper` and `--no-leaves`. Lab (`lab/src/scene/picker/`) and native (`crates/scootlaunch/src/looks/`) match; the remaining differences are in `lab/src/fidelity.ts` (`picker-*`).

Independent review: round 1 found 3 blockers, all fixed; a later round's fixes landed as the branch's second commit. Rebased onto main after the window switcher (#1033, #1078) and font weights (#1045): the picker draws at the launcher's `font-weight` (`fonts.ui-weight`), and Alt+Tab while the picker holds the keyboard leaves the keyboard on the picker (`layer_shell::tests::input::alt_tab_under_an_exclusive_surface_leaves_it_the_keyboard`).

Follow-ups: [picker-followups](../core/picker-followups.md).
