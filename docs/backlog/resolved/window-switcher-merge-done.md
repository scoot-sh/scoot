---
title: "Merge the window switcher (PR #1033)"
status: "resolved"
area: "resolved"
priority: null
blocked: null
resolved: "2026-12-01"
---

# Merge the window switcher (PR #1033)

Filed 2026-12-01 at the 05:45 UTC deadline of the session that built it. It serves both goals:
- **Daily driving:** Alt/Super+Tab is muscle memory.
- **Computer use:** `focus-recent`, `switcher` actions and events, and the `recent` rank on `windows`.

## State

- **Branch:** `feat/window-switcher`. **PR:** #1033. **Head:** `f46e4b08a884673543e8e931ee5ba5020683edc8`, rebased on main `5c9ad289`.
- **What the PR contains:**
  - the compositor's MRU history and cycle;
  - IPC protocol 16;
  - `scootlaunch --switcher` UI;
  - default binds;
  - site docs;
  - lab mock and fidelity entries.
- **Review:** clean, in three rounds by `scoot-reviewer`, each posted as a PR comment.
  1. Found 1 blocking and 6 non-blocking issues, all fixed.
  2. Clean.
  3. Clean, an integration check after the rebase onto #1021, #1039 and #1040.
- **Verified locally at the head:**
  - nextest on the 5 crates: 4792 of 4793 passed. The one failure is the known environment-only cursor-theme test.
  - clippy and fmt clean.
  - smoke test rc=0, including the switcher line.
  - lab: 821 tests passed, typecheck clean.
- **Not done:** the merge itself. GitHub Actions had a queue of more than 50 runs, so CI on the head never started before the deadline. Each earlier rebase restarted it because main kept moving.

## What to do

1. Fetch the PR head. If main has moved, rebase.
   - A conflict confined to `docs/backlog/README.md`, `lab/LOOKS.md`, `lab/README.md`, `lab/src/fidelity.ts`, `lab/src/state.ts` or `lab/src/scene/Desktop.vue` is resolved by keeping both sides.
   - If main changed crate files the PR touches, re-run nextest, clippy, fmt and the smoke test, and have the reviewer check the range-diff again.
2. Wait for green CI on the head, then squash-merge with the PR title.
3. Resolve this entry. The PR already archives `core/window-switcher`.

## Not in this ticket

The follow-ups: `core/switcher-review-nits` and `core/keyboard-input-allocates` are filed on main. `core/switcher-thumbnails`, `core/switcher-same-app` and `testing/lab-twin-ci-filters` are filed inside the PR, so they land with it.

## Resolution

Resolved 2026-12-01 inside PR #1033 itself, so the entry is archived by the
same squash-merge that lands the switcher.

- **Rebase:** onto main `fb86f0db`, past #1025, #1028, #1032 (wallpaper
  transitions) and #1071. The only conflict was `lab/src/fidelity.ts`,
  where #1032 and this PR each appended a native-effects entry; both are
  kept. #1032 did not touch `scoot-ipc`, so the switcher's protocol 16
  stands.
- **Verification:** the compositor set (nextest under `soft-egl`, clippy
  with `-D warnings`, fmt, the smoke test), scootlaunch's and the lab's CI
  job steps, and `scripts/backlog check` re-run on the rebased head; the
  counts are in the PR's rebase comment.
- **Merge:** on green CI, squash-merged with the PR title.
