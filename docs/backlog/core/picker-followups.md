---
title: "Look picker follow-ups: 4K repaint cache, backdrop key, stalls, retired lenders"
status: "open"
area: "core"
priority: "low"
blocked: null
---

# Look picker follow-ups: 4K repaint cache, backdrop key, stalls, retired lenders

Filed 2026-12-01 from the review of #1050 (the scootlaunch `--looks` picker, branch `feat/wallpaper-look-picker`). Serves **daily-drive** (snappy picker on big screens) and **computer use** (no stalls under IPC).

## The gap

- **4K repaint**: a keypress repaints the whole pane: median 12.9-13.6 ms, p95 15-21 ms at 3840x2160 scale 2 (4 vCPU Xeon 2.1 GHz), so a held key there can drop below 60 fps (frames coalesce, nothing queues).
- **Backdrop cache key** (`crates/scootlaunch/src/looks/backdrop.rs`): `picture_gen ^ scale.to_bits()` can collide in theory and leaves out the free-area offset, so a bar that appears after open misplaces the backdrop until the next change; a bottom bar offsets it by the bar's height.
- **Stalls**: the `OPEN_TIMEOUT` check runs only when the loop wakes, so a compositor that never configures leaves the picker waiting (the toggle still closes it); `serve` gives each same-uid IPC peer up to 200 ms of blocking.
- **Retired lenders**: `wear_wallpaper` migrates a retired `from` name but the record keeps the pre-migration name, so a `--for` revert or Esc whose lender left the catalog refuses the whole revert.

- **Esc after a failed preview** (re-review of #1050, traced not reproduced): when a preview fails after writing the record, `rollback()` writes generation +2 but `Runner::reap` (`crates/scootlaunch/src/looks/preview.rs`) refreshes the picker's generation only on success, so later previews and Esc are refused as superseded and Esc leaves the last good preview applied. Fix: adopt the rollback's generation on `Ended::Failed` (or have `scoot look apply` report the generation it ended on).
- **Wording**: a refused forward preview reports the `--for` revert's text ("preview superseded: … not reverting").
- **Open race**: `original()` and `record_generation()` are two reads; an apply between them gives a stale original with a fresh generation. Read both from one record load.

## What to do

Cache each column's pixels and repaint only the columns whose focus changed; key the backdrop on a struct (generation, scale, free-area rect) and handle any bar edge; arm the open timeout as a poll deadline and make IPC reads non-blocking; record the migrated lender name (and accept a missing lender on revert with a note).

## Not in this ticket

The picker itself (#1050).
