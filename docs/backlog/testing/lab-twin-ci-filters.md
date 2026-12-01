---
title: "CI: run the lab job when a Rust file a lab twin test reads changes"
status: "open"
area: "testing"
priority: "low"
blocked: null
---

# CI: run the lab job when a Rust file a lab twin test reads changes

Filed 2026-12-01, from the window-switcher PR. Serves **daily-drive**
(lab == native stays true without anyone remembering to run the lab).

## The gap

Several lab tests read Rust sources to pin their twins:
`lab/tests/surface.test.ts` reads `crates/scootui/src/surface.rs`,
`lab/tests/signature.test.ts` reads `crates/scoot-look/src/app_color.rs`.
The classify job in `.github/workflows/ci.yml` does not set `lab=true` for
`crates/scootui/*`, so a change to `surface.rs` alone never runs the lab
job, and a drifted twin is caught only by the next lab change. The switcher
PR added explicit arms for the three files its own twin test reads.

## What to do

Have `scripts/check-ci-filters.py` find every `crates/...` path a
`lab/tests/*.ts` file reads and require a classify arm that sets `lab=true`
for it; add the missing arms.

## Not in this ticket

Running the lab job on every Rust change.
