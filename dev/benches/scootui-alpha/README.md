# scootui alpha strokes, lit edge and the state ladder: paint cost

What the alpha-capable `stroke_rounded`, the new `edge_light` and a popup
painted with a state ladder cost, against the opaque stroke, the fill and
the default popup paint on `main`.

## Method

`crates/scootui/examples/bench_strokes.rs`: each case paints into one
pooled `ARGB8888` buffer, 20 warm-up paints, then 500 timed paints per
round, 9 rounds, reporting the best round's median and 5th percentile.
The shapes: a 520×282 rounded rectangle with radius 12 (the launcher
panel's size); a six-row list popup at a 14 px em (184×172 with DejaVu
Sans), one row hovered, one selected, radius 8.

```sh
cargo build --release -p scootui --example bench_strokes
taskset -c 3 target/release/examples/bench_strokes --font DejaVuSans.ttf --iters 500
```

The baseline is `main` at `2542a060e` in its own worktree and target dir,
with the same harness trimmed to the calls `main` has (no `alpha` argument,
no `edge_light`, no `Theme::state`):
[`main-baseline-bench.rs`](main-baseline-bench.rs). Main and branch ran
alternately, six times each. Raw output: [`raw.txt`](raw.txt).

Machine: a 4 vCPU x86_64 cloud container (Intel Xeon @ 2.10GHz), release
profile, `taskset -c 3`. It is shared and shows two speed modes (about 20 %
apart) that both builds fall into, so the ranges below overlap and the
medians carry about ±3 % noise. No dev VM and no `--tty` hardware were
available for this run.

## Result

Median of the six runs' best-round figures, microseconds (range in
brackets):

| Case | main median (range) | branch median (range) | branch p5 |
|---|---|---|---|
| fill 520×282 r12 | 97.27 (76.34–97.33) | 95.73 (89.37–97.30) | 94.22 |
| stroke 1 px, opaque | 9.52 (9.49–9.54) | 9.67 (8.88–9.70) | 9.64 |
| stroke 1 px, alpha 26 | — | 12.66 (11.28–12.70) | 12.63 |
| `edge_light` 520 px, r12 | — | 1.53 (1.36–1.53) | 1.52 |
| popup paint, no ladder | 30.37 (29.63–30.65) | 30.95 (27.63–31.01) | 30.68 |
| popup paint, ladder | — | 31.79 (29.24–31.92) | 31.57 |

Reading it:

- **The opaque paths are unchanged within the noise.** The opaque stroke
  and the default popup are within 2 % of `main` with overlapping ranges,
  and their bytes are identical: `an_opaque_stroke_and_edge_paint_the_bytes_main_did`
  and `without_a_state_ladder_every_paint_path_writes_the_bytes_main_did`
  compare fingerprints recorded on `main`.
- **A translucent hairline costs perimeter pixels only.** 12.7 µs for the
  ~1,600 pixels around a 520×282 panel, about 13 % of filling it; each
  straight-side pixel is one blend instead of one store.
- **The lit edge is one row:** 1.5 µs across 520 pixels.
- **A laddered popup costs about 0.8 µs more than the default** (31.8
  against 30.95), for the lit row and the selected row's fill. Nothing is
  computed per frame: the ladder's colors are resolved when the look is
  built.
