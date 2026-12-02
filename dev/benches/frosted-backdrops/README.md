# Frosted backdrops: measurements

Raw records for `feat/frosted-backdrops`. Base: `origin/main` at
`2a499a343f4889678a270f45b03f19318c46cf93`. Each block names the commit it
ran against. A shared 4-core cloud container: expect noise in timings.

## scootbg: the backdrop's cost per `set` (decode thread)

`cargo test --release -p scootbg --bin scootbg -- --ignored --nocapture --test-threads 1 backdrop::bench`
at `2bed3b8`:

```
test backdrop::bench::cost ... 1920x1080 -> 480x270: backdrop median 4.42 ms (min 4.26); lock picture median 7.33 ms (min 7.16)
2560x1440 -> 480x270: backdrop median 7.60 ms (min 6.45); lock picture median 7.29 ms (min 4.56)
3840x2160 -> 480x270: backdrop median 7.98 ms (min 7.66); lock picture median 7.51 ms (min 7.28)
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 556 filtered out; finished in 0.48s
```

End-to-end `scootbg set` (alternating two photos, `perf.sh`, headless scoot
release build, 10 runs each, ms), base vs head `2bed3b8`:

```
base-1920x1080: 154 121 136 109 125 126 123 121 125 113 
base-3840x2160: 220 230 202 215 223 263 213 240 290 315 
new-1920x1080: 133 138 139 151 166 128 145 129 128 123 
new-3840x2160: 230 216 221 236 224 206 259 219 235 215 
```

## Idle wakeups (10 s, one card shown) and memory (kB)

```
base-1920x1080: idle-10s scootnotify 0 scootbg 0 | rss-kb,pss-kb scootnotify 7640 5259 scootbg 13304 7044
base-3840x2160: idle-10s scootnotify 0 scootbg 0 | rss-kb,pss-kb scootnotify 7716 5318 scootbg 37556 19180
new-1920x1080: idle-10s scootnotify 0 scootbg 0 | rss-kb,pss-kb scootnotify 8728 6367 scootbg 13784 7586
new-3840x2160: idle-10s scootnotify 0 scootbg 0 | rss-kb,pss-kb scootnotify 8556 6223 scootbg 38072 19722
```

## Card repaint, frosted vs flat (`bench_frost`, release, 5 cards)

`cargo run --release -p scootnotify --example bench_frost` at `8ced694`
(machine busy with screenshot runs at the time; an earlier quiet run at
`2bed3b8`~ gave 1017 vs 1480 us at scale 1, 3675 vs 4620 us at scale 2):

```
backdrop output picture blur read+blur-ms(median of 21)
1920x1080 480x270 0 0.31
1920x1080 480x270 24 5.68
1920x1080 480x270 30 4.82
3840x2160 480x270 0 0.44
3840x2160 480x270 24 3.12
3840x2160 480x270 30 3.07
scale fill surface-px repaint-median-us(best of 9 rounds) repaint-p5-us layer-paint-median-us
1 flat 319272 1061.9 1024.5 247.1
1 frosted 319272 1281.0 1226.6 492.5
2 flat 1392384 3245.1 3168.4 904.1
2 frosted 1392384 4801.5 4526.5 1363.8
```

## Text contrast over the photo set (cards and center)

`MEASURE=1 WALLPAPER=<photo> scripts/default-desktop-shot.sh LOOK DIR`, then
`node lab/scripts/photo-contrast.mjs`, scootnotify at the review-fix tree
(settled dim over the plain and hovered frosted fill, frosted body ink
over the washed and lifted fill; the script measures the settled dim).
Exit 0, no FAIL on any surface. `foggy`'s bytes no longer match the sha256
in `lab/photos.json` (the CDN re-encoded it); it was measured anyway.
Worst bound per ink: afterglow cards fg 7.20 (no dim marks: the body is
fg), center fg 7.13 / dim 4.84; linen cards fg 9.26 / dim 4.93, center fg
9.17 / dim 5.04.

```
busy                         afterglow   cards                        1.00   foreground   4.5  126    7.01      10.57   ok
busy                         afterglow   cards (empty workspace)      1.00   foreground   4.5  134    7.01      10.32   ok
busy                         afterglow   center                       0.99   foreground   4.5  68     6.24      9.95    ok
busy                         afterglow   center                       0.99   dim          4.5  95     4.72      6.97    ok
busy                         linen       cards                        1.00   foreground   4.5  145    4.35      9.26    ok
busy                         linen       cards                        1.00   dim          4.5  1      4.48      4.93    ok
busy                         linen       cards (empty workspace)      1.00   foreground   4.5  142    4.35      9.26    ok
busy                         linen       cards (empty workspace)      1.00   dim          4.5  1      4.48      4.93    ok
busy                         linen       center                       1.00   foreground   4.5  82     3.27      9.17    ok
busy                         linen       center                       1.00   dim          4.5  101    2.96      5.21    ok
bright                       afterglow   cards                        1.00   foreground   4.5  143    5.04      8.21    ok
bright                       afterglow   cards (empty workspace)      1.00   foreground   4.5  146    5.04      8.21    ok
bright                       afterglow   center                       1.00   foreground   4.5  76     4.48      8.02    ok
bright                       afterglow   center                       1.00   dim          4.5  107    3.94      5.61    ok
bright                       linen       cards                        1.00   foreground   4.5  140    4.85      11.52   ok
bright                       linen       cards (empty workspace)      1.00   foreground   4.5  137    4.85      11.52   ok
bright                       linen       center                       1.00   foreground   4.5  75     7.92      11.13   ok
bright                       linen       center                       1.00   dim          4.5  107    3.18      6.54    ok
dark                         afterglow   cards                        1.00   foreground   4.5  140    6.46      11.36   ok
dark                         afterglow   cards (empty workspace)      1.00   foreground   4.5  141    6.46      11.36   ok
dark                         afterglow   center                       1.00   foreground   4.5  73     8.81      11.05   ok
dark                         afterglow   center                       1.00   dim          4.5  110    5.14      7.80    ok
dark                         linen       cards                        1.00   foreground   4.5  146    4.50      9.79    ok
dark                         linen       cards                        1.00   dim          4.5  1      4.66      5.28    ok
dark                         linen       cards (empty workspace)      1.00   foreground   4.5  146    4.50      9.79    ok
dark                         linen       cards (empty workspace)      1.00   dim          4.5  1      4.66      5.28    ok
dark                         linen       center                       1.00   foreground   4.5  79     3.30      9.53    ok
dark                         linen       center                       1.00   dim          4.5  103    2.91      5.52    ok
saturated                    afterglow   cards                        1.00   foreground   4.5  143    4.56      7.20    ok
saturated                    afterglow   cards (empty workspace)      1.00   foreground   4.5  143    4.56      7.20    ok
saturated                    afterglow   center                       1.00   foreground   4.5  84     3.87      7.13    ok
saturated                    afterglow   center                       1.00   dim          4.5  100    3.54      4.84    ok
saturated                    linen       cards                        1.00   foreground   4.5  139    4.99      12.39   ok
saturated                    linen       cards                        1.00   dim          4.5  1      5.19      6.74    ok
saturated                    linen       cards (empty workspace)      1.00   foreground   4.5  139    4.99      12.39   ok
saturated                    linen       cards (empty workspace)      1.00   dim          4.5  1      5.19      6.74    ok
saturated                    linen       center                       1.00   foreground   4.5  84     3.31      11.99   ok
saturated                    linen       center                       1.00   dim          4.5  98     3.83      7.14    ok
foggy                        afterglow   cards                        1.00   foreground   4.5  148    5.24      8.63    ok
foggy                        afterglow   cards (empty workspace)      1.00   foreground   4.5  150    5.24      8.63    ok
foggy                        afterglow   center                       1.00   foreground   4.5  79     4.08      8.45    ok
foggy                        afterglow   center                       1.00   dim          4.5  104    4.66      5.80    ok
foggy                        linen       cards                        1.00   foreground   4.5  139    4.82      11.41   ok
foggy                        linen       cards (empty workspace)      1.00   foreground   4.5  148    4.82      11.41   ok
foggy                        linen       center                       1.00   foreground   4.5  78     3.81      11.04   ok
foggy                        linen       center                       1.00   dim          4.5  104    3.16      6.51    ok
portrait                     afterglow   cards                        1.00   foreground   4.5  141    6.74      12.02   ok
portrait                     afterglow   cards (empty workspace)      1.00   foreground   4.5  141    6.74      12.02   ok
portrait                     afterglow   center                       1.00   foreground   4.5  72     9.03      11.56   ok
portrait                     afterglow   center                       1.00   dim          4.5  110    5.22      8.15    ok
portrait                     linen       cards                        1.00   foreground   4.5  143    4.43      9.66    ok
portrait                     linen       cards (empty workspace)      1.00   foreground   4.5  143    4.43      9.66    ok
portrait                     linen       center                       1.00   foreground   4.5  82     3.35      9.41    ok
portrait                     linen       center                       1.00   dim          4.5  102    2.85      5.04    ok
```

## Reduced transparency, live

`reduce.sh` at `8ced694`: `scoot msg subscribe accessibility` printed

```
{"type":"subscribed","events":["accessibility"]}
{"type":"accessibility","reduce_transparency":false}
{"type":"accessibility","reduce_transparency":true}
{"type":"accessibility","reduce_transparency":false}
```

and the card pixel at (1180, 60) read (60, 55, 66) frosted, (27, 29, 28)
(afterglow's opaque `surface`) after `reduce-transparency = true` and
`scoot msg reload`, and (60, 55, 66) again after turning it off
(`reduce-off.webp`, `reduce-on.webp`).
