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
  build and would only cost a second multi-GB cache line. The three jobs
  also share out clippy on scoot's feature sets (defaults in `linux`, none
  and `gpu-scanout` alone in `linux-minimal`, `xwayland` alone in
  `linux-xwayland`) instead of calling `scripts/clippy-features scoot`: a
  set is about a minute of Smithay, so one job running all four would become
  the longest. `scripts/test_clippy_features.py` fails if a set is missing.
- `scootbar-modules`, `scootbar-lint`, `scootbar-test` and `scootbar-fuzz`
  each restore the shared `scootbar-lt-cargo-` line read-only, and none relies
  on a sibling's `target/`. Only `scootbar-test` saves on main, so the repo
  keeps one `scootbar-lt-cargo-` line under the 10 GB cache budget.
- `scootbar-integration` and `scootbg-integration` run every
  integration test file of their crates (`--test '*'`, scootui's too, with
  every feature a test file gates on; `icon-image` has its own `icons` run) with the `*_REQUIRE_SCOOT` and
  `*_REQUIRE_SWAY` variables set, so a test that needs a compositor fails
  rather than skips. So does one that needs a host tool the job provides:
  `foot` from the dev shell, `prlimit`, and `unshare -Urn` plus `ip` for
  scootbar's network-retry test, for which the job allows unprivileged user
  namespaces (Ubuntu 24.04's AppArmor refuses them by default). A
  hand-written `--test` list there once left 24 such files skipping in the
  unit jobs and never run; `scripts/test_check_ci_filters.py` fails if a
  list, a filter (`-E`, `--skip`, `--exclude`, a name) or a missing
  feature comes back. What these runs still do not cover:
  - scootbar's three reduced-feature runs (no default features, `clock`
    alone, `workspaces` alone) take a list (`$TESTS`): the files that
    build without the default modules.
  - `clock_steps_and_summer_time_show_on_time` sets the system clock, so
    it runs only with `SCOOTBAR_TEST_SET_CLOCK=1`, never in CI.
  - Tests that read `THP_enabled` from `/proc/PID/status` skip on a kernel
    without that field.
- `scootbg`, `scootlaunch`, `scootnotify`, `portal` and `look` keep their
  own cargo caches (no Smithay inside) and run only when their paths or
  shared dependencies change; the `-integration` jobs restore the `linux`
  cache read-only and add the live-compositor runs.
- The `changes` job runs its own filter tests
  (`scripts/test_check_ci_filters.py` and `scripts/check-ci-filters.py`),
  so the filters cannot rot. An unknown path runs everything. The check
  keeps no job list of its own; it reads it from `ci.yml`:
  - A job's crates are the `-p` arguments of its cargo commands, plus
    their workspace dependencies (`cargo metadata`). Dev-dependencies
    count only for crates whose tests the job compiles. A change to any
    file of those crates must set an output the job's `if` names.
  - Every cargo command in every job names its crate with `-p`. One that
    does not (`--workspace`, `-p "$PKG"`) fails, in any job, unless the
    script's `UNATTRIBUTED` list names it with a reason.
  - A binary a job only builds counts too: the client jobs run their live
    tests on the built `scoot`, so a compositor change runs them. A
    deliberate exception goes in the script's `FIXTURE_EXEMPTIONS` with
    its reason (today: `scootbg` in the `linux` jobs' smoke runs).
  - A file a crate reads from outside its directory (`include_str!`,
    `include_bytes!`, `#[path]`, or, in a file that uses
    `CARGO_MANIFEST_DIR`, any string literal with a `/` that names an
    existing path from the crate or the repo root) must run the jobs that
    test the crate, or, for a read outside test code, every job that
    builds it. A read directory means every file under it. Files read
    only at runtime or by Nix go in `HAND_PROBES`. A read whose test CI
    never runs (it needs an environment variable that no workflow, script,
    packaging file, Nix file or cargo config names) goes in
    `READ_EXEMPTIONS`. The entry fails once one of those names the variable
    outside a comment, or once the test stops reading the path or the
    variable.
  - A job that runs any cargo command has an `if` of exactly
    `${{ !cancelled() && <changes outputs != 'false', joined by ||> }}`.

The one-process `cargo test` pass
(`scripts/ci-cargo-test`, gated by `SCOOT_CI_ONE_PROCESS_TESTS`) runs in
the merge queue, on pushes to main, nightly (04:23 UTC) and on dispatch.
PRs skip it, because it was several minutes of each Linux job on the PR
critical path. Every job takes it through the script but `linux`, whose
step carries the same gate. In the queue it runs only in the jobs the `changes` job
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
| `scootlaunch` | 6.5 min | 9.6 min |
| `scootnotify` | 8.2 min | 9.8 min |
| whole run, compositor change | 22.6 min | 27.9 min |

A compositor group should therefore take about 28 min in the queue
instead of 23. A `scootbar` change also runs the compositor jobs (the
classify job sets `scoot` for it), so it costs the same. A group that
touches only an isolated client, such as `scootlaunch` or `scootnotify`,
grows by that job's one-process step, about 2-3 min.

`concurrency.cancel-in-progress` applies to PR pushes only, never main, and
the nightly has its own group so it cannot displace a push run. Caches save
only on pushes to main and dispatches on main. `nix-build.yml` owns the
release package builds, not per-PR CI.

The `pr-title` job (`scripts/check-pr-title`) runs on every PR run and in
the merge queue, ungated like repo-rules because it is seconds of Python.
GitHub squashes a one-commit PR under its commit's subject instead of the
PR title, so on such a PR the job checks that subject too. A PR edit starts
no run, so a retitle after the last push is caught in the
queue, where the job checks the queued squash commit's own subject. The
same job fails on a skip-CI instruction in the PR's title, body or commits
(`scripts/check-repo-rules --skip-ci-text`): a squash would carry it to
main, and GitHub would skip CI there.

`promo.yml` runs only by hand: it shoots the promo set in a NixOS VM
([promo-shots.md](promo-shots.md#on-nixos)) and keeps it as an artifact.
`nix-check` evaluates that VM and the `promo` job tests its scripts.

`packaging.yml`'s advisory check (`cargo deny check advisories`) runs
weekly (Mondays 06:00 UTC) as well as on dependency changes. When a
scheduled or dispatched run on main fails, its `advisory-issue` job opens
an issue labelled `cargo-deny-advisory` in scoot-sh/scoot that lists each
advisory and links the run, or updates the one already open. The next
scheduled or dispatched run that passes closes it. PRs and pushes only
show the red job. The logic is `scripts/advisory-issue`; its tests
(`scripts/test_advisory_issue.py`, run by repo-rules) use recorded
cargo-deny output and a stubbed `gh`.
