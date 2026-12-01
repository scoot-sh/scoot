---
title: "Rooftop and bridge wallpaper layer nits after #1037 and #1064"
status: "open"
area: "core"
priority: "low"
blocked: null
---

# Rooftop and bridge wallpaper layer nits after #1037 and #1064

Filed 2026-12-01 from `wallpaper-places-bridge-rooftop` (resolved) once
`bridge` (#1037) and `rooftop` (#1064) merged. Serves **daily-drive**:
both layers frame the city wallpaper, and the default is the product. None
of these changes what a shipped scene looks like at its defaults.

## The gap

All in `lab/src/wallpaper/places/rooftop.ts` unless named otherwise.

- **Keep-clear margin.** The bar band is
  `comp.barBottom + max(BAR_CLEAR, KEEP_MARGIN * H)`, so a scene's stricter
  `keepClear.margin` is ignored by rooftop's own band math. Its keep-clear
  test proves nothing for an unboxed layer.
- **`SIDE_MIN`** is declared 0.08, but works out to 0.07W when `reach` is
  below 0.16.
- **The ladder rail can stand alone** (no rungs beside it) when u < 0.44.
- **Shared helpers.** Rooftop imports `BAR_CLEAR`, `KEEP_MARGIN`, `Pen`,
  `outputGroup` and `outputMap` from `bridge.ts`.
- **`towerX` is silently unused when `watertower` is false.** `only`
  cannot test booleans, so the param is not refused or flagged.
- **lab/README's rooftop section** says the water tower and halo stay
  under the bar band "at any `top` and bar height". That holds only at the
  default keep-clear margin (see the first item).
- **Bundle size** (from the bridge review): the lab main chunk is past
  vite's `chunkSizeWarningLimit` (900 kB, `lab/vite.config.ts`). Also
  recorded in `scene3d-followups`; fix it once, in either.

## What to do

1. Take the band from the scene's resolved keep-clear margin (default
   included) instead of `KEEP_MARGIN`, and make the keep-clear test cover
   a stricter margin. Then the README claim is true as written; otherwise
   narrow it to the default margin.
2. Make `SIDE_MIN` hold at every `reach`, or state the real floor.
3. Draw the ladder rail only with at least one rung, or drop it below
   u = 0.44.
4. Move `Pen` and the output helpers to a shared `places/pen.ts`, and drop
   `KEEP_MARGIN` in favor of the keep-clear default.
5. Let `When`/`only` test booleans and refuse or flag `towerX` when
   `watertower` is false, or add "(unused when watertower is false)" to
   its help.
6. Split the lab main chunk (or raise the limit with a measured reason).

Each lands in the lab and its docs (`lab/README.md`, `lab/LOOKS.md`) in the
same PR. Re-run the golden hashes for any change that moves a pixel.

## Not in this ticket

A bridge in the Nocturne harbor city (`wallpaper-places`), and `town`,
`street` and `diorama`.
