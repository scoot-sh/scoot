---
title: "CI wall-clock: the speed-ups left after #1018"
status: "open"
area: "testing"
priority: "medium"
blocked: null
---

# CI wall-clock: the speed-ups left after #1018

Filed 2026-12-01. Serves **daily-drive**: faster PR CI means fixes and
features reach main sooner. No runtime effect.

## Done

#1018 moved the one-process `cargo test` pass off pull requests: it runs on
pushes to main, a nightly schedule (04:23 UTC) and manual dispatches
(`scripts/ci-cargo-test`, `SCOOT_CI_ONE_PROCESS_TESTS`). The PR critical path
dropped from about 18–23 min to about 12 min (measurements in #1018's body).
The nightly saves no caches.

## The gap

Measured in runs 46428968397, 46510554541 and 46517117096 (`gh api
…/runs/{id}/jobs` step timings):

- Five jobs per full run each restore the ~7 GB `linux-cargo-` cache, about
  2.5 min each: `linux`, `linux-xwayland`, `linux-minimal`,
  `scootbg-integration` and `scootbar-integration` (run 46517117096).
- The scootbar-test module matrix runs one module after another in a single
  step.
- The nightly runs even when main's HEAD already has a green push run with
  the `cargo test` pass.
- Runner queueing adds 10+ min on busy days (run 46510554541, macOS;
  run 46423590347, scootnotify). Fewer, larger jobs may beat many small ones.

## What to do

1. Measure each candidate first: per-step timings from a few recent PR runs.
2. Parallelize scootbar-test's module loop, or split it across a matrix, if
   the module steps dominate that job.
3. Have the nightly skip when main's HEAD already has a successful push run
   (`gh api …/actions/runs?head_sha=…`).
4. Look at sharing one built target between the Linux jobs (one build job
   uploading the artifact, test jobs downloading it) against the cost of the
   7 GB restores.

Keep the descriptions of what CI runs in CLAUDE.md, `dev/ci.md` and
`dev/README.md` accurate in the same PR.

## Not in this ticket

Putting `cargo test` back on PRs. #1018 chose post-merge detection; a red
main or nightly run on a commit whose PR was green is a bug in what landed.
A future compiled Rust doctest would also only run post-merge; there are
none today.
