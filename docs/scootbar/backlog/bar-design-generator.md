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
