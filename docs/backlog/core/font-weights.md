---
title: "Medium and semibold font weights in scootui"
status: "open"
area: "core"
priority: "medium"
blocked: null
---

# Medium and semibold font weights in scootui

Filed 2026-12-01. Serves **daily-drive** (polished UI text needs 500/600 weights).

## The gap

scootui draws Regular and Bold only (`crates/scootui/src/text.rs`, `Face`),
plus a synthetic heavy. The lab's `lab.ui-weight` is 500 in afterglow and
linen. Gap `font-weights` in `lab/src/fidelity.ts`;
`dev/design/scootui-polish-gaps.md` §3.4.

## What to do

- A weight (100-900) resolved at load to the closest available face (a
  static sibling file or a variable-font instance), Italic lookup too.
- Shell apps use the look's UI weight by default. No per-frame cost; binary
  size and RSS measured.
- Lab and native match; the gap closes in `lab/src/fidelity.ts`.

## Not in this ticket

Kerning, subpixel pen, tabular digits.

## Status (2026-12-01, 05:31 UTC)

Implemented and reviewed, not merged: PR #1045, branch `claude/font-weights`,
head `dcd1cb5`. The independent review (`scoot-reviewer`, two rounds) came
back clean, and its verdict is posted on the PR. All 26 CI jobs are green at
`dcd1cb5`, but by the 05:45 deadline main had moved 49 commits and the PR
conflicts with it again. Next: rebase onto main, resolve the conflicts
(`lab/src/fidelity.ts` before; check scoot-look too), re-run the scootui,
scootbar, scootnotify, scootlaunch, scoot-look and lab checks, wait for CI,
merge. The entry is resolved inside the PR's own diff. Open low notes from
the review: a stale doc comment at `crates/scootui/src/font/faces.rs:45`,
and collection faces matched by raw name bytes.
