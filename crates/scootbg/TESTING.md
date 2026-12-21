# Testing scootbg

How to run scootbg's tests and what they do not cover. What each test
covers is in the test itself.

## Running it

From the repository root, in the dev shell, with `scoot` built beside
scootbg (`cargo build -p scoot`: the end-to-end tests start it):

```sh
SCOOTBG_REQUIRE_SCOOT=1 SCOOTBG_REQUIRE_SWAY=1 \
  devenv shell -- soft-egl cargo nextest run -p scootbg -p scootbg-mem
devenv shell -- cargo test -p scootbg -p scootbg-mem
devenv shell -- cargo clippy -p scootbg -p scootbg-mem --all-targets -- -D warnings
devenv shell -- scripts/clippy-features scootbg-mem   # every feature set
devenv shell -- cargo fmt --check -p scootbg -p scootbg-mem
```

| Variable | Effect |
|---|---|
| `SCOOTBG_TEST_SCOOT` | the `scoot` binary to run; default, the one beside the test's `scootbg` |
| `SCOOTBG_REQUIRE_SCOOT` | no `scoot` is a failure, not a skip (CI sets it) |
| `SCOOTBG_TEST_SWAY` | the `sway` binary to run; default, `sway` on `PATH` |
| `SCOOTBG_REQUIRE_SWAY` | no `sway` is a failure, not a skip (CI sets it) |

`nix build --inputs-from . nixpkgs#sway` gives the same sway CI uses.

Unit tests sit in a `tests.rs` beside each module, end-to-end tests in
`tests/` (against a headless scoot, or a headless sway where scoot cannot
do it), and the allocator's in `crates/scootbg-mem`. The fuzz target and
what to do with a crash are in [`fuzz/README.md`](fuzz/README.md); its
corpus and past crashes replay in `image::fuzz::tests` on every test run.

## Not covered

- **Wallpaper variants across a real suspend, clock set or zone change.**
  `tests/variants.rs` moves the daemon's clock with the debug build's
  `SCOOTBG_DEBUG_CLOCK_OFFSET` and pins `TZ=UTC`; the timer's
  `CLOCK_REALTIME` absolute arming and `TFD_TIMER_CANCEL_ON_SET` re-check
  are kernel behavior, not exercised by a test. Daylight-saving days are
  unit-tested on the times of day (`variant::tests`).

- **Hotplug on headless scoot.** Its outputs are fixed at start-up, so
  hotplug is tested on headless sway (`hotplug.rs`). scootbg has not been
  run through a real hotplug on `--tty`.
- **A buffer too large for `wl_shm`, end to end.** It needs an output of
  over 536 million pixels. The refusal is unit-tested
  (`sizes_past_int32_are_refused`) and fuzzed.
- **A margin draw whose decoding thread cannot start.**
  `scaler_probe.rs`'s `a_limit_just_above_the_full_draw_budget_still_draws`
  skips a filter, even under `SCOOTBG_REQUIRE_SCOOT`, when the daemon's
  decoding thread still gets `EAGAIN` after its retries: that is a box out
  of threads under parallel load, not a missing facility, so failing it
  would only make the job flaky. The retry itself is unit-tested in
  `daemon::worker`.
- **Memory errors inside `zune-jpeg`'s SIMD code.** The fuzzer runs without
  a sanitizer, so it finds panics, not silent out-of-bounds reads.
  `zune-jpeg` is fuzzed upstream.
