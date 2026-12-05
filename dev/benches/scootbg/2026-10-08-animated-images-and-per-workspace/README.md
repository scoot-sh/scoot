# scootbg release benchmark: animated images and per-workspace wallpapers (2026-10-08)

The release gate re-run for two branches: animated images, stage 1 (A), and
a wallpaper per workspace (B), each against `main` (base) on the same
machine.

- **A**: two rows beyond the margin, both idle PSS above the floor with an
  image (+0.13 to +0.14 MiB), in the class the maintainer waived on
  2026-09-28. Every other row is the same.
- **B**: eight rows beyond the margin, all idle PSS (+0.16 to +0.17 MiB),
  six gated. Four are in the waived class; the other two are total-with-floor
  color rows where scootbg still beats every competitor by 2.2 MiB or more.

## Method

Three trees shipped to the Asahi M2 (`Linux 7.1.13 aarch64`, 8 cores) as
`git archive`s of base `ddccc0fea`, A `a90da2ad1` and B `672134b2d`, each
built with `cargo build --release -p scoot -p scootbg` in its own
`nix develop` and `CARGO_TARGET_DIR`, plus `nix build .#scootbg` for the Disk
row. Neither branch touches `scripts/scootbg-bench/`. Per tree:

```sh
python3 scripts/scootbg-bench/bench.py run --out out-<base|A|B> --rounds 5 \
    --scoot bins-<t>/scoot --scootbg bins-<t>/scootbg \
    --scootbg-store "$(readlink -f pkg-<t>)" --images images
```

5 rounds, 60 s idle and window, as root (the harness creates cgroups), run
sequentially on an otherwise idle box (each record carries its `loadavg`).
The verdicts are the same-machine `compare` runs, by the documented margin
(the larger of 5% of the reference median, the combined spread and the unit
floor); against the published container run, absolute numbers are
indicative only. The image is the recorded 6000x4000 JPEG (sha256
`301279ff...27a0`): ImageMagick's `plasma:fractal` output depends on the
OpenMP thread count, and `-limit thread 3` reproduces it. Competitors: awww
0.12.1, swaybg 1.2.2, wbg 1.3.0, wpaperd 1.3.0 and hyprpaper 0.8.4, which
runs on the M2 and beats scootbg nowhere. awww's daemon died in some idle
rounds (3 to 8 failed rows per run), leaving 1 to 4 of 5 samples in those
cells; no verdict hinges on them.

## Comparison table (gated rows)

`published` is the last published scootbg number (the 2026-09-27 run; idle rows from the 2026-09-28 idle re-run, peak PSS from the 2026-09-28 peak runs). `same` / `REGRESSED` are the harness `compare` verdicts against base on this machine.

| Row | published | base | A (animated images) | B (per workspace) | A vs base | B vs base |
|---|---|---|---|---|---|---|
| Idle RSS above the floor, 1x 1080p, image (MiB) | 4.3 [4.2-4.3] | 4.0 [4.0-4.0] | 4.1 [4.1-4.1] | 4.2 [4.2-4.2] | same | same |
| Idle PSS above the floor, 1x 1080p, image (MiB) | 2.3 [2.3-2.4] | 2.3 [2.3-2.4] | 2.5 [2.5-2.5] | 2.5 [2.5-2.5] | REGRESSED | REGRESSED |
| Idle total with the floor (PSS above it + the floor + compositor copies), 1x 1080p, image (MiB) | 10.3 [10.2-10.3] | 10.3 [10.3-10.3] | 10.4 [10.4-10.4] | 10.4 [10.4-10.4] | same | same |
| Idle RSS above the floor, 2x 4K, image (MiB) | 4.4 [4.3-4.5] | 3.9 [3.9-3.9] | 4.0 [4.0-4.0] | 4.1 [4.1-4.1] | same | same |
| Idle PSS above the floor, 2x 4K, image (MiB) | 2.4 [2.4-2.5] | 2.3 [2.2-2.3] | 2.4 [2.4-2.4] | 2.4 [2.4-2.4] | REGRESSED | REGRESSED |
| Idle total with the floor (PSS above it + the floor + compositor copies), 2x 4K, image (MiB) | 34.0 [34.0-34.1] | 33.9 [33.9-33.9] | 34.0 [34.0-34.0] | 34.1 [34.0-34.1] | same | same |
| Idle RSS above the floor, 1x 1080p, color (MiB) | 3.8 [3.8-3.9] | 3.5 | 3.6 [3.5-3.6] | 3.7 [3.7-3.7] | same | same |
| Idle PSS above the floor, 1x 1080p, color (MiB) | 2.0 [2.0-2.1] | 2.1 [2.1-2.1] | 2.2 [2.1-2.2] | 2.2 [2.2-2.3] | same | REGRESSED |
| Idle total with the floor (PSS above it + the floor + compositor copies), 1x 1080p, color (MiB) | 2.0 [2.0-2.1] | 2.1 [2.1-2.1] | 2.2 [2.1-2.2] | 2.2 [2.2-2.3] | same | REGRESSED |
| Idle RSS above the floor, 2x 4K, color (MiB) | 3.8 [3.7-3.8] | 3.5 [3.5-3.5] | 3.6 [3.5-3.6] | 3.7 [3.7-3.7] | same | same |
| Idle PSS above the floor, 2x 4K, color (MiB) | 2.0 [2.0-2.1] | 2.1 [2.1-2.1] | 2.2 [2.1-2.2] | 2.2 [2.2-2.3] | same | REGRESSED |
| Idle total with the floor (PSS above it + the floor + compositor copies), 2x 4K, color (MiB) | 2.1 [2.0-2.1] | 2.1 [2.1-2.1] | 2.2 [2.1-2.2] | 2.2 [2.2-2.3] | same | REGRESSED |
| Idle wakeups in 60 s, 1x 1080p, image () | 0 | 0 | 0 | 0 | same | same |
| Idle wakeups in 60 s, 2x 4K, image () | 0 | 0 | 0 | 0 | same | same |
| Idle wakeups in 60 s, 1x 1080p, color () | 0 | 0 | 0 | 0 | same | same |
| Idle wakeups in 60 s, 2x 4K, color () | 0 | 0 | 0 | 0 | same | same |
| Idle CPU in 60 s, 1x 1080p, image (ms) | 0.0 | 0.0 | 0.0 | 0.0 | same | same |
| Idle CPU in 60 s, 2x 4K, image (ms) | 0.0 | 0.0 | 0.0 | 0.0 | same | same |
| Idle CPU in 60 s, 1x 1080p, color (ms) | 0.0 | 0.0 | 0.0 | 0.0 | same | same |
| Idle CPU in 60 s, 2x 4K, color (ms) | 0.0 | 0.0 | 0.0 | 0.0 | same | same |
| Peak memory (PSS), JPEG at start-up, 1x 4K (MiB) | 84.7 [84.2-85.6] | 85.3 [83.2-85.4] | 84.9 [83.6-85.6] | 84.3 [83.3-84.9] | same | same |
| Peak memory (PSS), live change to the JPEG, 1x 4K (MiB) | 101.3 [100.4-101.4] | 100.5 [99.7-101.2] | 101.5 [101.1-101.7] | 100.6 [99.2-101.2] | same | same |
| Set: latency to the JPEG (ms) | 472 [447-702] | 290 [279-305] | 299 [289-308] | 279 [278-298] | same | same |
| Set: CPU for the JPEG (ms) | 458 [437-683] | 281 [274-297] | 282 [282-286] | 274 [273-282] | same | same |
| Set: latency to a color (ms) | 16.7 [13.9-25.4] | 15.4 [11.8-27.2] | 34.4 [14.3-48.5] | 24.7 [20.2-32.2] | same | same |
| Set: CPU for a color (ms) | 4.3 [3.9-4.4] | 1.7 [1.2-1.9] | 1.8 [1.5-2.3] | 2.0 [1.8-2.2] | same | same |
| Startup: to a color on screen (ms) | 22.2 [20.4-30.0] | 27.2 [22.9-34.2] | 24.4 [21.7-35.3] | 25.3 [17.5-31.5] | same | same |
| Startup: CPU, color (ms) | 5.8 [4.8-7.6] | 4.0 [3.3-4.5] | 2.6 [2.3-3.7] | 2.7 [2.2-3.3] | same | same |
| Startup: to the JPEG on screen (ms) | 469 [465-498] | 310 [300-322] | 305 [301-333] | 304 [297-317] | same | same |
| Startup: CPU, JPEG (ms) | 444 [443-462] | 283 [280-300] | 285 [283-300] | 283 [281-295] | same | same |
| Restore: to the JPEG on screen (ms) | 482 [449-522] | 324 [310-337] | 324 [318-339] | 323 [314-324] | same | same |
| Restore: CPU, JPEG (ms) | 463 [432-484] | 287 [281-295] | 291 [280-297] | 289 [280-291] | same | same |
| Restore: to a color on screen (ms) | 20.0 [11.9-23.8] | 29.2 [28.1-30.5] | 31.7 [27.2-43.7] | 31.5 [27.9-36.8] | same | same |
| Restore: CPU, color (ms) | 2.3 [2.3-3.4] | 0.5 [0.5-0.6] | 0.7 [0.6-0.7] | 0.6 [0.5-0.6] | same | same |
| Size (bytes) | 1,866,680 | 1,841,928 | 1,907,464 | 1,907,464 | same | same |
| Disk (bytes) | 12,172,256 | 34,858,673 | 34,924,209 | 34,989,745 | same | same |

## Competitor rows that moved

- Restore CPU for the JPEG against awww went from a tie to a loss in A and
  B: awww ran 8-9 ms faster while scootbg was `same` against base.
- Set CPU for the JPEG loses to wpaperd in all three runs here, where the
  published container run won: wpaperd's software-GL path is far cheaper on
  the M2's CPUs. The machine, not the code.

## Sizes

Stripped `scootbg` (cargo release build, `strip --strip-all`):

| Tree | File (B) | Delta vs base | `.text` (B) | Delta vs base |
|---|---|---|---|---|
| base | 1,708,832 | - | 1,227,684 | - |
| A (animated images) | 1,774,368 | +65,536 | 1,268,772 | +41,088 |
| B (per workspace) | 1,774,368 | +65,536 | 1,309,892 | +82,208 |

The gated Size row (stripped binary + non-glibc `ldd` closure) moves by the same +65,536 B for both, inside the margin.

## Raw data

`base/`, `A/`, `B/`: each run's `table.md` (the rendered table and gate), `meta.json` (machine, versions, store paths, binary SHAs, harness state, static rows) and `runs.jsonl` (every raw run with its load average). `compare-A-vs-base.md` and `compare-B-vs-base.md` are the full harness `compare` outputs the verdict columns above come from.
