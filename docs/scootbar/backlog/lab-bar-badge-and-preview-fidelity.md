---
title: "Lab: bell badge position and preview bar nits after #1039"
status: "open"
area: "scootbar"
priority: "low"
blocked: null
---

# Lab: bell badge position and preview bar nits after #1039

Filed 2026-12-01 from #1039's final review (non-blocking). Serves
**daily-drive** (lab == native for the default bar's bell).

## The gap

- The lab places the bell badge at 52 % of the icon
  (`lab/src/scene/bar/Bar.vue`, `badgeHole`); native at 75 %
  (`crates/scootbar/src/modules/bell.rs`, `badge_left = side*3/4`). Now
  that the lab really cuts the icon, its badge hides most of the bell.
  Not listed in `LAB_APPROXIMATIONS`.
- `lab/src/critique/desktop.ts` `drawBar`: the comment says every shadow is
  painted before every fill, but canvas paints each shape's shadow with
  its fill; the gap is floored at 2 px (native lays out 0); `island` with
  `chrome = "separators"` draws no between-sections line.

## What to do

Move the lab badge (and its mask hole) to native's 75 %, then fix or
document the three `drawBar` differences. Re-run `pnpm test`.

## Not in this ticket

Any native change.
