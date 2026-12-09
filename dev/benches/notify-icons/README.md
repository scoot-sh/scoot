# scootnotify: the icon-theme read off the daemon's loop (YAC-1175)

`Notify` to commit has a 3 ms target (the scootnotify design, Budgets). The
first card that named a theme icon read the installed icon themes on the
daemon's loop first: `scootui::icon::theme::Lookup` probes every directory
an `index.theme` lists (the real `hicolor` has 649). Since YAC-1175 one
worker thread reads them; the loop asks, draws the letter tile, and loads
the icon when the read lands.

## What is measured

`Sources::load` (`crates/scootnotify/src/popup/art.rs`), which the daemon's
`Popup::refresh` calls for every live card: how long it holds its caller on a
card whose `app_icon` is a theme name, themes not yet read. That is the
part of Notify to commit that this change moves; the rest of the turn is
unchanged. `icon drawn` is the wait from that call until the picture is in
the card's `Art`: the read on the worker plus the load that finds the file
and decodes it.

Fixture: two themes (`Bench` inheriting `hicolor`) of 649 directories each,
shaped like `hicolor` (13 sizes by 12 contexts at four scales, the scalable
and symbolic trees), eight directories filled, the icon in `hicolor`. Built
fresh in a temp dir under `SCOOT_ICON_BENCH_DIR` by the bench itself.

## Command

```sh
# tmpfs and virtiofs on the dev box (the home directory is virtiofs)
SCOOT_ICON_BENCH_DIR=/dev/shm cargo test --release -j 6 -p scootnotify --lib \
    popup::art::bench -- --ignored --nocapture --test-threads=1
SCOOT_ICON_BENCH_DIR=<a directory on the virtiofs mount> cargo test --release -j 6 -p scootnotify --lib \
    popup::art::bench -- --ignored --nocapture --test-threads=1
```

N=30 trials per cell, a fresh `Sources` each (the filesystem's own dentry
cache stays warm after the first trial, so the virtiofs minimum is a warm
one; the first trial is the cold one), no outliers discarded. x86_64,
8 vCPU, 2026-12-09, release build.

## Results (ms)

| cell | fs | min | median | p95 | max |
| -- | -- | -- | -- | -- | -- |
| load, themes not yet read, before | tmpfs | 2.937 | 3.057 | 3.328 | 8.326 |
| load, themes not yet read, **after** | tmpfs | 0.057 | 0.077 | 0.093 | 0.223 |
| load, themes not yet read, before | virtiofs | 134.819 | 161.818 | 210.832 | 232.696 |
| load, themes not yet read, **after** | virtiofs | 0.058 | 0.068 | 0.099 | 0.178 |
| icon drawn, from the call, after | tmpfs | 3.241 | 3.878 | 5.003 | 5.299 |
| icon drawn, from the call, after | virtiofs | 128.483 | 144.583 | 190.384 | 192.009 |
| load, themes read (any name), before | tmpfs | 0.029 | 0.030 | 0.049 | 0.117 |
| load, themes read (any name), after | tmpfs | 0.032 | 0.068 | 0.109 | 0.112 |
| load, themes read (any name), before | virtiofs | 0.661 | 0.849 | 1.083 | 1.230 |
| load, themes read (any name), after | virtiofs | 0.586 | 0.774 | 1.079 | 1.230 |

The loop no longer waits for the read: its cost on the first card is the
two-orders-of-magnitude-smaller request (a mutex, a pipe write, a thread
start on the first ask). The icon itself now arrives after the read, about
as late as it did (the price of the read moved, not removed). Later
lookups search the read in place and are unchanged: the 0.7 to 0.9 ms on
virtiofs is the file check and the PNG decode, which stay on the loop.

Raw outputs: `raw/before-*.txt` and `raw/after-*.txt` (the `before` files were
captured from a build without the `icon drawn` row).
