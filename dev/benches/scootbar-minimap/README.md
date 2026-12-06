# scootbar minimap: idle, redraw and compositor cost

Measured on the 4-core dev container (no GPU, `--headless`, pixman),
2026-11-28, at f062b402. Release builds throughout.

Conclusion: the minimap costs the bar about 60 µs and scoot about 150 µs
per focus change, never per frame, and keeps idle wakeups at zero.

## Idle and focus changes, end to end

```sh
cargo build --release -p scoot
cargo test -p scootbar --release --test minimap_bench -- --ignored --nocapture --test-threads 1
```

One headless scoot session per row, three windows open; the bar places
`workspaces` and `window-title` (`without`) or the minimap between them
(`with`). Idle wakeups are the bar's voluntary context switches over 10 s
after it settled; CPU per focus change is `/proc/PID/schedstat` over 400
alternating `focus_column` requests, 20 ms apart. Three runs:

| row | idle wakeups / 10 s | RSS kB | bar µs / change | scoot µs / change |
| --- | --- | --- | --- | --- |
| without | 0, 0, 0 | 6072, 6060, 6336 | 77.3, 58.7, 47.0 | 1278.0, 913.2, 848.1 |
| with | 0, 0, 0 | 6232, 6284, 6292 | 113.2, 147.6, 130.9 | 1378.2, 1027.8, 1082.8 |

The bar's extra is one more paint and commit per focus change (the
`columns` event arrives in a different loop turn from the toplevel
activation, so it is its own frame) plus the line's read and parse; the
draw itself is ~5 µs (below). scoot's extra is composing that commit plus
the snapshot and its send. Both are per focus change, never per frame:
idle stays at zero wakeups.

## The draw alone

```sh
cargo test -p scootbar --release minimap::tests::draw_cost -- --ignored --nocapture
```

```text
BENCH draw=3-columns-1x ns_per_draw=4815 (span fill included)
BENCH draw=3-columns-2x ns_per_draw=11919 (span fill included)
BENCH draw=40-columns-1x ns_per_draw=6124 (span fill included)
```

## scoot's `apply()` path

```sh
cargo test --release -p scoot --bin scoot column_snapshot_cost -- --ignored --nocapture --test-threads=1
```

```text
apply() steady, 8 windows, no subscriber: median 979ns per call (min 969ns, max 985ns; 5 runs x 20000)
apply() steady, 8 windows, columns subscriber: median 1.117µs per call (min 1.113µs, max 1.133µs; 5 runs x 20000)
open+close churn, 8 windows, no subscriber: median 2.482µs per round (min 2.467µs, max 2.487µs; 5 runs x 2000)
open+close churn, 8 windows, columns subscriber reading: median 3.118µs per round (min 3.107µs, max 5.384µs; 5 runs x 2000)
apply() steady, 64 windows, no subscriber: median 5.084µs per call (min 4.979µs, max 5.216µs; 5 runs x 20000)
apply() steady, 64 windows, columns subscriber: median 5.898µs per call (min 5.736µs, max 5.982µs; 5 runs x 20000)
open+close churn, 64 windows, no subscriber: median 11.935µs per round (min 11.922µs, max 12.005µs; 5 runs x 2000)
open+close churn, 64 windows, columns subscriber reading: median 14.716µs per round (min 14.687µs, max 14.757µs; 5 runs x 2000)
```

With no `columns` subscriber the added work is one walk of the subscriber
list per `apply()`.
