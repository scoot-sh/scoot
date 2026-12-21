# Testing scootbar

How to run scootbar's tests, the manual checks CI cannot do, and the
benchmark. What each test covers is in the test itself; CI's jobs are in
`.github/workflows/ci.yml`.

## Running it

From the repository root, in the dev shell, with `scoot` built beside
scootbar (`cargo build -p scoot -p scootbar`: the end-to-end tests start
it) and sway from the pinned nixpkgs:

```sh
export SCOOTBAR_TEST_SWAY=$(nix build --inputs-from . nixpkgs#sway --no-link --print-out-paths)/bin/sway
SCOOTBAR_REQUIRE_SCOOT=1 SCOOTBAR_REQUIRE_SWAY=1 \
  devenv shell -- cargo nextest run -p scootbar
devenv shell -- cargo test -p scootbar
devenv shell -- cargo clippy -p scootbar --all-targets -- -D warnings
devenv shell -- cargo fmt --check -p scootbar
```

| Variable | Effect |
|---|---|
| `SCOOTBAR_TEST_SCOOT` | the `scoot` binary to run; default, the one beside the test's `scootbar` |
| `SCOOTBAR_REQUIRE_SCOOT` | no `scoot`, or no `foot` on `PATH`, is a failure, not a skip (CI sets it) |
| `SCOOTBAR_TEST_SWAY` | the `sway` binary to run; default, `sway` on `PATH` |
| `SCOOTBAR_REQUIRE_SWAY` | no `sway` is a failure, not a skip (CI sets it) |
| `SCOOTBAR_REQUIRE_DBUS_DAEMON` | no `dbus-daemon` on `PATH` is a failure, not a skip, for the tests that start a private bus (CI puts `nixpkgs#dbus^out` on `PATH`) |
| `SCOOTBAR_DEBUG_NO_VIEWPORTER` | debug builds only: leaves `wp_viewporter` unbound, to test the integer-scale fallback |
| `SCOOTBAR_DEBUG_HOLD_TOAST` | debug builds only: a toast stays up while the file it names exists, so a test can look at it however slow the machine |
| `SCOOTBAR_BLESS` | rewrites the [snapshots](#snapshots) instead of comparing them |
| `SCOOTBAR_POPUP_SHOTS`, `SCOOTBAR_TOOLTIP_SHOTS` | a directory where a failing popup or tooltip test leaves its screenshot as a PNG |
| `SCOOTBAR_TEST_SET_CLOCK` | runs `clock_steps_and_summer_time_show_on_time`, which **sets the system clock**: root, on a disposable machine only |

A missing compositor, `foot` or `dbus-daemon` skips the tests that need it
and names the variable that would make it a failure.

CI's `scootbar-integration` job builds scootui at opt-level 2 (the
workspace builds it at 0), because the bar's frames and screenshots are
most of what its tests wait on. To build as it does, add
`--config 'profile.dev.package.scootui.opt-level=2'` to the `cargo build`
and `cargo nextest run` above. debug-assertions and overflow checks stay on
at either level.

### The feature matrix

Every Cargo feature is built and tested alone, with all of them and with
none, because the module contract (`modules/tests.rs`) only checks the
modules compiled into the build it runs in. `scripts/clippy-features`
lints every set CI lints (also `popup` beside each module), about 40
builds; `--list` prints them, so you can run the one you changed:

```sh
devenv shell -- scripts/clippy-features --list scootbar
devenv shell -- scripts/clippy-features scootbar
devenv shell -- cargo clippy -p scootbar --all-targets --no-default-features --features clock -- -D warnings
devenv shell -- cargo nextest run -p scootbar --bin scootbar --all-features
devenv shell -- cargo nextest run -p scootbar --bin scootbar --no-default-features
devenv shell -- cargo nextest run -p scootbar --bin scootbar --no-default-features --features clock
SCOOTBAR_REQUIRE_SCOOT=1 SCOOTBAR_REQUIRE_SWAY=1 \
  devenv shell -- cargo nextest run -p scootbar --no-default-features --features workspaces
```

An integration test that places a module carries a `#[cfg(feature = ...)]`
for every module it places, so a reduced build runs what it builds.

### Rules for new tests

- **Hermetic.** Every session gets a scratch `XDG_RUNTIME_DIR` with fresh
  `XDG_CONFIG_HOME`, `XDG_STATE_HOME` and `XDG_CACHE_HOME` under it, so the
  developer's own `bar.toml` never reaches a test (`tests/hermetic.rs`).
- **No system fonts, time zones or sound server.** Text tests use the
  seven-segment font in `src/testfont.rs`; zone tests read the fixtures in
  `src/modules/clock/fixtures/` (`generate.sh` remakes them); volume tests
  talk to the stub PulseAudio server in `tests/pulse/`.
- **A new module needs harness tests.** It gets a `modules/<id>/tests.rs`
  that calls `Harness::new(` or `Harness::start(`, and a stand-in
  (`Spec::stand_in`) if it is unavailable on some test machines. The
  contract test fails otherwise.

## Snapshots

`src/snapshots/tests.rs` and `modules/workspaces/tests.rs` compare whole
canvases with ASCII PGM/PPM images checked in beside them. After a change
meant to alter the pixels:

```sh
SCOOTBAR_BLESS=1 devenv shell -- cargo test -p scootbar snapshots
```

Look at the diff before committing. Without `SCOOTBAR_BLESS` a missing
image fails, so CI cannot bless one. A failure writes what was drawn to
`$TMPDIR/scootbar-snapshots/NAME.actual.pgm`. An image no test compares
fails `no_snapshot_is_left_over`.

## The appearance hardware test

`scripts/scootbar-appearance-hw-test.sh` checks the four bar looks
(flush-opaque, rounded-opaque, rounded-translucent, floating) on a real
compositor: corner and blend pixels, the exclusive zone, the input region,
idle wakeups and CPU, redraw and cursor-sweep cost, and a click-through
check. CI does not run it; the maintainer runs it on hardware and records
the numbers in the [resource ratchet](https://linear.app/yackey-labs/issue/YAC-515).

```sh
cargo build --release -p scoot -p scootbar
# On the machine: Ctrl+Alt+F3, log in, cd to the checkout, and stay on that VT
SCOOTBAR_HW_MODE=--tty SCOOTBAR_HW_OUT=/tmp/sb-appearance-tty scripts/scootbar-appearance-hw-test.sh
```

- `SCOOTBAR_HW_MODE` is `--headless` (default, for rehearsing the script),
  `--nested` or `--tty` (the run that counts, about four minutes).
- `SCOOTBAR_HW_OUT` must be a new directory (`SCOOTBAR_HW_OVERWRITE=1`
  replaces one). The script's header lists the other `SCOOTBAR_HW_*`
  settings and the prerequisites.
- `--tty` refuses to run from inside a graphical session unless
  `SCOOTBAR_HW_TAKE_SEAT=1`. Once scoot owns the keyboard, a VT switch is
  the only abort.
- Exit status: 0 pass, 1 a FAIL, 2 a setup problem (not a result), 3 the
  `--tty` refusal.
- Send back the output directory, or at least `summary.tsv`, `pixels.tsv`,
  `results.txt` and `environment.txt`. A one-jiffy CPU difference is noise;
  quote a change only when it holds across two runs.

## Fuzzing

The `cargo fuzz` targets live in `crates/scootbar/fuzz` (its own
workspace); how to run them and what they found is in
[its README](fuzz/README.md). Each target's check is a `fuzz.rs` beside the
parser it covers, and an ordinary test replays `fuzz/corpus/` and
`fuzz/regressions/` through it on every `cargo test`. A new parser lands
with its target.

## Benchmark

`scripts/scootbar-bench/bench.py` measures scootbar against yambar and
Waybar for the [resource ratchet](https://linear.app/yackey-labs/issue/YAC-515)
(ironbar and ashell are informational and never gate).

```sh
devenv shell -- cargo build --release -p scootbar
devenv shell -- cargo build -p scoot     # any profile
devenv shell -- python3 scripts/scootbar-bench/bench.py run --out /tmp/sbar \
  --scoot target/debug/scoot
python3 scripts/scootbar-bench/bench.py report /tmp/sbar            # exit 1 when a competitor wins a gated row
python3 scripts/scootbar-bench/bench.py compare /tmp/sbar /tmp/old  # exit 1 on a regression
python3 -m unittest discover -s scripts/scootbar-bench -p 'test_*.py'
```

- It runs as root (or with the right to make a cgroup) and takes about 40
  minutes with the defaults; `--compositors`, `--bars`, `--scope` and the
  timings narrow it. `bench.py --help` has the rest.
- A row is gated, and a competitor that cannot show the scope counts as not
  passed, not as a win.
- **Compare only runs from the same machine.** To compare with an older
  commit, rebuild its scootbar on the measuring machine
  (`--scootbar PATH --scootbar-source TREE`), alternate the two A-B-B-A,
  and call a row a regression only when every pairing flags it.
- Keep each milestone's run in [`dev/benches/scootbar/`](../../dev/benches/scootbar/README.md);
  never overwrite one.

## The systemd unit and Stylix

- `scripts/scootbar-unit-test.sh [--nixos | --home]` runs the generated unit
  under a real `systemd --user` against a headless scoot, and cleans up
  after itself. Needs Linux with a user manager, Nix, a built scoot and
  python3. Not in CI.
- `scripts/scootbar-stylix-test.sh` themes the bar with real Stylix and
  home-manager and checks the result on a headless scoot. Needs Nix with
  network, python3 and a built scoot. Not in CI.

## Not covered

- **Real hardware beyond the appearance test**, suspend and resume in
  particular: the clock's step handling is unit-tested, but no suspend has
  been run.
- **A compositor that closes a bar surface**: the retry-once-then-give-up
  path is tested on the model only.
