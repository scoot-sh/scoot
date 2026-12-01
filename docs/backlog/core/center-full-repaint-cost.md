---
title: "Notification center: bring full repaint and layout back to main's cost"
status: "open"
area: "core"
priority: "low"
blocked: null
---

# Notification center: bring full repaint and layout back to main's cost

Filed 2026-12-01 (PR #1024 review). Serves **daily-drive**: opening the
center and every content change should cost what it did before the Wash
design.

## The gap

`bench_center` (release, Inter, main 95471d95 vs PR #1024's head, 5
interleaved runs pinned to one core, medians of p50 in µs; raw files were
`/tmp/wt-center-shots/bench2/` in that session, and the numbers are in the
PR body):

| rows | full repaint main → head | layout main → head |
|---|---|---|
| 5, scale 1 | 702 → 975 (+39%; the panel is 21% taller) | +25–30% |
| 5, scale 2 | 2808 → 3675 (+31%) | |
| 64, scale 2 | 3702 → 4220 (+14%) | 64 entries: +15–20% |
| 256, scale 1 / 2 | 922 → 1063 (+15%) / 3634 → 3906 (+7%) | 256 entries: +13–17% |

These paths run on open, resize, re-theme and a content change, never
at idle or per animation frame. A scroll and a repaint at rest are at
main's cost (within ±6%) since the body layer (`center/body.rs`).

A full repaint is the chrome, then every block's fill, wash, lit edge and
halo, then the rows. Profiling (callgrind on `bench_center`) puts
most of the extra in `Canvas::fill_rounded_hfade_rows` (the wash's
rounded rows) and `Text::draw_set`.

## What to do

The cheapest next step: a full repaint already paints the chrome into its
kept buffer and the blocks into the body layer, so build the frame from
those (chrome copy, body splice, halos, rows) instead of painting
everything into the frame. That costs one paint of each layer per open,
not two. Then measure `layout` on its own: it lays out every entry's
text on each content change, and caching shaped lines per entry across
layouts is the likely win.

## Not in this ticket

The scroll and rest-repaint paths (done in PR #1024).

## Also: the fractional-scale scroll path

The body layer applies only at integer scales. At scale 1.5 (`bench_center` with `Fractional(150)`, 3 interleaved runs, the PR #1024 second review):

| entries | scrolled, main → head |
|---|---|
| 5 | 554–560 → 689–788 µs (about +37%; the panel is 21% taller) |
| 64 | 647–676 → 550–673 µs |
| 256 | 556–631 → 561–654 µs |

A full repaint at 5 entries and scale 1.5 is about 1.08 → 1.5 ms. The worst frame is the one where a scroll leaves the band and up to three body heights are repainted. `bench_center` reports only p50 and p95, so nothing measures that frame yet: add a max to the bench.
