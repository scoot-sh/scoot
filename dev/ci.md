# CI shape (why the splits exist)

`ci.yml` gates every PR by path (`changes` job); a docs-only push runs
nothing. The main-only workflows skip docs-only pushes too:
`release-plz.yml` ignores `docs/**` and `dev/**` (not `**.md`, since a
crate's README is a crate file to release-plz), and
`docs-site-deploy.yml` runs only on `site/**`, its Nix file and itself,
because the site builds from `site/` alone. The heavy jobs overlap instead of queueing behind one another:

- `linux` (default features: build, clippy, nextest, `cargo test` off
  PRs, smoke)
  is the compositor gate. It does no nix evaluation of its own.
- `nix-check` evaluates the flake once (`nix fmt`, `nix flake check`,
  `nix flake show --all-systems`) in parallel with `linux`. It replaced
  the serial `nix flake check` that measured 5-9 min inside `linux`. It
  covers the Linux systems only; `macos` keeps its own `nix flake check`
  for the Darwin ones.
- `linux-xwayland` and `linux-minimal` are the two halves of the old
  serial `linux-features` job (measured 24-36 min, the critical path).
  Each restores the `linux` cargo cache read-only and rebuilds Smithay
  under its own unification, so the run costs the max of the two, not
  the sum. Neither saves: a feature-rebuilt `target/` is unusable to the
  default build and would only buy a second multi-GB cache line.
- `macos` is client-only (`cargo check`, `scoot msg --help`) plus the
  Darwin `nix flake check`, which a Linux run cannot do.
- `scootbar-modules`, `scootbar-lint`, `scootbar-test` and `scootbar-fuzz`
  are the four quarters of the old serial `scootbar` job (measured
  ~21.5m in run 40230223919, the full-run critical path after the split
  above: module check ~5m, clippy ~3m, nextest ~7m, release ~1.3m,
  fuzz ~2.2m, plus restore). Each cargo quarter restores the shared
  `scootbar-cargo-` line read-only and no job relies on a sibling's
  `target/` dir, so the run costs the max of the four, not the sum. Only
  `scootbar-test` saves on main, so the repo keeps a single
  `scootbar-cargo-` line under the 10 GB budget. No test, matrix entry,
  fuzz run or check removed; REQUIRE-style envs kept.
- `scootbg`, `scootlaunch`, `scootnotify`, `portal`, `look`
  keep their own cargo caches (no Smithay inside) and run only when
  their paths (or shared deps) change; the `-integration` jobs restore
  the `linux` cache read-only and add the live-compositor runs.
- The `changes` job also runs its own filter tests
  (`scripts/test_check_ci_filters.py` plus `scripts/check-ci-filters.py`,
  derived from `cargo metadata`): a shared-crate change that skips a
  dependent fails the run, so the filters cannot rot silently. Fail open
  (unknown path runs everything, including `portal`) stays.

PRs run nextest only. The one-process `cargo test` pass
(`scripts/ci-cargo-test`, gated by `SCOOT_CI_ONE_PROCESS_TESTS`) runs on
pushes to main, a nightly schedule (04:23 UTC, everything, on main) and
manual dispatches. It was 3.7-7.5 min of each of `linux`,
`linux-xwayland` and `linux-minimal` (runs 46428968397, 46510554541,
46517117096), the PR critical path. The cost: a test that only breaks
when it shares a process now fails on main after the merge, not on the
PR.

`concurrency.cancel-in-progress` applies to PR pushes only, never main.
The nightly run has its own concurrency group, so it cannot displace a
push run waiting in main's.
Cache saves happen on pushes to main and dispatches on main only; PR
runs and the nightly restore and save nothing.
`nix-build.yml` still owns the release builds, not per-PR CI.
