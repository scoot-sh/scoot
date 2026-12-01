---
title: "Generated bar design: layout, shape and module chrome as a generator and agent tool"
status: "open"
area: "scootbar"
priority: "medium"
blocked: null
---

# Generated bar design: layout, shape and module chrome as a generator and agent tool

Filed 2026-12-01 from design-push queue item 7. Serves **daily-drive**
(the bar is the most-seen surface after the windows; the zero-settings
default is the product) and lets an agent design a whole desktop, not
just its colors.

## The gap

The lab and `scoot look new` generate palettes, terminal colors and
wallpapers, but the bar's structure is hand-written: which modules sit in
which section (`crates/scootbar/default-bar.toml`), its shape (one
full-width rounded fill; the lab's `gap:bar-islands`, `gap:bar-island`
and `gap:ws-underline` effects have no native counterpart) and its module
chrome (no per-module capsule, separator or hairline exists natively).

## What to do

1. Native shape and chrome primitives in scootbar, mocked in the lab:
   `[bar] shape` (full width, islands per section, one centered island)
   and module chrome (per-module chips, separators), in the shared surface
   language of #1011, #1012 and #1016. Absorbs `bar-sections-islands`.
2. A declarative bar-design spec (layout + shape + chrome), with a schema,
   validator and cost entries like the wallpaper scene spec, a seeded
   generator in the lab (`lab.generateBar`, `lab.composeBar`, WebMCP
   tools) and its Rust port that writes `bar.toml`, with parity fixtures.
3. Pick the strongest generated default and record why.

## Not in this ticket

A vertical bar (`gap:bar-vertical`), bar backdrop blur, new modules.

## Status (2026-12-01, bar-design-orchestrator)

- **Done (merged):** #1039: native `[bar] shape` (span, islands,
  island), `[bar] chrome` (none, chips, separators), workspace
  `pill-shape = "underline"`, mocked in the lab and allowed as look keys.
- **Reviewed, waiting on CI:** #1059 (branch `feat/lab-bar-generator`,
  head `75a2976`). It adds the lab's bar-design spec, a seeded generator
  and the `lab.generateBar`/`composeBar`/`exportBar` agent tools. Three
  review rounds came back clean and the review comment is on the PR.
  Merge it once CI is green; if main has moved, rebase it first and
  re-run `pnpm test` with `SCOOTBAR` set.
- **Next:** a Rust port of the generator plus a `scootbar design` CLI, with
  parity fixtures against the lab's goldens. Then decide on the default:
  #1059 proposes seed 1 `calm` (full width, clock centered). Judge that
  from full-desktop native screenshots under afterglow and linen.
- **Follow-up filed:** `lab-bar-badge-and-preview-fidelity`.
