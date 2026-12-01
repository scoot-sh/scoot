---
title: "Asset intake: decimate in a worker thread with a wall-clock kill"
status: "open"
area: "core"
priority: "low"
blocked: null
---

# Asset intake: decimate in a worker thread with a wall-clock kill

Filed 2026-12-01 from the review of PR #1046 (CC0 asset intake). Serves **daily-drive** tooling: a developer running `lab/scripts/asset-intake.mjs` on a crafted or unusual mesh should get a clear refusal, not a hang.

## The gap

#1046 bounds the intake against four input shapes: accessor amplification, duplicate triangles, instancing past 2M source triangles, and edge fans (more than 16 triangles on one edge). A fifth slips through. A "vertex star", one center vertex with N ring triangles (a cone or disc with many segments), makes meshoptimizer's `simplify` superlinear in `decimate()`:

| N | Time |
|---|---|
| 20k | 0.7 s |
| 100k | 18.9 s |
| 400k | over 150 s |

The harm is limited to the developer's own intake process: Ctrl-C ends it, nothing is written, and neither CI nor the compositor is affected.

## What to do

Close the whole class rather than adding a fifth per-shape limit. Run `decimate()` in a `worker_threads` worker, terminate it after a wall-clock budget (about 60 s, plus a test-only override), and refuse with "decimation took too long; pick a part with --node". Keep the output deterministic: the worker returns the same typed arrays.

Optional: note in `lab/README.md` that double-sided cards count twice toward the 16-per-edge limit.

Also, a comment-only nit from #1046's rebase review: `.github/workflows/ci.yml` (the `lab_gl` arm, about line 416) says scene3d props "are drawn" from `lab/assets/`. Nothing reads them yet, so it should say "will be drawn".

## Not in this ticket

Committing any asset (that waits for the prop registry in `wallpaper-art-components`).
