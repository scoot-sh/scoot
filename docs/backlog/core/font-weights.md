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
