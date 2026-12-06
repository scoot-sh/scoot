# Pointer press cost

What a button press pays for `State::dismiss_launcher_on_outside_press` (the
launcher click-outside check), and what a whole press and release costs for
scale. The bench is `pointer_press_cost`
(`crates/scoot/src/compositor/headless/bench/pointer.rs`), an `#[ignore]`d
test that prints and asserts nothing; compare a later change against the
numbers below by hand.

```sh
cargo test --release -p scoot --bin scoot pointer_press_cost -- --ignored --nocapture --test-threads=1
```

Scene: three client windows, the last floated, the pointer over it, no
launcher mapped (the common case: the check returns at once). 5 runs of
20000 presses each; the figure is the median per press.

| Measurement | Median | Min | Max |
|---|---|---|---|
| launcher check alone, no launcher | 171 ns | 164 ns | 204 ns |
| press + release over a window | 4.434 us | 4.151 us | 5.183 us |

Machine: the scoot dev VM (6 vCPUs), release build, 2026-11-04, tree at
`main` 737cec6cf. Runs on the same VM agree within about 10%. The check is
about 4% of a press, so it needs no fast path.
