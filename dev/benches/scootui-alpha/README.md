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

The baseline is `main` at `547b22d3` in its own worktree and target dir,
with the same harness trimmed to the calls `main` has (no `alpha` argument,
no `edge_light`, no `Theme::state`):
[`main-baseline-bench.rs`](main-baseline-bench.rs). Main and branch ran
alternately, six times each. Raw output: [`raw.txt`](raw.txt).

Machine: a 4 vCPU x86_64 cloud container (Intel Xeon @ 2.10GHz), release
profile, `taskset -c 3`. It is shared; a run that hit a burst shows as a
wide range (the branch's 157 µs fill, 18.9 µs stroke). No dev VM and no
`--tty` hardware were available for this run.

## Result

Median of the six runs' best-round figures, microseconds (range in
brackets), for the ladder as tints blended at paint time (review round
2 of #996):

| Case | main median (range) | branch median (range) | branch p5 |
|---|---|---|---|
| fill 520×282 r12 | 122.62 (122.44–122.73) | 123.11 (122.91–157.41) | 122.73 |
| stroke 1 px, opaque | 10.93 (10.92–10.98) | 11.34 (11.33–18.88) | 11.31 |
| stroke 1 px, alpha 26 | — | 13.43 (13.36–22.55) | 13.33 |
| `edge_light` 520 px, r12 | — | 0.59 (0.59–0.92) | 0.59 |
| popup paint, no ladder | 38.09 (37.78–38.28) | 37.83 (37.54–38.09) | 37.43 |
| popup paint, ladder | — | 48.84 (48.69–49.30) | 48.41 |

Reading it:

- **The default popup is unchanged** (within 1 %), and its bytes are
  identical: `without_a_state_ladder_every_paint_path_writes_the_bytes_main_did`
  compares fingerprints recorded on `main`. The opaque stroke is about
  4 % (0.4 µs) slower with the same bytes
  (`an_opaque_stroke_and_edge_paint_the_bytes_main_did`): the price of
  the alpha parameter on the per-pixel corner path.
- **A translucent hairline costs perimeter pixels only.** 13.4 µs for the
  ~1,600 pixels around a 520×282 panel, about 11 % of filling it.
- **The lit edge is one row:** 0.6 µs across 520 pixels.
- **A laddered popup costs about 11 µs more than the default** (48.8
  against 37.8): mostly the two tinted rows (the hovered and the selected
  one, about 9,000 pixels) blended over the fill instead of stored. A
  repaint happens on a hover or press change, never while idle. The
  blended run works in 16-bit lanes, four pixels a step, so it
  vectorizes: the first blended version of this round cost 72 µs for
  the same popup, the per-pixel `u32` loop 59 µs. The lanes write the
  bytes the per-pixel blend does
  (`the_sixteen_bit_division_is_exact_over_every_blend_sum` checks every
  sum and every alpha), which also makes every translucent card fill
  faster.
- Round 1 of #996 premixed the ladder into opaque colors (31.8 µs for
  the laddered popup, on a run where this machine was faster: main's
  default popup was 30.4 µs then). It painted wrong on gradient popups,
  which is why the tints are blended now.
