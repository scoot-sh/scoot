---
title: "Wallpaper transitions: grow and bloom from the pointer, resolved by the compositor"
status: "open"
area: "scootbg"
priority: "medium"
blocked: null
---

# Wallpaper transitions: grow and bloom from the pointer, resolved by the compositor

Filed 2026-12-01. Serves **daily-drive**: a look picked from the bar's menu should open from where you clicked. Split out of [wallpaper-transitions](wallpaper-transitions.md).

## The gap

PR #1032 (branch `feat/wallpaper-transitions`) ships feathered `grow` and the `bloom` signature with a fixed `position` (bloom defaults to the look's subject or the picture's brightest region). There is no `position = "pointer"`. The lab mocks it (`lab.transition({ origin })`) and lists it as the `transition-from-pointer` gap in `lab/src/fidelity.ts`.

## What to do

- Accept `position = "pointer"` in scootbg (`set --position pointer`, the protocol, the `apply-config` section) and in scoot-look and the lab schema.
- scoot resolves it when it hands a `[wallpaper]` section to scootbg (`crates/scoot/src/compositor/wallpaper.rs`). The resolved point must stay out of the fingerprinted JSON (pass it as a separate `apply-config` argument), or every reload would re-apply the wallpaper.
- For a direct `scootbg set --position pointer`, scootbg asks scoot over IPC. Add an additive pointer-position query to `scoot-ipc`, documented under `site/.../msg/`.
- Map the pointer from global to per-output coordinates. On an output that doesn't hold the pointer, fall back to the nearest point on that output's edge (or its center).
- Close the lab gap in the same PR.

## Not in this ticket

Opening a transition from the focused window. That was mocked as the `focus` concept and dropped (it read as a wipe from the window).
