# Restore at idle: animated images and wallpaper per workspace (2026-10-08)

Does either branch slow scootbg's Restore when the machine is idle? Measurement
only.

## Conclusion

Neither does. scootbg's Restore CPU and latency for the JPEG are `same` as
base on every row for both branches (0 regressions by the harness
`compare`); scootbg's own medians are 285–289 ms across all three trees.
awww's lead on Restore CPU (~20–27 ms) is on the competitor's side and is
there in base too: `beaten` in base, `tie` in A and B only because their
spreads widen the margin.

## Method

Three trees, shipped to the Asahi M2 (`Linux 7.1.13 aarch64`) as
`git archive`:

| Tree | What | SHA |
|---|---|---|
| base | `main` | `b357a4e7219c5d23a2b8b456369cda863cab9630` |
| A | animated images | `a90da2ad19fa2dceb99d6b3511c4c9a9bbcbeaa7` |
| B | wallpaper per workspace | `672134b2d752331c0b9d9afbaf4c03ea53043010` |

`bench.py` is byte-identical in all three. Each tree:
`cargo build --release -p scoot -p scootbg` in its own `nix develop`
(rustc 1.97.1) and its own `CARGO_TARGET_DIR`:

| Tree | `scoot` sha256 (short) | `scootbg` sha256 (short) |
|---|---|---|
| base | `36c03f64…` | `6c920f5c…` |
| A | `64f6a327…` | `421d6498…` |
| B | `88bcfd54…` | `1e83aeed…` |

The bench ran as root (cgroups) under
`sudo nix shell --inputs-from base nixpkgs#python3 nixpkgs#binutils nixpkgs#imagemagick`.
The image is the recorded 6000x4000 JPEG (sha256 `301279ff...27a0`),
generated with `magick -limit thread 3 ...` (the M2's default 8 threads
gives different bytes) and shared via `--images`.

60 tree-rounds: 10 rounds in the order base, A, B, then 10 in the order B,
A, base:

```sh
python3 scripts/scootbg-bench/bench.py run --out out-<p>-<tree>-r<RR> --rounds 1 \
    --only restore --daemons scootbg,awww \
    --scoot bins-<tree>/scoot --scootbg bins-<tree>/scootbg --images images
```

Only the Restore scenario and the automatic `check`. Before every
tree-round the 1-min load average had to be below 0.30; every record
carries its own `loadavg`.

## Numbers (Restore JPEG on 1x3840x2160, 20 samples per cell except base awww n=19)

| Row | base | A | B | A vs base | B vs base |
|---|---|---|---|---|---|
| Restore: to the JPEG on screen (ms) | 323 [318-328] | 323 [309-335] | 323 [310-330] | same (margin 35.7) | same (margin 30.2) |
| Restore: CPU, JPEG (ms) | 289 [280-291] | 285 [281-291] | 288 [280-293] | same (margin 21.8) | same (margin 24.3) |
| Restore: to a color on screen (ms) | 29.0 [27.8-37.9] | 28.5 [19.8-37.6] | 29.3 [27.4-37.0] | same | same |
| Restore: CPU, color (ms) | 0.6 [0.5-1.3] | 0.5 [0.4-1.2] | 0.6 [0.5-0.7] | same | same |

awww against scootbg (Restore CPU, JPEG): base 264 [255-267] vs 289,
margin 23.6, `beaten`; A 265 [255-267] vs 285, margin 23.1, `tie`; B 261
[249-270] vs 288, margin 34.2, `tie`. Latency is a tie in all three.

Order (first vs second pass medians, Restore CPU JPEG): base 289.1 / 289.1;
B 287.8 / 288.5; A 289.0 / 282.0, inside the margin. Both daemons' CPU
samples fall in two clusters ~8 ms apart, likely frequency scaling; it
widens spreads, not medians.

Stripped `scootbg`: base 1,841,928 B; A and B 1,907,464 B (`same` by the
margin).

## Raw data

[`base/table.md`](base/table.md), [`A/table.md`](A/table.md),
[`B/table.md`](B/table.md), each with `meta.json` and `runs.jsonl`;
[`compare-A-vs-base.md`](compare-A-vs-base.md) and
[`compare-B-vs-base.md`](compare-B-vs-base.md) are the full harness
`compare` outputs.
