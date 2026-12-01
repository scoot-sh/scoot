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

1. **Done (#1039):** native shape and chrome primitives in scootbar,
   mocked in the lab: `[bar] shape` (`span`, `islands`, `island`),
   `[bar] chrome` (`none`, `chips`, `separators`) and the workspaces
   `pill-shape = "underline"`. Absorbed `bar-sections-islands`.
2. **Done in the lab (`feat/lab-bar-generator`):** a declarative bar-design
   spec (`lab/src/bar/spec.ts`: modules per section, shape, chrome, margin,
   radius, padding, spacing, opacity, workspace pill, title dot), its JSON
   Schema, a validator with reasons, per-design cost from #1039's measured
   numbers, and a seeded generator (`lab/src/bar/generate.ts`: moods calm,
   dense, floating, flush; best of 24 candidates by a scored critique).
   Agent bridge: `lab.barSchema`, `lab.validateBar`, `lab.generateBar`,
   `lab.composeBar`, `lab.exportBar` and their `lab_*` WebMCP tools.
   Goldens in `lab/tests/fixtures/bar-generator/` pass
   `scootbar daemon --check`. It emits only keys scootbar already reads,
   so no Rust change was needed.
3. **Next:** the Rust port of the generator (same PRNG, rules and
   critique) behind a `scootbar design` CLI that writes `bar.toml`, with
   the lab's goldens as parity fixtures.
4. **Next:** pick the strongest generated default and record why. The
   generator PR proposes one (see its description); changing
   `crates/scootbar/default-bar.toml` is a separate, reviewed change.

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
