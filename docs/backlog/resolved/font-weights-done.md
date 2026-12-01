---
title: "Medium and semibold font weights in scootui"
status: "resolved"
area: "resolved"
priority: null
blocked: null
resolved: "2026-12-01"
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

## Resolution

Landed on branch `claude/font-weights` (2026-12-01).

- scootui: `Face` is a weight (1 to 1000, or the text's body weight) and
  a slant; a draw picks among at most four loaded faces by CSS Fonts 4's
  weight-matching rule (`text/face.rs`), so the lab (a browser) and the
  apps pick the same face. An italic run with no italic face is slanted
  at rasterize time (`text/oblique.rs`); the cache key carries the face
  and the slant. No per-frame cost.
- Loading (`font/faces.rs`): a variable font is instanced at each weight;
  a mapped `.ttc` (NixOS's `Inter.ttc`, which `fc-match Inter` answers)
  gives its own faces; else static siblings by name. Caps: three weighted
  faces, two of them heap-read, one italic; a heap-read collection gives
  none.
- Look token `fonts.ui-weight` (100 to 900) renders as the bar's
  `bar.font-weight` and the launcher's `font-weight`; the shipped looks set
  500. The notifier's default `title.weight` is 600 (a face every install
  and the lab have), and `<i>` draws italic.
- Lab: `lab.ui-weight` retired into `fonts.ui-weight`; gap `font-weights`
  removed; `weight-between-faces` names the one remaining difference.

Evidence (binary sizes, RSS, load times, screenshots) is in the PR.
