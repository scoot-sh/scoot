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
(`scripts/ci-cargo-test`, gated by `SCOOT_CI_ONE_PROCESS_TESTS`) runs on
pushes to main, nightly (04:23 UTC) and on dispatch, because it was several
minutes of each Linux job on the PR critical path. The cost: a test that
only breaks when it shares a process fails on main after the merge.

`concurrency.cancel-in-progress` applies to PR pushes only, never main, and
the nightly has its own group so it cannot displace a push run. A PR title
or body edit has its own group too, so it never cancels or replaces a full
run: it runs only the title check, and `pr-edit-carry` waits for the newest
full run of the same commit and makes the edit's ci-ok follow it. Caches save
only on pushes to main and dispatches on main. `nix-build.yml` owns the
release package builds, not per-PR CI.
