---
title: "Notification center on the Wash language, opened at the bell: land PR #1024"
status: "open"
area: "scootbar"
priority: "high"
blocked: null
---

# Notification center on the Wash language, opened at the bell: land PR #1024

Filed 2026-12-01 at the 05:45 UTC deadline. Serves **daily-drive**: the default desktop's notification center.

## Where it stands

PR #1024 (branch `feat/center-wash`, head `7cb184fe`) is done and has two independent `scoot-reviewer` passes. The second, at `d535b656`, came back clean; both verdicts are posted on the PR. It is **not merged** for two reasons:

- **No CI result.** Main moved four times during the session, and each merge of main cancelled the run before it. The last head, `7cb184fe`, got no check runs at all. No run ever failed.
- **A conflict again.** At 05:28 UTC it conflicted with main in `lab/LOOKS.md` and `lab/README.md`, lab prose only.

The orchestrator re-ran the checks on the last merged tree:

- nextest for scootnotify, scootbar and scootui: 2408 passed, plus the known container-only failure `spawn::tests::the_child_leads_its_own_process_group`;
- clippy and fmt: clean;
- lab: 783 tests passed, typecheck clean.

The PR includes:

- the center on the Wash language, opened at the bar's bell. The click passes `SCOOTNOTIFY_BELL`; a keyboard or IPC open asks the bar for its layout; the panel falls back to the configured corner;
- the 12 px gap grid;
- lab == native;
- relabels at most once a minute while open, and zero wakeups while closed;
- the body layer, so scroll and hover repaints are at main's cost at integer scales;
- the site docs.

## What to do

1. Merge `origin/main` into `feat/center-wash` and resolve the lab prose by keeping both sides, as the three earlier merges did.
2. Re-run the checks above.
3. Post a merge-only update comment on #1024, as the earlier ones did.
4. Wait for **green** CI on that head, without pushing again while it runs, and squash-merge.

Follow-ups that are already filed: `center-full-repaint-cost` and `center-layout-ask-blocks-retry`, which reach main with the PR. `origin/wip/center-wash-n2` is stale and can be deleted.

## Not in this ticket

Card motion into the bell (`notify-bell-motion`).
