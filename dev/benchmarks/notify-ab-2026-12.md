# Notification daemon resource ratchet: scootnotify vs mako, dunst and swaync (x86_64 box, 2026-12-10)

Run on an **x86_64 Fedora 44 container** (8 vCPU, kernel 6.18.56, virtiofs
root), not the Asahi M2 and not the aarch64 dev VM of the
[2026-11 A/B](notify-ab-2026-11.md). The M2 was not reachable, so every
M2-only row below is marked not measured. Do not set these absolute numbers
against the M2 or dev-VM numbers; read the ordering and the ratios. This
note is kept next to the 2026-11 one, not over it.

Two full passes, the second with the daemon order reversed (run1:
scootnotify, mako, dunst, swaync; run2: the opposite). Every cell shows
`run1 / run2`. The box was quiet: load average 0.76 at the start of run1
and 0.01 at the start of run2, no other scoot, mako, dunst, swaync or
dbus-daemon process (`meta.txt` in each run directory records the process
list, load at start and end, and parameters). Wall time about 38 minutes per
pass.

Binaries:

* `scoot 0.8.1` and `scootnotify 0.8.1`: the x86_64 release downloads,
  SHA256SUMS-checked (full sums in `meta.txt`).
* `mako 1.11.0`, `dunst 1.13.2`, `swaync 0.12.6`: the Fedora 44 RPMs,
  unpacked into a user directory with their dependency RPMs (everything but
  glibc) and run with `LD_LIBRARY_PATH` pointing at it. Nothing was installed
  system-wide. Packaged defaults apart from the card geometry and font below.
  mako is the stock build, not the design's "lean mako".

Per-iteration values are in `dev/benchmarks/notify-ab-2026-12-data/run1/` and
`run2/`, with `run1.log` and `run2.log` beside them. Stats as in the
2026-11 note:

```sh
awk -f scripts/launcher-ab-bench/stats.awk dev/benchmarks/notify-ab-2026-12-data/run1/mako-cold.txt
```

## What changed in the harness

`scripts/notify-ab-bench/bench.sh` now takes dunst and swaync (`DUNST`,
`SWAYNC`; `ORDER` picks the daemons, so `ORDER="scootnotify mako"` is the old
A/B). It adds start-up to owning the bus name, fd and thread counts at idle
and with a card up, a static section (binary size as shipped, symbols,
shared-library closure by `ldd`) and the **flood row**. The flood sender is
`scripts/notify-ab-bench/flood.py`: one bus connection, 10,000 `Notify` in
10 s on an absolute schedule (stdlib python, hand-written D-Bus framing),
counting replies and their latency. A `busctl` loop cannot do it: each call
is a new process and connection (about 21 ms here).

All four draw top-right, 360 px wide, 12 px margin, in DejaVu Sans 10 points
(dunst and mako through their config, swaync through an appended
`* { font-family ... }` rule in its stylesheet). swaync runs with
`GSK_RENDERER=cairo` and `GSETTINGS_BACKEND=memory` (no GPU, no dconf). The
detector is still the screenshot-diff poll; the cards still differ (see
Caveats).

## Budget rows (design: Architecture, Budgets)

Targets are the design's. "scootnotify here" is this x86_64 box.

The idle RSS and stripped binary rows were re-ratified on 2026-12-11; see
"Follow-up, 2026-12-11" at the end of this note.

| Row | Target | scootnotify here | mako / dunst / swaync here | Verdict |
|---|---|---|---|---|
| Idle RSS, no cards | at most 3.0 MB | 3,670 / 3,656 kB | 4,520 / 6,134 / 34,880 kB (run1) | **misses the target**, beats all three ([YAC-1184](https://linear.app/yackey-labs/issue/YAC-1184)) |
| Idle PSS | at most 1.6 MB | 3,662 / 3,648 kB | 4,512 / 6,130 / 34,347 kB | **misses**; read the PSS note below |
| Idle wakeups | 0 in 60 s | windows 2-30: 0 in every cell of both passes; window 1: 2 fresh, 8 and 11 after one card | mako 0 in every window; dunst and swaync 0 in windows 2-30 (their window 1 is invalid, see below) | steady state met; window 1 was the input-idle notification's one turn plus the zone-file `statx` sleeps on this virtiofs root; the sleeps are removed, and the 1 switch left is what `pause_when_idle_secs` needs ([first-minute wakeups](#first-minute-idle-wakeups-re-run-2026-12-11)) |
| Threads at idle | 1 | 1 (1 with a card) | 1 / 5 / 6 (mako 2 with a card) | met, ties mako |
| fds at idle | at most 9 (was 8; re-set, see [fds at idle](#fds-at-idle-re-run-2026-12-11)) | 10 (11 with a card); 9 (11 with a card) after the fix | 8 / 9 / 8 | met after the fix; one over mako ([YAC-1183](https://linear.app/yackey-labs/issue/YAC-1183)) |
| One card on screen, scale 1 | at most +0.6 MB | +200 / +212 kB Rss | +5,528 / +5,516 / +8,624 kB | met |
| `Notify` to commit | at most 3 ms on the M2 | **not measured**: needs the M2 and a debug log stamp | not measured | open |
| Startup to name owned | at most 15 ms | 42 / 42 ms median (p95 59 / 77, min 33) | 56 / 71 / 1,291 ms | **inconclusive, probably over**: the poll period is one bus round trip, about 21 ms here, so a 15 ms target cannot be resolved |
| Stripped binary | at most 1.6 MB (aarch64) | 2,036,376 B aarch64 (v0.8.1 release, size only), 2,382,520 B x86_64 | 103,560 / 228,768 / 686,280 B x86_64 | **misses the target** ([YAC-1184](https://linear.app/yackey-labs/issue/YAC-1184)); the competitors' binaries are small because they link their toolkits dynamically |
| Closure | glibc, libgcc_s, the font | 3 shared libs, 3.8 MB by `ldd` (libc, libm, libgcc_s), plus the font | 45 libs 25.9 MB / 47 libs 24.7 MB / 147 libs 89.1 MB | met; the Nix closure (design: mako's 183.4 MiB) was not built here |

PSS note: on this box scootnotify's PSS equals its RSS because its resident
pages are mostly its own 2.4 MB executable (`Private_Clean` 2,408 kB in
`smaps_rollup`), which no other process maps. On the aarch64 dev VM the same
daemon showed PSS at 55 % of RSS (1,989 of 3,600 kB). That difference was not
isolated, so the 1.6 MB PSS target is neither cleanly met nor cleanly failed
by this run; RSS is the figure to compare.

## A/B rows (N=30 per pass; medians, run1 / run2)

| row (run1 / run2) | scootnotify | mako | dunst | swaync |
|---|---|---|---|---|
| idle Rss kB | 3670 / 3656 | 4520 / 4524 | 6134 / 6110 | 34880 / 34890 |
| idle Pss kB | 3662 / 3648 | 4512 / 4516 | 6130 / 6106 | 34347 / 34351 |
| idle USS kB | 3662 / 3648 | 4512 / 4516 | 6130 / 6106 | 33822 / 33820 |
| card showing, Rss kB | 3870 / 3868 | 10048 / 10012 | 11650 / 11496 | 43504 / 43606 |
| card showing, Pss kB | 3784 / 3782 | 9606 / 9576 | 11204 / 11102 | 41576 / 41562 |
| card cost, Rss kB (showing minus idle, medians) | 200 / 212 | 5528 / 5488 | 5516 / 5386 | 8624 / 8716 |
| Rss after 33 cards shown and closed, kB | 3324 / 3288 | 10032 / 9860 | 11600 / 11752 | 46816 / 46632 |
| idle threads | 1 / 1 | 1 / 1 | 5 / 5 | 6 / 6 |
| card-showing threads | 1 / 1 | 2 / 2 | 7 / 7 | 6 / 6 |
| idle fds | 10 / 10 | 8 / 8 | 9 / 9 | 8 / 8 |
| card-showing fds | 11 / 11 | 8 / 8 | 9 / 9 | 9 / 9 |
| start-up to name owned, ms, median | 42 / 42 | 56 / 61 | 71 / 67 | 1291 / 1194 |
| start-up to name owned, ms, p95 | 59 / 77 | 138 / 124 | 165 / 132 | 1937 / 1414 |
| warm notify to first frame, ms, median | 64 / 61 | 62 / 62 | 60 / 61 | 96 / 92 |
| cold first card, ms, median | 56 / 59 | 77 / 82 | 99 / 103 | 106 / 105 |
| cold first card, ms, p95 | 76 / 69 | 122 / 130 | 129 / 208 | 168 / 186 |
| idle, fresh: voluntary ctxt switches in window 1, max over windows 2-30, cpu ticks in 30 windows | 2, 0, 0 / 2, 0, 0 | 0, 0, 0 / 0, 0, 0 | -23, 0, 0 / -18, 0, 0 | -6640, 0, 0 / -6360, 0, 0 |
| idle, closed: voluntary ctxt switches in window 1, max over windows 2-30, cpu ticks in 30 windows | 8, 0, 0 / 11, 0, 0 | 0, 0, 0 / 0, 0, 0 | -34, 0, 0 / -32, 0, 0 | -6664, 0, 0 / -6502, 0, 0 |

Reading it:

* **Memory.** scootnotify has the smallest idle (0.81x mako, 0.60x dunst,
  0.11x swaync) and the only nearly free card (+0.2 MB; the others +5.5 to
  +8.7 MB). After 33 cards shown and closed it is at 3.3 MB, below its idle
  figure. mako and dunst stay at their card-showing size (10.0 and 11.6 MB);
  swaync grows to 46.8 MB.
* **Threads.** scootnotify 1, tied with mako; dunst runs 5 to 7 threads, swaync 6.
* **Latency.** Warm is a tie across scootnotify, mako and dunst (60 to 64 ms
  median including a harness floor of about 41 ms); swaync is about 30 ms
  slower (92 to 96). Cold, scootnotify's first card lands at 56 to 59 ms
  against 77 to 82 (mako), 99 to 103 (dunst) and 105 to 106 (swaync). The
  floors are larger than in the dev-VM run (bus round trip 21 ms against
  7 ms), so differences under about 20 ms are ties.
* **Idle wakeups.** Window 1 of the dunst and swaync cells is negative: a
  start-up thread exited between the first and second sample and took its
  counter with it, so that window is not a measurement. Windows 2-30 are 0
  for all four daemons in all 16 cells, and cpu ticks over 30 windows are 0
  everywhere.

## Flood row: 10,000 `Notify` in 10 s from one sender

Replies are counted until 5 s after the last send. The expiry and dismiss
samples are taken 2 s, 17 s and 20 s after the send; the dismiss is each
daemon's own tool. One run per pass (a stress shape, not a distribution).

| row (run1 / run2) | scootnotify | mako | dunst | swaync |
|---|---|---|---|---|
| calls answered of 10,000 (within 5 s of the last send) | 10000 / 10000 | 10000 / 10000 | 4194 / 4167 | 10000 / 10000 |
| reply latency, ms, median and max | 0.3 and 14.6 / 0.3 and 14.4 | 0.5 and 18.7 / 0.4 and 17.9 | 4893.7 and 10808.9 / 5146.8 and 10834.1 | 2089.3 and 4428.2 / 2149.6 and 4401.9 |
| CPU over the send window, ticks (10 ms) | 212 / 229 | 486 / 449 | 1609 / 1618 | 1593 / 1591 |
| voluntary ctxt switches over the send window | 30743 / 30343 | 7655 / 7945 | 41262 / 40727 | 25974 / 25723 |
| Rss before, kB | 3720 / 3684 | 4376 / 4264 | 5812 / 6036 | 33820 / 33704 |
| Rss right after the last send, kB | 7448 / 7424 | 22836 / 22560 | 37444 / 37428 | 2004800 / 2004520 |
| peak Rss (VmHWM), kB | 8404 / 8660 | 24076 / 23612 | 45044 / 44736 | 2193052 / 2186412 |
| Rss after 15 s more (default expiries), kB | 6160 / 6136 | 22836 / 22560 | 40824 / 39164 | 2165964 / 2159584 |
| Rss 3 s after dismiss-all, kB | 5316 / 5444 | 22856 / 22568 | 44312 / 43988 | 2120092 / 2113668 |
| CPU over the whole row (flood, 15 s wait, dismiss-all), ticks | 232 / 251 | 547 / 512 | 4867 / 4757 | 3094 / 3026 |
| a new Notify afterwards is answered and its card shows | yes / yes | yes / yes | yes / yes | yes / yes |

Reading it:

* scootnotify answered every call (median 0.3 ms, max 14.6 ms), used the
  fewest CPU ticks (2x fewer than mako, 7x fewer than dunst and swaync),
  peaked at 8.4 to 8.7 MB against mako 24 MB, dunst 45 MB and swaync
  **2.2 GB**, and gave about 2 MB back after the expiries and dismiss-all.
* **scootnotify loses one flood sub-row**: voluntary context switches, about
  3 per call (30.3 to 30.7 thousand) against mako 0.8 per call and swaync 2.6
  ([YAC-1181](https://linear.app/yackey-labs/issue/YAC-1181)). dunst is worse (4.1 per call).
* dunst answered only 4,167 to 4,194 of 10,000 calls within 5 s of the last
  send (reply latency median about 5 s). swaync answered all, with a 2.1 s
  median, and grew to 2.0 GB resident. Neither is ours to fix.
* No daemon died, and every one answered a new `Notify` and showed its card
  after the flood and a dismiss-all.

## Findings filed

| Ticket | Row | Result |
|---|---|---|
| [YAC-1181](https://linear.app/yackey-labs/issue/YAC-1181) | flood wakeups | 3 switches per call, mako 0.8; fixed for slow filesystems, see the 2026-12-11 follow-up |
| [YAC-1182](https://linear.app/yackey-labs/issue/YAC-1182) | first-window idle wakeups | 2 to 11 against mako 0; attributed and cut to 1, the idle notification `pause_when_idle_secs` needs (see below) |
| [YAC-1183](https://linear.app/yackey-labs/issue/YAC-1183) | fds at idle | 10 against a budget of 8, mako 8; fixed to 9 against a re-set budget of 9 (see below) |
| [YAC-1184](https://linear.app/yackey-labs/issue/YAC-1184) | idle RSS and binary size | 3.66 MB and 2.0 to 2.4 MB against 3.0 MB and 1.6 MB |

Open and not measured here: `Notify` to commit (M2 and a debug log stamp),
the Nix closure, PSS on aarch64 for this release.

## Follow-up 2026-12-11: flood wakeups ([YAC-1181](https://linear.app/yackey-labs/issue/YAC-1181))

**Re-run on a different box:** a 4-vCPU x86_64 cloud sandbox (kernel 6.18.44, ext4 root, no virtiofs). Do not compare these numbers with the tables above; compare base and fix with each other, and each with mako on the same box. The scootnotify binaries are release builds:

* base: `origin/main` at `1bb28a35`.
* fix: this branch.

mako 1.11.0 comes from the pinned nixpkgs, the same version as above. Every run started with no `rustc` running, no other bench in a latency or flood phase (sibling idle phases ran meanwhile), and a 1-minute load under 1.0. The load at start and end is in `loads.txt`. Raw data: `dev/benchmarks/notify-ab-2026-12-data/flood-wakeups/`.

**Cause.** The loop laid the popup stack out on every turn that was not an animation frame tick. A flood call takes two turns: one answers the call, and one flushes the reply. Each layout `statx`es the zone file (`/etc/localtime`), lays out every live card, and allocates the live list.

Past the per-sender rate limit (20/s, burst 40), a `Notify` changes nothing the stack shows. That covers about 9,760 of the flood's 10,000 calls. In strace of 1,000 calls in 1 s on base, the main thread made 1,258 `statx` calls and 507 `ppoll` calls, and the other threads made no system calls. With the fix it made 103 `statx` calls, all for cards that were shown (`strace/`).

On ext4, `statx` never sleeps, so base already costs about 1 switch per call here. On a filesystem where `statx` is a round trip, each one sleeps. The ratchet box had a virtiofs root, which gives 1 poll plus 2 zone checks, or 3 per call.

To show this without a virtiofs box, the `fuse` rows point `TZ` at the same zone file through a bindfs FUSE mount with `attr_timeout=0,entry_timeout=0`. One uncached `statx` there costs several FUSE round trips, so base reaches 10 to 11 per call.

**The fix.** The store keeps a revision of its live set. A turn that only the bus started lays the stack out only when that revision moved or the popup asked for a layout.

Flood row: 10,000 `Notify` in 10 s from one sender, two runs per cell (`bench.sh --phase flood`, run order base, fix, mako, then fuse base, fix, fix, base, then fix, base, mako).

| row (run 1 / run 2) | base | fix | mako |
|---|---|---|---|
| calls answered | 10000 / 10000 | 10000 / 10000 | 10000 / 10000 |
| voluntary switches, ext4 zone file | 10081 / 10175 | 10267 / 10301 | 7768 / 7601 |
| voluntary switches, FUSE zone file | 110800 / 102046 | 13598 / 13545 | not run |
| CPU ticks (10 ms), ext4 | 157 / 135 | 48 / 46 | 443 / 452 |
| CPU ticks (10 ms), FUSE | 235 / 212 | 51 / 51 | not run |
| peak Rss (VmHWM) kB, ext4 | 10848 / 10736 | 10908 / 10920 | 26800 / 26512 |
| peak Rss (VmHWM) kB, FUSE | 10904 / 10972 | 10904 / 10932 | not run |
| reply ms, median and max, ext4 | 0.2 and 4.1 / 0.2 and 4.9 | 0.2 and 2.2 / 0.1 and 2.9 | 0.4 and 7.5 / 0.4 and 8.4 |
| a new Notify afterwards shows its card | yes / yes | yes / yes | yes / yes |

`Notify` to first frame (`bench.sh --phase latency`, N=30 per run, three runs each, interleaved base, fix, fix, base, base, fix; ms, pooled median and p95):

| row | base | fix |
|---|---|---|
| warm | 14, p95 16 | 14, p95 16 |
| cold first card | 15, p95 17 | 13, p95 16 |
| floor (bus call + screenshot), median per run | 10, 10, 10 | 10, 10, 11 |

Reading it:

* With the zone file on FUSE, the flood costs 1.36 switches per call instead of 10.2 to 11.1. What is left is the layouts of the roughly 240 cards the rate limit let through.
* On ext4 the switch count stays at about 1.0 per call, since nothing slept there before. The fix's two runs are 1.5 % above base's (10,267 and 10,301 against 10,081 and 10,175). That is about the spread between base's own two runs (0.9 %), so it is not a gain and probably not a loss. CPU over the flood falls from 135 to 157 ticks to 46 to 48, which is a tenth of mako's.
* Latency and peak Rss are unchanged within run-to-run spread.
* **Still above mako on ext4: 1.03 against 0.77 per call.** The sender paces one call a millisecond. A daemon that answers each call as it arrives wakes once per call; it reads two calls in one wake only when the second is already queued, which means it was still busy with the first. mako batches about 22 % of the calls that way because it spends nine times the CPU per call. Matching it would mean delaying replies on purpose, which trades latency for the counter, so this change does not.

## Caveats

* **Not the M2.** x86_64, virtiofs root, 8 vCPU. The bus round trip is 21 ms
  (7 ms on the dev VM), so the latency cells carry a floor of about 40 ms.
* **The cards are not identical.** scootnotify draws three lines (summary, app
  and time, body); mako and dunst two; swaync a rounded card with its own
  padding. Buffer sizes and work per frame differ.
* **Start-up** is spawn to the first successful `NameHasOwner` poll, polled
  back to back, so it is quantized by one bus round trip (about 21 ms here).
  It includes exec and library loading. swaync's 1.2 to 1.3 s is GTK 4 and
  libadwaita start-up.
* **Memory** is Rss, Pss and USS of one process. The competitors link a
  different set of libraries (Fedora builds), and the closure row counts them
  by `ldd` including glibc, which is not the Nix closure.
* **Flood**: one run per pass, one connection, 1,000 calls per second on an
  absolute schedule, the same for all four. "Answered" means a reply within
  5 s of the last send. Each call passes `expire_timeout -1` (the daemon's
  default expiry).
* Not covered: a bar attached, pause-when-idle, icons and images, markup,
  rendering quality, a real GPU or scaled output, many monitors, the M2.

## Reproduce

```sh
# BIN_DIR holds scoot and scootnotify; mako, dunst, swaync (and their ctl tools) on PATH
BIN_DIR=~/nab/bin OUT=~/nab/run1 scripts/notify-ab-bench/bench.sh
ORDER="swaync dunst mako scootnotify" BIN_DIR=~/nab/bin OUT=~/nab/run2 scripts/notify-ab-bench/bench.sh
# smoke (about 2 minutes, proves the harness, not a result):
N=2 IDLE_N=1 IDLE_SECS=3 FLOOD_N=500 FLOOD_SECS=1 FLOOD_WAIT=2 ...
# one daemon's flood row alone, on a session bus:
dbus-run-session -- scripts/notify-ab-bench/bench.sh --phase flood mako
```

Needs `busctl`, `dbus-run-session` and, for the flood row, `python3`
(`FLOOD=0` skips it).

## Conclusion

scootnotify has the lowest resource use of the four on every row that is a
resource: idle and card memory, threads (tied with mako), CPU and peak memory
under a flood, shared-library closure, and it is first on cold start. It loses
four rows, each filed above: fds at idle, wakeups under a flood, the
first-minute wakeups (since cut to the 1 the idle pause needs, see
[below](#first-minute-idle-wakeups-re-run-2026-12-11)), and its own targets
for idle RSS and binary size. The
M2-only `Notify` to commit row is still open.

## Follow-up, 2026-12-11: binary size and idle Rss ([YAC-1184](https://linear.app/yackey-labs/issue/YAC-1184))

Re-run on **this sandbox box**: x86_64, 4 vCPU, ext4 root, the Nix dev
shell's toolchain (rustc 1.99.1) and glibc. It is not the box above, so do
not set these absolute numbers against the table above. Raw data, the
scripts and the per-run load are in `notify-ab-2026-12-data/size-rss/`.

Main has grown since v0.8.1 (toasts, card icons, capsules, the center's
group tiles). origin/main at `1bb28a35` builds a **2,937,896 B** stripped
x86_64 binary here, against the 2,382,520 B of the v0.8.1 release.

### Where the bytes go

Attribution is from `nm -S` on the same build with `strip = false`
(`size-rss/bloat.py`). Each symbol goes to the crate its path starts
with, and a trait impl goes to its self type's crate, as `cargo bloat`
does. Sections of the stripped file: `.text` 2,391,007, `.rodata`
187,912, `.eh_frame` 163,936, `.rela.dyn` 84,048, `.data.rel.ro` 57,784
and `.eh_frame_hdr` 25,204 bytes.

| crate (.text, bytes) | origin/main | this change |
|---|---|---|
| scootnotify | 666,630 | 677,620 |
| core (fmt, sort, float printing, monomorphised slices) | 288,166 | 231,296 |
| wayland_client (`parse_event` and `queue_callback` per interface, per `App`) | 157,563 | 157,563 |
| scoot_ipc | 151,277 | 4,090 |
| scootui | 149,692 | 149,692 |
| std | 135,173 | 134,708 |
| alloc | 114,708 | 113,198 |
| toml + toml_parser + toml_datetime | 142,636 | 142,636 |
| ttf_parser | 92,558 | 92,558 |
| serde_json + serde_core | 80,888 | 63,744 |
| std's backtrace symbolizer (gimli, addr2line, rustc_demangle) | 68,866 | 68,866 |
| png, fdeflate, miniz_oxide, crc32fast, simd_adler32 | 74,940 | 74,940 |
| everything else | 245,632 | 242,944 |
| **all text symbols** | **2,368,729** | **2,153,855** |

The biggest avoidable part was **scoot-ipc's `Response` decoder**. The
toast thread read its connection through `scoot_ipc::Client`, which decodes
every line into `Response` and so links a deserializer for every reply and
event scoot sends. The single function `<Response as Deserialize>` was
105,010 B, with window, output, shortcut and look snapshot visitors around
it: about 230 KB of symbols whose names include `scoot_ipc`. The toast
thread now decodes into a two-variant enum (`toast/wire.rs`). Its tests
pin the wire against `scoot_ipc::encode`. The stripped binary drops to
**2,688,040 B (-249,856 B, -8.5 %)**.

What is left, and why it stays:

* **scootnotify's own code (678 KB).** `daemon::run_loop` alone is 98,746
  B, because LTO inlines the loop's whole call tree into it. It only gets
  smaller at a lower opt level (below), or by cutting features.
* **toml (143 KB) and the config's `Deserialize` impls (about 80 KB more,
  counted under scootnotify).** This is `notify.toml`. Already on the
  workspace's lockfile version; there is no smaller drop-in.
* **wayland_client (158 KB).** One `parse_event` per interface and one
  `queue_callback` per interface and `App` type. Three surfaces have their
  own `App` (stack, center, toast), so dispatch is generated for each.
  Merging them is a design change, not a size fix.
* **std's backtrace symbolizer (69 KB, about 90 KB with its callers).** It
  is reachable from the default panic hook. Removing it needs nightly
  (`-Zbuild-std` with `panic_immediate_abort`), which is not an option on
  a stable toolchain.
* **ttf_parser (93 KB) and the PNG stack (75 KB, plus a 16 KB crc32
  table).** Card text and icons need both. `Face::parse` alone is 13 KB.
* **Relocations.** The binary is PIE: 84 KB of `.rela.dyn` in the file and
  56 to 60 kB of `.data.rel.ro` dirtied at start. Linking non-PIE would
  save both but drop ASLR, so it was not done.
* **No embedded tables** beyond crc32's 16 KB and core's float tables
  (17 KB). No `include_bytes!` reaches the binary.

### Profile: measured, not changed

Under fat LTO, the binary crate's opt level drives the whole merged
module, dependencies included. So a package override
(`[profile.release.package.scootnotify] opt-level`) shrinks the binary
like a workspace-wide change would, without touching any other binary.
The workspace profile already has `lto = "fat"`, `codegen-units = 1`,
`panic = "abort"` and `strip = true`, so opt-level is the only knob left.

| scootnotify, this change | opt-level 3 (kept) | "s" | "z" |
|---|---|---|---|
| stripped bytes | 2,688,040 | 2,372,648 | 2,270,248 |
| card stack repaint, default style, µs median (two rounds) | 596 / 592 | 822 / 807 | 831 / 808 |
| card stack repaint, pill+soft+badge+accent, µs | 1,073 / 1,022 | 1,255 / 1,253 | 1,335 / 1,340 |
| static repaint, 5 cards (bench_motion), µs | 761 | 1,013 | 977 |
| enter slide, start (layers), µs | 1,388 | 1,812 | 1,583 |

`s` and `z` cost **+11 to +40 %** on every repaint and motion frame measured (`render-microbench.txt`,
`bench_styles` and `bench_motion`, best of 9 rounds, interleaved, 1-minute
load 0.06 to 1.14). That is a run-time cost for a size win, so the
profile stays at 3. The end-to-end rows below could not see the
difference: every variant's latency sits on the harness floor.

### End to end, before and after

`bench.sh` with `ORDER=scootnotify IDLE_N=0`, release builds, the same
`scoot` binary for all, N=30. Two passes, the second in reverse order.
Each run started only once `pgrep -c rustc` printed 0 and the 1-minute
load was under 1.0 (0.06 to 0.76 at the starts, `runbench.log`). Cells
are `pass1 / pass2` medians.

| row | origin/main | this change | change + opt "s" | change + opt "z" |
|---|---|---|---|---|
| stripped binary, B | 2,937,896 | 2,688,040 | 2,372,648 | 2,270,248 |
| idle Rss, kB | 7,048 / 7,016 | 6,842 / 6,848 | 6,460 / 6,464 | 6,400 / 6,440 |
| idle Pss, kB | 4,924 / 4,918 | 4,697 / 4,756 | 4,259 / 4,372 | 4,195 / 4,328 |
| card showing Rss, kB | 7,308 / 7,310 | 7,130 / 7,128 | 6,754 / 6,746 | 6,672 / 6,708 |
| warm notify to first frame, ms (median, p95) | 15, 16 / 13, 14 | 16, 22 / 14, 15 | 13, 14 / 14, 15 | 13, 14 / 13, 15 |
| cold first card, ms | 15, 16 / 14, 18 | 14, 15 / 13, 16 | 13, 15 / 13, 16 | 13, 15 / 13, 16 |
| start-up to name owned, ms | 11 / 11 | 11 / 11 | 10 / 10 | 10 / 10 |
| flood: 10,000 Notify answered | 10000 / 10000 | 10000 / 10000 | 10000 / 10000 | 10000 / 10000 |
| flood CPU, ticks | 160 / 149 | 163 / 136 | 153 / 136 | 147 / 172 |
| flood voluntary ctxt switches | 10,114 / 10,187 | 9,940 / 10,175 | 10,044 / 10,118 | 10,049 / 10,130 |
| flood peak Rss, kB | 10,836 / 10,860 | 10,764 / 10,708 | 10,348 / 10,288 | 10,316 / 10,288 |
| idle fds / threads | 18 / 3 | 17 / 3 | 17 / 3 | 17 / 3 |

The change takes 180 to 206 kB off idle Rss and 3 to 4 % off every
memory row. Latency, CPU and wakeups do not move. The fd count is one
lower because the toast thread reads through the socket it holds instead
of a duplicate. Main's 18 fds and 3 threads, against v0.8.1's 10 and 1,
are YAC-1183's, not this ticket's.

### Why the executable's pages are `Private_Clean`

They are page cache, not copies. In `smaps`, a clean file page counts as
private when this process is the only one mapping it. Relocations do not
cause it: they dirty only the 56 to 60 kB RELRO segment, which shows as
`Private_Dirty`/`Anonymous` (`smaps-wire3-idle.txt`). The proof is
`smaps-hold.txt`. Another process mapping the same file read-only turns
all 2,556 kB into `Shared_Clean`, and the daemon's Pss drops from 4,593 to
3,289 kB. On a desktop with one daemon, no other process maps it, so its
pages are counted once, in full, whatever the link mode.

**Can idle Rss drop by touching fewer pages at start? Not in practice.**
The executable's text is resident almost in full even when the file
starts cold. With the binary copied by `O_DIRECT` (out of the page cache),
2,084 and 2,276 of 2,336 kB of text were resident at idle, 89 and 97 %
(`smaps-cold-idle*.txt`). Readahead (128 kB here) and fault-around map
whole neighbourhoods of each page touched, and start-up touches code
spread across the text. Shrinking the resident set takes a smaller
binary or link-order control (a symbol ordering file), which stable cargo
does not offer. A `madvise(MADV_PAGEOUT)` on the text after start would
just move the faults to the first notification.

**What idle Rss is made of** (this change, `smaps-*.txt`):

| part | fonts read (as on a writable `/usr/share`) | fonts mapped (read-only mount, mode 0444, as in the Nix store) |
|---|---|---|
| executable file pages (text, rodata, RELRO) | 2,560 kB | 2,560 kB |
| font bytes | 1,444 kB anonymous (DejaVuSans 748 + Bold 696, read whole) | 384 kB file pages (192 each, only the glyphs touched) |
| other anonymous (heap, stacks, buffers) | 380 kB | 384 kB |
| shared libraries (libc, libm, ld.so, libgcc_s), shared with the session | 2,600 kB | 2,600 kB |
| **Rss / Pss** | **6,880 / 4,593 kB** | **5,790 to 5,850 / 3,700 to 3,770 kB** |

So the daemon's own idle pages are about 2.9 MB with mapped fonts. On a
distro whose fonts live on a writable mount, add 1.4 MB of heap: a
`scootui` font is mapped only on a read-only mount, so a font that can
be truncated under it is never mapped. That is the largest idle cost
left that is not the binary itself
([YAC-1185](https://linear.app/yackey-labs/issue/YAC-1185)).

### The budgets, re-ratified

The 1.6 MB binary and 3.0 MB idle Rss targets were set before the center,
icons, toasts and capsules existed. With every run-time-free cut taken,
they are out of reach:

* **Binary.** 2,688,040 B on x86_64. The v0.8.1 release's aarch64/x86_64
  ratio (0.855) puts aarch64 at about 2.30 MB; that is an estimate until
  the next release is measured. Reaching 1.6 MB would need the `z` profile
  (up to +40 % per repaint) and cuts to features.
* **Idle Rss as one figure** depends on the distro's libc and font paths,
  which are 50 to 60 % of it. The row is split so that the daemon's own
  part stays a ratchet.

The design doc's Budgets table now reads: stripped binary at most 2.4 MB
aarch64 and 2.7 MB x86_64; idle, the daemon's own pages (executable plus
anonymous, fonts mapped) at most 3.0 MB; idle Rss recorded per box with
its breakdown, not budgeted.

## fds at idle, re-run 2026-12-11

Re-run on this sandbox box (x86_64, 4 vCPU), not the hardware above, so
the rows are not directly comparable with the tables above. Only
scootnotify ran (`ORDER=scootnotify`, `IDLE_N=10`, release builds), in
the order base, fix, base, fix. Each run started with no `rustc` running
and a 1-minute load under 1.0. Even so, the first base run overlapped two
other agents' runs of this bench (its `meta.txt` lists their compositors),
and sibling builds started during the last two runs: the load at the end was
0.38 / 0.38 / 2.68 / 3.36. The fd and thread counts are per process and
unaffected; read the latency and memory rows with that in mind. Base is
`1bb28a35` (main); the fix is this branch. Raw output:
`notify-ab-2026-12-data/idle-fds-2026-12-11/`.

Between the v0.8.1 binary measured above and main, the toast subscription
and the minimap's source resolver had raised the idle count from 10 to 18
fds and from 1 to 3 threads. Each fd at idle, from `/proc/PID/fd` and
`strace -f -y` on a running daemon under `scoot --headless`:

| fd | What | Owner | Base | Fix |
|---|---|---|---|---|
| 0, 1, 2 | stdin, stdout, stderr | the process | yes | yes |
| bus | session bus connection | `scoot_dbus::conn` | yes | yes |
| lock | `scootnotify-<display>.lock`, held with `flock` | `scootui::control::Claim`: one daemon per display | yes | yes |
| listener | the control socket | `Claim` | yes | yes |
| spare | a dup of the listener | `scootui::control::Server`: freed so `msg kill` still gets in when out of fds | yes | yes |
| Wayland | the compositor connection | `Popup` | yes | yes |
| scoot | scoot IPC, `accessibility` (reduced transparency) | `scootui::frost` | yes | shared, below |
| scoot | scoot IPC, `toast`, and a dup of it | the toast thread (`scoot_ipc::Client`; the binary-size change above already dropped the dup, so 17 on main after it) | 2 | one connection carries both kinds: `scoot_events`, decoded by the same narrow wire enum |
| wake pair | socketpair, both ends | the toast thread | 2 | gone with the thread |
| resolver pairs | two socketpairs, both ends | `source::Resolver` and its thread | 4 | 0 until the first hover, then one socketpair (2) |
| timerfd | the expiry timer, disarmed | the daemon loop | 1 | 0; open only while a deadline is owed |
| **total** | | | **18 fds, 3 threads** | **9 fds, 1 thread** |

With a card up, the fix adds the expiry timerfd and the bar feed's
`inotify` watch on `$XDG_RUNTIME_DIR` (a send is owed and no bar listens:
this harness runs without one), so 11. The icon-theme reader, started by
the first card that names a theme icon, now takes one socketpair instead
of two.

**The budget is re-set from 8 to 9.** Every fd left is needed at idle.
mako's 8 has no control socket of its own; scootnotify's control socket
costs three fds (the lock, the listener and the out-of-fds spare), and
dropping the spare would trade `msg kill` under fd exhaustion for one fd.

Medians, N=30 per cell; run1 / run2 for each build:

| row | base | fix |
|---|---|---|
| idle fds | 18 / 18 | **9 / 9** |
| idle threads | 3 / 3 | **1 / 1** |
| card-showing fds | 19 / 19 | 11 / 11 |
| card-showing threads | 3 / 3 | 1 / 1 |
| idle Rss kB | 7042 / 7018 | 7008 / 6982 |
| idle Pss kB | 4936 / 5163 | 5323 / 5709 |
| card showing, Rss kB | 7298 / 7308 | 7296 / 7264 |
| start-up to name owned, ms | 12 / 10 | 11 / 12 |
| warm notify to first frame, ms | 15 / 15 | 13 / 12 |
| cold first card, ms | 19 / 18 | 18 / 20 |
| flood: replies of 10,000 | 10000 / 10000 | 10000 / 10000 |
| flood: cpu ticks, voluntary switches | 163, 10129 / 124, 10114 | 141, 10093 / 132, 10154 |
| flood: peak Rss kB | 10920 / 10908 | 10964 / 10880 |
| idle wakeups, window 1 then max over windows 2-10, fresh and closed | 1, 0 / 1, 0 | 1, 0 / 1, 0 |

Rss, latency, start-up and the flood row did not move beyond the run-to-run
spread. Pss moves with what else maps the same pages: the idle phases run
beside a compositor, and this box's sibling builds varied between runs.
The first-minute wakeup was 1 in every cell for both builds, so this change
does not touch [YAC-1182](https://linear.app/yackey-labs/issue/YAC-1182).
The toast thread it removes retried once a second only when there was no
scoot socket, which these runs never hit.

After the merge with the binary-size change above, the subscription decodes
through that change's narrow wire enum (with `accessibility` and `error`
added), not `scoot_ipc::Response`. The stripped x86_64 binary is
**2,671,656 B**, against 2,688,040 B for main at `661ad3ec`, built on the
same box: 16,384 B smaller, inside the 2.7 MB x86_64 budget.

```sh
ORDER=scootnotify IDLE_N=10 BIN_DIR=<base or fix> OUT=<dir> scripts/notify-ab-bench/bench.sh
```

## First-minute idle wakeups, re-run 2026-12-11

[YAC-1182](https://linear.app/yackey-labs/issue/YAC-1182). These runs are on
this sandbox box (x86_64, 4 vCPU, ext4 root, kernel 6.18.44), not the
virtiofs box above, so do not set them against the tables above. Only
scootnotify ran. Every bench run started with no `rustc` running and a
1-minute load under 1.0; `loads.txt` in each run directory has the load at
start and end. Raw output, the attribution scripts and their per-thread
samples, strace tails and `WAYLAND_DEBUG` lines are in
`notify-ab-2026-12-data/idle-wakeups-2026-12-11/`.

**What wakes the daemon in window 1.** Sampling every thread's
`voluntary_ctxt_switches` twice a second through window 1 finds one
change. It comes from the main thread, 60 s after the daemon started,
in both states and on both v0.8.1 and main (`3081dedb`). strace
shows a `ppoll` returning on the Wayland fd with one 8-byte event.
`WAYLAND_DEBUG` names it:

```text
-> ext_idle_notifier_v1@9.get_input_idle_notification(ext_idle_notification_v1@11, 5000, wl_seat@10)
<- ext_idle_notification_v1@11.idled, ()
```

(The trace above was taken with `pause_when_idle_secs = 5`. The bench
runs at the default, 60.) That is the input-idle notification behind
`pause_when_idle_secs`, which pauses the expiry clocks. The headless
compositor gets no input, so the seat goes idle 60 s after the daemon
asked. It fires once per transition to idle, not on a period: windows 2
and on are 0. With `pause_when_idle_secs = 0` window 1 is 0 in both
states (`attribution/*-nopause-*`).

**Why the ratchet box saw 2 to 11.** The `idled` turn laid out the stack,
which was empty, and the layout `statx`ed the zone file (`/etc/localtime`)
to see whether it had changed. On ext4 a `statx` never sleeps. On the
ratchet box's virtiofs root it does, as in the
[flood-wakeups follow-up](#follow-up-2026-12-11-flood-wakeups-yac-1181).
The YAC-1181 trick shows it here: `TZ` points at the zone file through a
bindfs FUSE mount with `attr_timeout=0,entry_timeout=0`. With that, the
same single turn costs 4 switches on both v0.8.1 and main. The ratchet's
spread between states (2 fresh, 8 and 11 closed) was not reproduced. The
strace of the `idled` turn holds the same calls in both states, a single
`statx` among them, so the spread is how many FUSE round trips that
`statx` took on that box. Raising the CPU load during start-up
(6 spinning shells on 4 vCPUs) did not change window 1 here.

**The fix.** A layout with no cards no longer checks the zone file:
nothing on an empty stack writes a time. A zone change made while no card
was up reaches the next card's header. The `idled` turn now makes no
filesystem call (`attribution/closed-strace-fix-fuse-strace-tail.txt`).

**Why one switch stays.** The `idled` event is how the daemon learns the
user has gone. Arming the notification only while a card's clock runs
would remove it at idle, but Smithay (at the pinned rev) starts the
timeout when the notification is created. A card that arrives while the
user is already away would then run its clock for up to
`pause_when_idle_secs` and could expire unseen. mako reads 0 because it
has no idle pause. So the budget row stays "0 in 60 s" for steady state,
and window 1 after start-up is 1 by design (0 with
`pause_when_idle_secs = 0`).

`bench.sh` with `ORDER=scootnotify IDLE_N=5 FLOOD=0`, release builds, in the
order base, fix, FUSE base, FUSE fix, base, fix. Base is main at
`3081dedb`. Medians, N=30 per cell:

| row | base 1 / 2 | fix 1 / 2 | FUSE base | FUSE fix |
|---|---|---|---|---|
| idle wakeups, window 1, fresh and closed | 1, 1 / 1, 1 | 1, 1 / 1, 1 | **4, 4** | **1, 1** |
| idle wakeups, max over windows 2-5 | 0 / 0 | 0 / 0 | 0 | 0 |
| cpu ticks over 5 idle windows | 0 / 0 | 0 / 0 | 0 | 0 |
| idle fds / threads | 9 / 1 | 9 / 1 | 9 / 1 | 9 / 1 |
| card-showing fds | 11 / 11 | 11 / 11 | 11 | 11 |
| cold idle Rss kB | 6756 / 6764 | 6738 / 6734 | 6758 | 6734 |
| cold idle Pss kB | 5521 / 5515 | 5505 / 5493 | 5515 | 5514 |
| start-up to name owned, ms | 12 / 10 | 12 / 12 | 12 | 11 |
| warm notify to first frame, ms | 20 / 15 | 20 / 18 | 19 | 18 |
| cold first card, ms | 16 / 13 | 17 / 16 | 16 | 14 |

Memory, fds, threads, start-up and latency do not move beyond
run-to-run spread. The stripped binary is the same size, 2,671,656 B.
The flood row was not re-run: a layout with cards still checks the zone,
as before. The v0.8.1 scoot and scootnotify pair, built from the tag and
run on the same harness, also gives 1 in window 1 for both states
(`bench-v081-pair/`, between two runs of main).

```sh
ORDER=scootnotify IDLE_N=5 FLOOD=0 BIN_DIR=<base or fix> OUT=<dir> scripts/notify-ab-bench/bench.sh
# FUSE rows: the same, with TZ=<bindfs mount of the zone directory>/UTC
```

## Follow-up, 2026-12-14: no font at idle ([YAC-1185](https://linear.app/yackey-labs/issue/YAC-1185))

Re-run on the same kind of sandbox box as the 2026-12-11 follow-ups
(x86_64, 4 vCPU, ext4 root, shared with other builds; 1-minute load 4 to
12 during the runs). Base is `origin/main` at `f22f438c`; the change is
this branch. Both scootnotify binaries are stripped release builds and
both run under the same release `scoot`. Raw data, the scripts and the
smaps dumps are in `notify-ab-2026-12-data/font-idle/`.

**What changed.** The card stack now loads its text for the first card
of a burst and drops it when the emptied stack hides, as the center
already does when it closes. Start-up still loads the font once, to check
it, then drops it. The binary installs `scootbg_mem::CompactLargeAlloc`,
so the dropped font blocks go back to the kernel. `scootbg_mem::file`
maps each font file once, so loading again does not leave another
mapping behind.

**Fonts read** (a writable `/usr/share`, as on Fedora, Arch and Debian;
`run-read.sh`, DejaVu Sans with Bold beside it, three interleaved rounds,
run 1, `read-summary-run1.txt`, kB):

| row | base | change |
|---|---|---|
| idle at start: Rss / Pss / Anonymous | 6,572-6,668 / 4,207-4,366 / 1,800-1,808 | 5,176-5,212 / 2,929-3,055 / 360-364 |
| idle after one card shown and closed: Rss / Pss / Anonymous | 6,780-6,808 / 4,266-4,492 / 1,844-1,848 | 5,508-5,560 / 3,054-3,264 / 440-444 |

Idle Rss drops by 1.2 to 1.5 MB and idle Pss by 1.0 to 1.4 MB, at start
and after cards. That is the two font files (748 + 696 kB) and their
glyph cache.

**The allocator is needed.** The same change built with glibc's allocator
holds 360 kB of anonymous memory at start, but **1,876 kB** after one
card, slightly worse than base (`allocator-ab-read-summary.txt`). Freeing
the first font raises glibc's mmap threshold, so the next font read lands
in the heap, and freeing it later does not trim the heap. `LargeAlloc`
gives each block of 128 KiB or more its own mapping, so it fixes this.
Installed as is, though, it is inlined at every allocation and drop site
under fat LTO and grows the stripped binary by 86 KB. `CompactLargeAlloc`
forwards to it from out-of-line methods instead:

| stripped x86_64 binary | bytes |
|---|---|
| base | 2,679,848 |
| change, glibc allocator | 2,683,976 |
| change, `LargeAlloc` | 2,769,992 |
| change, `CompactLargeAlloc` (shipped), round 1 | 2,708,552 |
| the same, round 2 (font resolved once, `origin/main` merged) | 2,720,840 |

In round 2 of review (the font resolved once, `origin/main` merged,
`39e888ae`) the shipped binary is **2,720,840 B**; the reviewer's build of
round 1 was 2,704,456 B. That is over the 2.7 MB x86_64 row and about
29 KB under the proposed 2.75 MB. Against base that is +29 KB in round 1
and +41 KB in round 2, which also carries what `origin/main` gained since
`f22f438c`, so it is not all this change. The trade is that much executable
(file pages, mostly resident) for -1.3 MB of heap on every distro whose
fonts are writable.

**The budget rows keep their ratified targets.** The design doc's
Budgets table marks idle Pss (≤ 1.6 MB), the x86_64 binary (≤ 2.7 MB)
and own pages (≤ 3.0 MB) as missed by this change, with the measured
values, and carries 3.7 MB Pss and 2.75 MB x86_64 as proposals awaiting
the user's decision. About 2.1 to 2.6 MB of the Pss is the executable,
which no other process maps, so the 1.6 MB target would need a binary
half the size. What the measurements below say about each row:

- **Binary:** over 2.7 MB; under the proposed 2.75 MB with about 29 KB
  of headroom.
- **Idle Pss:** over 1.6 MB everywhere. The proposed 3.7 MB is met in
  run 1 with little margin (3.4 to 3.7 MB mapped) and in the reviewer's
  interleaved runs (at most 3,688 kB). **Not met in run 2** with mapped fonts after cards (4,290 to 4,424 kB). Pss moves with
  how many other processes share libc and the loader at that moment: base
  moved up by the same 0.5 to 0.7 MB between the runs. So the row only
  means something compared on one box, side by side with base.
- **Own pages (executable + anonymous, fonts mapped) ≤ 3.0 MB:** crossed
  after cards, level or better at start. In the reviewer's interleaved
  runs (below) the change reads 2,772 to 2,868 kB at start against base's
  2,908 to 2,916, and 2,980 to 3,064 after five bursts against 2,928 to
  2,980. Runs 1 and 2 (2,852 to 3,064 against 2,672 to 2,852) were not
  interleaved per sample and are superseded on the cause. With fonts read
  the change is well under it (2,924 to 3,060 kB, base 4,340 to 4,416
  after cards).

**Where the after-cards gap comes from** (the reviewer's interleaved A/B:
base `1e00f4ce` against the round-2 head, both under one release `scoot`,
3 rounds of {0, 1, 5 bursts} x {mapped, read}, each base sample next to
its head sample; `review-interleaved/`, with `mem-ab.sh`, `mem-ab.log`,
`smapsum.py` and its output for every dump in `smapsum-all.txt`, kB):

| fonts mapped | executable text (r-xp) | stack | heap | own pages | Pss |
|---|---|---|---|---|---|
| base, at start | 2,108-2,120 | 148-156 | 48 | 2,908-2,916 | 3,419-3,500 |
| change, at start | 2,088 | 132-136 | 48 | 2,772-2,868 | 3,256-3,426 |
| base, after 1 burst | 2,056-2,120 | 152-156 | 96 | 2,900-2,968 | 3,553-3,567 |
| change, after 1 burst | 2,148-2,152 | 180-188 | 96 | 3,016-3,028 | 3,564-3,649 |
| base, after 5 bursts | 2,116-2,120 | 148-152 | 112 | 2,928-2,980 | 3,472-3,588 |
| change, after 5 bursts | 2,152 | 180-188 | 124-128 | 2,980-3,064 | 3,617-3,688 |

At start the change is lower: less executable text and stack resident.
After cards it is higher, in three roughly equal parts: executable text
(+32 to 36 kB: the per-burst load and drop path touches code that base
runs only at start), stack (+32 to 40 kB: the font now loads from deep
inside `refresh`, so the stack's high-water mark is deeper) and heap (+12
to 16 kB). It is not the allocator's own anonymous blocks (48 kB in
both), not the font mappings (2 in both, same resident pages) and not
the resolved-path cache (two short paths). Net with mapped fonts, each
head sample against its base neighbour: at start Pss -3 to -175 kB and
own pages -40 to -144 kB; after cards Pss +11 to +216 kB (median +68)
and own pages +4 to +136 kB.

With fonts read the change saves what it was for: Pss at start 4,410 to
4,442 against 2,956 to 2,985, after cards 4,390 to 4,508 against 2,996
to 3,176, and anonymous memory 1,800 to 1,864 against 340 to 472. One
base sample (`read base c0 r2`: Pss 2,457, anonymous 296) was taken
before that daemon had loaded its font and is left out of these ranges.

**Fonts mapped** (a root-owned `0444` copy on a read-only bind mount, as
in the Nix store; `run-mapped.sh` in a private mount namespace, kB). Run 1
is two rounds (`mapped-summary-run1.txt`); run 2 is two rounds on the
round-2 head (`mapped-summary-run2.txt`):

| row | base run 1 | change run 1 | base run 2 | change run 2 |
|---|---|---|---|---|
| idle at start: Rss / Pss | 5,616-5,704 / 3,209-3,470 | 5,640-5,704 / 3,400-3,476 | 5,592-5,644 / 3,930-3,986 | 5,560-5,576 / 4,026-4,028 |
| after 1 burst: Rss / Pss | 5,832-5,884 / 3,400-3,594 | 6,044-6,072 / 3,592-3,658 | 5,784-5,860 / 4,090-4,167 | 5,984-6,000 / 4,290-4,320 |
| after 5 bursts: Rss / Pss | 5,852-5,876 / 3,333-3,399 | 6,048-6,132 / 3,535-3,576 | 5,788-5,800 / 3,868-4,100 | 6,000-6,092 / 3,829-4,424 |
| font file mappings after 5 bursts | 2 | 2 | 2 | 2 |

With mapped fonts the change has nothing to save: mapped glyph pages are
page cache in both. At start the two are level within noise. After cards
the change reads 0.1 to 0.3 MB higher; see "Where the after-cards gap
comes from" above for its parts. The mapping count stays at 2 through
five bursts, so loading again reuses the mappings.

**Fonts read, run 2** (`read-summary-run2.txt`, three rounds on the
round-2 head, kB; `smaps/read-*` are from this run):

| row | base | change |
|---|---|---|
| idle at start: Rss / Pss / Anonymous | 6,508-6,648 / 4,848-5,008 / 1,800-1,808 | 5,076-5,124 / 3,525-3,556 / 344-352 |
| idle after one card: Rss / Pss / Anonymous | 6,744-6,772 / 5,076-5,093 / 1,844-1,848 | 5,492-5,588 / 3,794-3,897 / 436-444 |

The saving holds (-1.4 MB Rss, -1.2 to -1.3 MB Pss); both columns sit
higher than in run 1, as with mapped fonts.

**The first card after idle** (`fontload_timing.rs`, in-process, release,
under `CompactLargeAlloc` as the daemon ships, 200 rounds, load 2.0,
108 font files under `/usr/share/fonts`, microseconds, median and p95;
`first-card-timing.txt`):

| step | fonts read | fonts mapped |
|---|---|---|
| load the text from the files resolved at start (each burst) | 420, 557 | 13, 30 |
| layout and paint one card, cold glyph cache | 217, 304 | 159, 227 |
| the same, warm | 132, 183 | 126, 172 |
| look the family up in the font directories (start and look change only) | 587, 739 | not run |

So a card that appears when none is showing costs about **0.5 ms** more
with read fonts (p95 about 0.7 ms) and about 0.05 ms more with mapped
ones. A card that joins a showing stack costs what it did. The first
version of this table (`first-card-timing-run1-glibc-allocator.txt`,
190 µs to load) was wrong: its harness installed no allocator, so it timed
glibc's, which keeps the freed blocks for reuse; the shipped allocator
maps and unmaps each one. The reviewer measured 461 to 614 µs under
`CompactLargeAlloc`, in line with the 420 to 557 here. The warm row
includes a scratch pixel buffer the daemon does not allocate (it paints
into its shm buffers), so compare the cold row against it, not the
budget.

Round 1 also walked the font directories for the look's family on every
burst, as `build_text` does: 636 to 650 µs on the reviewer's box and 3.5
to 3.9 ms on a tree of 10,000 font files. The stack now keeps the files
it resolved (`scootui::font::Resolved`) and walks again only at start and
when the look's font changes; the test
`the_looks_family_is_looked_for_once_across_bursts` pins that. A look
change walks at the reload itself, even with no card showing, and keeps
only the resolved paths: in round 2 an idle stack left the walk to the
next card's `Notify`, which the reviewer measured at 4.0 ms median and
8.1 ms p95 on a 10,000-file tree, over the 3 ms budget. Base also paid
it at the reload. Pinned by
`a_new_font_is_looked_for_at_the_reload_even_with_no_card_showing`. The
toast surface and the center still build their text through
`build_text` each time they open, as before this change.

The added cost is well inside the 3 ms `Notify`-to-commit budget. Text
renders the same: the unit test
`the_first_card_after_idle_loads_the_text_and_draws_the_same_pixels`
compares the layout and every pixel of a card drawn with a reloaded text
against the original.

Not measured here: the end-to-end `bench.sh` latency rows. Their
resolution is the harness floor (13 to 21 ms on this box), far coarser
than the 0.5 ms above.
