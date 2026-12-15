# CI shape (why the splits exist)

`ci.yml` gates every PR by path (the `changes` job); a docs-only push runs
nothing. The main-only workflows skip docs-only pushes too:
`release-plz.yml` ignores `docs/**` and `dev/**` (not `**.md`, since a
crate's README is a crate file to release-plz), and `docs-site-deploy.yml`
runs only on `site/**`, its Nix file and itself. The heavy jobs run side by
side so a run costs the longest job, not the sum:

- `linux` (default features: build, clippy, nextest, smoke) is the
  compositor gate, with no Nix evaluation of its own.
- `nix-check` evaluates the flake once (`nix fmt`, `nix flake check`,
  `nix flake show --all-systems`) in parallel with `linux`, for the Linux
  systems. No job runs on a Mac: scoot is a Linux compositor, so the
  Darwin client build and the Darwin flake checks are local-only.
- `linux-xwayland` and `linux-minimal` each restore the `linux` cargo cache
  read-only and rebuild Smithay under their own feature unification.
  Neither saves: a feature-rebuilt `target/` is useless to the default
  build and would only cost a second multi-GB cache line.
- `scootbar-modules`, `scootbar-lint`, `scootbar-test` and `scootbar-fuzz`
  each restore the shared `scootbar-cargo-` line read-only, and none relies
  on a sibling's `target/`. Only `scootbar-test` saves on main, so the repo
  keeps one `scootbar-cargo-` line under the 10 GB cache budget.
- `scootbg`, `scootlaunch`, `scootnotify`, `portal` and `look` keep their
  own cargo caches (no Smithay inside) and run only when their paths or
  shared dependencies change; the `-integration` jobs restore the `linux`
  cache read-only and add the live-compositor runs.
- The `changes` job runs its own filter tests
  (`scripts/test_check_ci_filters.py` and `scripts/check-ci-filters.py`,
  derived from `cargo metadata`): a shared-crate change that skips a
  dependent fails the run, so the filters cannot rot. An unknown path runs
  everything.

PRs run nextest only. The one-process `cargo test` pass
(`scripts/ci-cargo-test`, gated by `SCOOT_CI_ONE_PROCESS_TESTS`) runs in
the merge queue, on pushes to main, nightly (04:23 UTC) and on dispatch.
PRs skip it because it was several minutes of each Linux job on the PR
critical path. In the queue it runs only in the jobs the `changes` job
marked changed, so a docs-only group runs no cargo test, and a test that
only breaks when it shares a process blocks the merge instead of turning
main red.

Queue cost, from job timings of the 15 green merge-group runs and 10 green
main pushes up to 2026-12-15 (medians; a whole run is first job start to
last job end):

| | queue, without the pass | main, with the pass |
|---|---|---|
| `linux` (one-process step alone: 6.5 min) | 15.5 min | 24.2 min |
| `linux-xwayland` | 15.0 min | 24.5 min |
| `linux-minimal` | 15.2 min | 19.5 min |
| `scootbar-test` | 10.9 min | 14.7 min |
| whole run, compositor change | 22.6 min | 27.9 min |

A compositor group should therefore take about 28 min in the queue
instead of 23. Groups that touch only a client crate grow by that crate's
one-process step (`scootbar-test` about 4 min, the others 1-3).

`concurrency.cancel-in-progress` applies to PR pushes only, never main, and
the nightly has its own group so it cannot displace a push run. Caches save
only on pushes to main and dispatches on main. `nix-build.yml` owns the
release package builds, not per-PR CI.
