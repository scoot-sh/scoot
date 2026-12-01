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

## Status (2026-12-01, 05:25 UTC)

- **Done:** PR #1050 (branch `feat/wallpaper-look-picker`). The picker is a columns layout, chosen over grid, filmstrip and orbit with screenshots in the PR. It runs as `scootlaunch --looks` from `scoot look pick` and Super+Shift+P, and adds `scoot look apply --wallpaper` and `--no-leaves`. Lab and native match.
- **Review:** independent review round 1 found 3 blockers; all were fixed. The re-review at `46fd756a` said merge, and the review comment is posted on the PR.
- **After the review:** main was merged into the branch as `c2ec1212`. That commit contains only text conflict resolutions in `lab/README.md`, `lab/src/scene/Desktop.vue` and `lab/src/state.ts`; the orchestrator checked it and the local checks pass.
- **Not merged:** CI on `c2ec1212` stayed queued past the 05:45 deadline (52+ runs queued repo-wide).
- **Next:** merge #1050 once CI is green on its head. If main moves again, merge main in, re-run the checks and wait for green. Then resolve this entry, release its claim and remove `/tmp/wt-picker`.
- **Follow-ups:** [picker-followups](./picker-followups.md).

