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
    Nix file or cargo config names) goes in `READ_EXEMPTIONS`. The entry
    fails once one of those names the variable, or once the test stops
    reading the path or naming the variable.
  - A job that runs any cargo command has an `if` of exactly
    `${{ !cancelled() && <changes outputs != 'false', joined by ||> }}`.

PRs run nextest only. The one-process `cargo test` pass
(`scripts/ci-cargo-test`, gated by `SCOOT_CI_ONE_PROCESS_TESTS`) runs on
pushes to main, nightly (04:23 UTC) and on dispatch, because it was several
minutes of each Linux job on the PR critical path. The cost: a test that
only breaks when it shares a process fails on main after the merge.

`concurrency.cancel-in-progress` applies to PR pushes only, never main, and
the nightly has its own group so it cannot displace a push run.

The `pr-title` job (`scripts/check-pr-title`) runs on every PR run and in
the merge queue, ungated like repo-rules because it is seconds of Python.
A PR edit starts no run, so a retitle after the last push is caught in the
queue, where the job checks the queued squash commit's own subject. Caches save
only on pushes to main and dispatches on main. `nix-build.yml` owns the
release package builds, not per-PR CI.
