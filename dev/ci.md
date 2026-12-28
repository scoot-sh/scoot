# CI shape (why the splits exist)

`ci.yml` gates every PR by path (the `changes` job); a docs-only push runs
nothing. The main-only workflows skip docs-only pushes too:
`release-pr.yml` ignores `docs/**` and `dev/**`, and `docs-site-deploy.yml`
runs only on `site/**`, its Nix file and itself. The heavy jobs run side by
side so a run costs the longest job, not the sum:

- `linux` (default features: build, clippy, nextest, smoke) is the
  compositor gate, with no Nix evaluation of its own.
- `nix-check` evaluates the flake once (`nix fmt`, `nix flake check`,
  `nix flake show --all-systems`) in parallel with `linux`, for the Linux
  systems. No job runs on a Mac: scoot is a Linux compositor, so the
  Darwin client build and the Darwin flake checks are local-only.
  `blood/PACKAGE.md`, "On a Mac", has what Linux jobs prove of them. It runs
  on the `scootbar` and `nix-flake` gates: the flake check builds the
  scootbar module check (`checks.x86_64-linux.scootbar-modules`), which a
  separate job used to build a second time, and `nix-flake` is set by
  everything else the flake builds or reads. It does not run for the
  compositor (`scoot`): no flake check builds `scoot` or `scootctl`, so
  their files start it only through their manifests and the cursor
  shapes. `check-ci-filters.py` derives what the checks build from
  `flake.nix` and fails on a file that must start the job and doesn't.
- `blood`, `blood-packages` and `blood-distro` are all that a change in
  `blood/` starts, and a Rust change starts none of them, on main neither:
  a push to main runs every other job, and these only for what the push
  changed. The nightly runs them all.
  `blood/PACKAGE.md`, "CI", has what runs when, what each costs, and what
  may be cached. `blood-nightly.yml` runs what takes hours.
- `bloodtest-audit` runs beside them on a pull request and by hand, and only
  informs ("bloodtest's audit", below).
- `linux-minimal` restores the `linux` cargo cache read-only and rebuilds
  Smithay under its own feature unification. It does not save: a
  feature-rebuilt `target/` is useless to the default build and would only
  cost a second multi-GB cache line. The two jobs share out clippy on
  scoot's feature sets (the defaults in `linux`; none, `gpu-scanout` alone
  and `xwayland` alone in `linux-minimal`, which finishes minutes before
  `linux`) instead of calling `scripts/clippy-features scoot`: a set is
  about a minute of Smithay, so one job running all four would become the
  longest.
  `scripts/test_clippy_features.py` fails if a set is missing.
  `xwayland` alone is warm in `linux-minimal` only while `linux`'s cache
  still holds that build, from before it moved out of `linux`. After the
  next Smithay or lock change, `linux`'s new cache line lacks it and
  `linux-minimal` builds it cold on every run (about a minute more),
  which its lead over `linux` absorbs.
- `scoot-goldens` runs scoot's integration tests against the built bar
  when the bar, scootui or scoot-xdg changes and the compositor does not
  (they set `scoot_goldens`, not `scoot`): the look-golden suite runs the
  real bar beside the test's scoot, and `scoot look apply` checks its bar
  fragment with the bar it finds there. It builds what `linux` builds and
  runs every integration test file of the crates `linux` tests, in
  `linux`'s test environment. Nothing else `linux` or `linux-minimal`
  runs reaches the bar, so a bar-side change no longer starts them. When
  `scoot` is set on a pull request or a queue group, `linux` runs those
  tests itself and `scoot-goldens` is skipped; main, nightly and a
  dispatch, which classify no diff, run it beside `linux`, so the job runs
  before a bar-only pull request needs it.
- xwayland is a default feature, so it has no job of its own: `linux`'s
  test steps put `Xwayland`, xclock, xeyes and a Nix `pkill` on PATH and
  set `SCOOT_REQUIRE_XWAYLAND=1`, which turns a live XWayland suite's skip
  into a failure. The missing-binary fallback still runs there: the suite
  re-runs it with an empty PATH, and the GPU-free smoke run, which never
  sees the binary, takes its no-binary branch. A second smoke run, with
  `Xwayland` on PATH, covers the real server end to end.
- `scootbar-integration` builds scootui at opt-level 2. Its first step
  writes `.cargo/config.toml` (failing if the repo ever has one), and its
  build step checks cargo's report that scootui was built at 2. Everywhere
  else scootui stays at `Cargo.toml`'s 0: it is a workspace crate, rebuilt
  in every job, and only this job's tests win back the slower rebuild
  (#1367's body has the job-by-job numbers). The PNG stack is at 2 in every
  job. To reproduce the job locally:
  `--config 'profile.dev.package.scootui.opt-level=2'`.
- `scootbar-lint`, `scootbar-test` and `scootbar-fuzz`
  each restore the shared `scootbar-lt-cargo-` line read-only, and none relies
  on a sibling's `target/`. Only `scootbar-test` saves on main, so the repo
  keeps one `scootbar-lt-cargo-` line under the 10 GB cache budget.
  `scootbar-test` is two matrix legs, `scootbar` (with `scoot-dbus`) and
  `scootui` (with `scoot-rt` and `scoot-xdg`): each feature set is a
  rebuild of its crate, and one runner doing both crates' sets took 11-15
  min. Only the `scootbar` leg saves. On main it first compiles the
  `scootui` leg's sets with `--no-run`, so the saved line holds them too.
- The feature matrices have no set to spare where it counts (checked
  2026-12-21). A set earns its run when it compiles cfg-gated code no
  other set compiles, or gives a statement-level cfg (a match arm, a
  field, a `cfg!`) a value no other set gives it. The check read every
  `cfg`, `cfg_attr` and `cfg!` in the crates each set builds, under the
  features `cargo tree` resolves for it, with `test` both off (the lib
  the integration tests link) and on:

  | matrix | sets | the same code as another set |
  |---|---|---|
  | `scripts/clippy-features` (scootbar, scootui, scoot-rt) | 56 | none: 56 different cfg outcomes |
  | scoot's clippy sets and minimal nextest (`linux`, `linux-minimal`) | 4 | none |
  | scootbar's test sets | 22 | none |
  | scootui's test sets | 16 | 6 |

  The six scootui test sets (about 2 runner-minutes) are `locked-secret`,
  compiled whole by `auth-screen`; no default features and `control`,
  by `frost`; and `keyboard`, `wayland` and `test-support`, by
  `keyboard,test-support`. A failing test and a `compile_error!` planted
  behind each one's cfg were caught by the set that covers it. They still
  run: code later gated on, say, `all(feature = "locked-secret",
  not(feature = "auth-screen"))` would have no other run, and a check
  that keeps the skipped sets honest costs more to maintain than the
  minutes it saves. One cargo invocation can't cover several sets: it
  builds each package once, with the union of the features asked for.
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
  - scootbg's `a_limit_just_above_the_full_draw_budget_still_draws` skips
    a filter, even with `SCOOTBG_REQUIRE_SCOOT`, when the daemon's
    decoding thread still gets `EAGAIN` after its retries: the runner is
    out of threads under load, which is not what the test checks.
- `scootgreet` runs its unsafe gate (`scripts/check-scootgreet-unsafe`) on
  every run. The gate's own mutation tests (3-5 min, a build per mutant)
  run beside it in `scootgreet-unsafe-gate`, with a cache of its own, when
  `scootgreet` runs and the `changes` job sets `unsafe-gate-tests`: on a pull
  request or queue group that changes one of their inputs (the gate and
  its tests, scootgreet and the crates the tests' `BUILDS_ON` copies, the
  root manifest and lock, the toolchain pins or `ci.yml`), and on every
  event that classifies no diff (main, nightly, dispatch).
  `check-ci-filters.py` reads `BUILDS_ON`, fails when it lacks a crate the
  copy builds on, fails when a file of those inputs leaves the output
  false, and fails when another job runs the tests or that job's `if`
  differs.
- `scootbg`, `scootlaunch`, `scootnotify`, `portal` and `look` keep their
  own cargo caches (no Smithay inside) and run only when their paths or
  shared dependencies change; the `-integration` jobs restore the `linux`
  cache read-only and add the live-compositor runs.
- `ci-filters` runs the `changes` job's filter tests
  (`scripts/test_check_ci_filters.py` and `scripts/check-ci-filters.py`),
  so the filters cannot rot. Not `changes` itself: every job waits for
  that one, and the tests take a minute. It is ungated, as they read nearly
  every source, manifest, Nix file and workflow. An unknown path runs everything. CI's own
  check scripts and their tests, and `.claude/`, run nothing beyond the
  always-run `changes`, `ci-filters`, `repo-rules` and `pr-title` jobs, the only ones
  that run them. No code under `lab/`, `site/`, `crates/`, `nix/` or `vm/`
  reads them (`ScriptsReadByNoJobTest`). That no doc, workflow or lab
  file names the retired wallpaper bake is a repo rule
  (`scripts/check-repo-rules`, every change), not a lab test, so a doc
  edit starts no lab run for it.
  A `Cargo.lock` change runs what an edit to the manifests of the crates
  it can touch would: `scripts/ci-lock-packages` compares the lock's
  `[[package]]` entries at the base and at the head. A changed version
  brings its own manifest, which can ask other features of its own
  dependencies, and cargo unifies features across every crate that builds
  them. So the script takes each changed entry and everything it depends
  on, on the side where it is locked, and lists every workspace crate
  whose locked closure (normal, build and dev edges, every target and
  feature) holds any of those, at the base or the head. A crate that
  builds a shared dependency of the bumped package is listed even when it
  never builds the package. Dependent crates are in that closure, so they
  are listed too. So a lock change nearly always runs `linux`: of the 80
  lock changes on main from 2026-10-30 to 2026-12-19, none would skip it.
  Of the lock's 195 registry packages, a change to one alone skips it for
  9 (`arrayref`, `arrayvec`, `data-url`, `float-cmp`, `imagesize`,
  `pico-args`, `polycool`, `siphasher`, `strict-num`). The change also
  starts `nix-check` (the `nix-flake` output): the flake's crane builds
  vendor every locked package. When the script can't tell, it fails and `Cargo.lock` falls to
  the catch-all, which runs everything: the lock doesn't parse, something
  outside the package entries changed (its version, a `[patch]` table), a
  changed package is reached by no crate, or no entry changed. A lock
  change that skips `linux` runs `workspace-lint`, as any crate change
  that skips `linux` does. The filter check models `Cargo.lock` as CI
  runs it: on its own it starts only `nix-check`, and the lock lines in
  the classify step are pinned. A crate file that reads `Cargo.lock` is
  probed as that, so it fails unless the script's `LOCK_READERS` says why
  it reads only its own crate's closure, which the lock rule covers.
  We chose this over
  guppy's `determinator`: that crate is a library with no command in
  nixpkgs (`cargo-guppy` has no determinator command), so it would mean
  building our own binary and running `cargo metadata` with network
  access at both commits in the `changes` job, while the lock already
  holds every edge cargo resolved.
  A `ci.yml` edit runs the jobs it changes, not every job:
  `scripts/ci-workflow-jobs` compares the file at the base and the head
  job by job. Each changed or added job runs, and so does every job that
  `needs:` one of them, transitively. So does every job a running job
  needs: GitHub skips a job whose dependency didn't run, and `ci-ok`
  counts a skip as a pass. Each runs through its own gate output, read
  from the head and set after the rules that lower outputs, so other jobs
  on the same gate run too. `ci-ok` runs on every event anyway, so an
  edit to it alone runs nothing more, and what it needs isn't forced.
  Every parse the script can't be sure of runs everything. It reads the
  jobs by accepting only the shapes it knows. After `jobs:`, every line
  must be one of these:
  - blank;
  - a comment;
  - `  name:` with nothing after the colon;
  - `    key:` or `    key: value`, where the value is a scalar that ends
    on its line;
  - a deeper line under a key other than `if:`.

  Under `needs:`, only `      - name` lines are allowed. Any other line
  leaves `ci.yml` to the catch-all. So do these:
  - a line outside that grammar: a flow-style job, a top-level key after
    the jobs, an odd indent, a tab, a flow mapping, a block scalar or a
    multi-line string as a job key's value, a `[ ]` list for any key but
    `needs:`, or an `if:` that goes on past its line;
  - a quoted job-level `if:`, or a backslash in any job key's value:
    GitHub decodes a double-quoted `\x6e` to `n`, and the script doesn't;
  - text outside `jobs:` changed (`on`, `env`, `permissions`,
    `concurrency`, a comment above the first job);
  - the `changes` job changed;
  - a YAML anchor, alias, merge key, or `!!` or `!<` tag anywhere in either
    version;
  - a job that will run (changed, needing a changed job, or needed by a
    running one), `ci-ok` aside, says `needs` in any case outside its
    `needs:` key and its job-level `if:`. Only those two are forced, so a
    step's `if:`, an `env:` or a matrix that reads `needs` could see an
    output the edit didn't set. The check reads the text as written and
    with every double-quoted escape decoded, `run:` scripts included, so
    `\x6e` can't spell `needs`. A comment that says "needs" counts too,
    so ci.yml's job comments avoid the word;
  - a `needs:` that isn't one name, a one-line `[a, b]` or a block list of
    names, or that names something that isn't a job;
  - a job-level `if:` that says `needs`, in any case, but isn't the
    forceable shape: `${{ !cancelled() && T }}`, where T is one positive
    `needs.changes.outputs.X != 'false'` test, a bracketed `||` of them, or
    an `&&` chain of them. An `if:` that names an output the `changes` job
    lacks counts too. An `if:` with no `needs` in it is fine;
  - a job that a running job needs has an `if:` it can't force, such as an
    event test;
  - `ci.yml` at either commit is missing or has no `jobs:`.

  A test feeds the real `ci.yml` through the grammar, so the grammar
  can't drift from the file.

  The threat model, which is what a review checks: the script trusts two
  things. First, the grammar finds each job, its `needs:` and its
  job-level `if:` exactly as GitHub reads them. Second, those two are a
  running job's only reads of any other job: no other `needs`, in any
  case or behind any escape, and nothing outside the jobs or in the
  `changes` job changed. Anything it can't show both hold for runs
  everything.

  A `ci.yml` change plus other files runs the union. Over the 9 queue runs
  from 2026-12-20 to 12-21 that changed `ci.yml`, this would have cut
  1237 runner-min to about 770. #1386's promo-only edit drops from 128 to
  4, and #1384's linux-only edit from 137 to 40.
  `WorkflowJobsTest` in `scripts/test_check_ci_filters.py` runs the
  classify step on planted edits for each rule.
  What only the flake check reads runs only `nix-check` (the `nix-flake`
  output): `nix/tests.nix`, the other `nix/*-tests.nix` checks,
  `nix/scootui-nixos-fonts-check.nix`, `nix/kache-config-check.nix`,
  `nix/modules/`, the test looks and the test look packs. `flake.nix` names these files only in its `checks`,
  `homeModules` and `nixosModules` outputs, which only `nix flake check`
  and `nix flake show` evaluate. Every other job's Nix is `nix develop`,
  `nix build .#docs-site`, `--inputs-from .` or `nix fmt`, and
  `NixFlakeOnlyTest` fails if that changes, if another Nix file imports
  one of these files, or if code outside `nix/` reads one without being
  listed with its job. `flake.nix`, `flake.lock` and the rest of `nix/`
  still run everything: every job but `promo`,
  `session-harness` and the always-run ones evaluates the flake. The check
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
    its reason (today: `scootbg` in the `linux` jobs' smoke runs, and
    `scootbar` in `linux`). `COVERED_BY` names the job that runs an
    exempted crate's tests instead (`scoot-goldens` for `linux`'s
    `scootbar`); the check fails unless that job builds the crate and
    tests every crate the exempted job tests. `SUBSET_OF` names a job
    whose work another job's contains (`scoot-goldens` in `linux`), so
    a change that runs the larger job satisfies the smaller one; the
    check fails if the smaller job builds or tests a crate the larger one
    does not. `UNCOVERED_EXEMPTIONS` lists the exemptions no job covers;
    every other exemption must be in `COVERED_BY`.
  - `linux`'s `cargo fmt --all --check` and
    `cargo clippy --workspace --all-targets -- -D warnings` lint every
    crate, and cargo unifies features across the workspace, so no `-p`
    lint stands in for them: a feature one crate turns on in another can
    add an impl that makes a third crate's call ambiguous. A change under
    `crates/` that does not run `linux` (no `scoot`) runs
    `workspace-lint`, which runs those two lines word for word, in the
    same `nix develop` shell, over `linux`'s cache. The check pins the
    classify rule that starts it, `linux`'s gate the rule reads, and the
    job's lines: each in a step with the same settings as `linux`'s
    (`shell`, `env`, `if`, `continue-on-error` and the rest), after the
    same run lines, in a job with the same `runs-on`, `container`, `env`
    and `defaults`. What else those lints read, outside `crates/` (the
    workspace `Cargo.toml`, cargo, rustfmt and clippy config, and the
    toolchain: `flake.nix`, `flake.lock`, `nix/dev-shell.nix`,
    `vm/compositor-deps.nix`), must run `linux` itself (`LINT_INPUTS`).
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
  - `nix-check` runs no cargo, but `nix flake check` builds the packages
    `flake.nix`'s `checks` name (today `scootbar`, `scoot-look`,
    `scootlaunch`, `scootnotify` and the portal; `nix-store -qR` on each
    check's derivation holds exactly those crates' packages). The check
    reads that list from the `checks` output and holds `nix-check` to
    those crates and their dependencies, as it holds a cargo job to its
    `-p` crates. It also needs `nix-check` for every `Cargo.toml` in the
    packages' source (crane's dependency build is workspace-wide on Linux,
    and cargo loads every member's manifest), and for every file a path
    literal in `flake.nix` or `nix/` names, except the docs site's
    package files, which the `docs-site` job builds. So the locker's and
    the greeter's manifests run `nix-check`; their code does not, since
    no check builds them.
  - Every path outside `lab/` that a string in `lab/src`, `lab/tests` or
    `lab/scripts` names relative to its file (an import, a glob,
    `new URL(..., import.meta.url)`, `resolve(__dirname, ...)`) must run
    `lab`. A `${x}` part is filled with each string in the same file when
    it is the only one, and matches one path segment otherwise; a computed
    path that names no file fails the check, so a read it cannot see is
    never dropped. A key into a map a glob filled is no read. A path built
    some other way (`join(repo, "looks")`) is not seen.
  - A job that runs any cargo command has an `if` of exactly
    `${{ !cancelled() && <changes outputs != 'false', joined by ||> }}`.

The one-process `cargo test` pass
(`scripts/ci-cargo-test`, gated by `SCOOT_CI_ONE_PROCESS_TESTS`) runs in
the merge queue, on pushes to main, nightly (04:23 UTC) and on dispatch
(all but `gh workflow run ci.yml --ref BRANCH -f only=blood`, which starts
the jobs of the programs in Blood and none of Rust's).
PRs skip it, because it was several minutes of each Linux job on the PR
critical path. Every job takes it through the script, `linux` too, whose
step also carries the gate. In the queue it runs only in the jobs the `changes` job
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

Tests run two per vCPU: ci.yml's `NEXTEST_TEST_THREADS` is 8, twice a
runner's 4 vCPUs, and `scripts/ci-cargo-test` hands it to the one-process
pass as `RUST_TEST_THREADS`. The suites mostly wait (on compositors,
sockets and timers): on the dev VM (6 cores), one test per core kept the
CPUs 30-65% busy, and two per core cut the wall time 36% for the
compositor's suites, 36% for scootgreet's and 21% for scootbar's, with
every test passing. nextest's profile has no `retries`, so a test that
fails under the extra contention stays red. Deleting the variable goes
back to one test per CPU.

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

## bloodtest's audit

[bloodtest](https://github.com/steveyackey/bloodtest) runs only the tests that a
change can reach. Before it may choose for CI, the "bloodtest audit (Blood)" job
watches it: it runs all of Blood's tests, from nothing, and says which of those that
failed bloodtest would have passed over (`scripts/bloodtest-audit`). It stops nobody:
it is not in `ci-ok`, and it may fail.

- **Its last step is another matter:** on a pull request it builds the programs and warns
  when a list in `blood/order` is on its way to being too old (`blood/PACKAGE.md`, "The order of functions").
- **When:** when `blood/` or what builds it changes, on a pull request against its
  base, and by hand (`gh workflow run ci.yml --ref BRANCH -f only=blood`) against
  `origin/main`. In the queue, on main and at night it starts and does nothing.
- **What it says:** a table in the run's summary: how many were picked, run and
  failed, how many **failed, but were not picked**, and the seconds that the picked
  ones alone took. The artifact `bloodtest-audit` has the same as JSON, and the log.
- **How to read it:** red means that a failure was not picked, or that bloodtest could
  not work. A green run in which nothing failed proves nothing; one in which
  everything was picked neither, and while `blood/` is not on main that is each run.
  The stronger proof is `blood/bench/bloodtest-plants.py`: it plants every bug of
  `blood/bench/planted` and asks whether the test that notices it is picked.
- **Nothing is kept between runs** but downloads, as in the `blood` job.
- **The same for Rust** needs a job that builds every crate's tests at once, or an
  audit in each of today's jobs with only its own crates. All of them want the
  compositor's libraries, and `bloodtest list` does not say which job would run a
  crate. It is not done.
