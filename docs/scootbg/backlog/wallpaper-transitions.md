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

## Status (2026-12-01, 05:15 UTC)

Two PRs are open. Both were reviewed clean, with the verdict posted on each PR, and both wait only on CI. Neither merged before the session's deadline: the CI queue was about 47 runs deep, and main moved three times under #1032.

- **#1032**, `feat/wallpaper-transitions`, head `b036456c`. Native `bloom`, `curtain`, `dawn` and `dusk` in scootbg, all built on one shared low-resolution transition map computed per change. Feathered `wipe` and `grow`, an optional `glow`, and a default transition for each look. The lab matches native, and the concept exploration (bloom chosen over focus, dawn/dusk and curtain) is recorded in the PR.
  - The scoot-reviewer agent cleared it in two rounds. Its third, read-only check of the `718c9315` merge with main was also clean.
  - Local checks pass on the merged tree.
  - Next: CI green on the head, then squash-merge. If main conflicts again, merge it in, re-run the lab checks and add a short note to the PR's review comments.
- **#1053**, `feat/chrome-crossfade`, head `863f1dd9`. The focus ring, the app-tinted ring and scootbar's bar cross-fade in OKLab with the wallpaper on `look apply` and on `look auto`'s day/night switch. An ink rule keeps text at 3:1 or better. The corner fringe is recolored in place, so no per-frame allocation. The lab's `chrome-crossfade` gap is closed.
  - Reviewed clean in three rounds.
  - It already contains #1032's branch, so it merges after #1032.
  - Next: merge main in, which will conflict, since the branch last took main at `5326090c`. Get CI green, then squash-merge.
- Follow-ups already filed:
  - [transition-from-pointer](transition-from-pointer.md)
  - [transition-day-night-dawn-dusk](transition-day-night-dawn-dusk.md)
  - `core/chrome-wallpaper-fade-sync`
  - `core/look-apply-client-restyle-midpoint`
  - `core/shell-apps-look-crossfade`

Resolve this entry once both PRs merge.

## Not in this ticket

The wallpaper/look picker and generative styles (`resolved/wallpaper-look-picker-done`, landed in #1050, `core/wallpaper-generative-styles`).
