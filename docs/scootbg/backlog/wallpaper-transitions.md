---
title: "Wallpaper transitions: signature per look, feathered wipe/grow, grow from pointer, chrome cross-fade"
status: "open"
area: "scootbg"
priority: "medium"
blocked: null
---

# Wallpaper transitions: signature per look, feathered wipe/grow, grow from pointer, chrome cross-fade

Filed 2026-12-01. Serves **daily-drive**: a look change or the day/night switch should feel like one desktop changing, not a wallpaper popping under a bar that snaps.

## The gap

scootbg has `fade`, `wipe` and `grow` (`crates/scootbg/src/transition.rs`), all with hard edges; every shipped look uses `fade`. A transition knows nothing the compositor knows (the pointer, the focused window, the wallpaper's subject), and the bar and window chrome snap to the new look while the wallpaper fades.

## What to do

Queue item 6 of `dev/handoff/2026-11-29-design-push.md`, transitions only:

- mock 3-4 concepts in the lab, pick one, record why;
- ship several transitions selectable by config and IPC, with a per-look default and `fade` as the cheap fallback;
- feathered edges for wipe and grow; grow from the pointer;
- the bar and window chrome cross-fade with the wallpaper on `look apply` and the day/night switch;
- about a fade's cost per frame, zero at idle, any image, CPU (pixman) path.

## Not in this ticket

The wallpaper/look picker and generative styles (`core/wallpaper-look-picker`, `core/wallpaper-generative-styles`).
