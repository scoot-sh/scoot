---
title: "The resource ratchet: every milestone measured against the last one and the competitors"
status: "open"
area: "scootbar"
priority: "high"
blocked: null
milestone: "ongoing"
---

# The resource ratchet

Filed 2026-09-29; reframed the same day from a single release gate to a
ratchet, so the bar can ship in small steps. Serves the project's "low memory
and CPU is the name of the game". Modeled on scootbg's
[`lightest.md`](../../scootbg/backlog/lightest.md), but applied at every
milestone, not once at the end.

## The rule

A milestone is not done until its numbers are published and:

1. **No row regresses** beyond the noise margin against the previous
   milestone's published numbers, except where the new module adds a row that
   did not exist (then that row is measured against the competitors' equivalent).
2. **At the milestone's own scope, no competitor beats scootbar** beyond the margin
   on any row that applies to both. Clock and workspaces are compared with
   yambar and waybar showing exactly those modules; battery is compared when
   the battery module lands, and so on. A loss is a finding to fix, or a
   waiver the user writes down with the class it covers, as scootbg's was.
3. **The size of the codebase and its dependency count are rows too**: lightweight
   bars have died of maintainer burnout (yambar's own README says it is no longer
   developed), so keeping the bar small enough for one person is a measured
   property, not a hope.

## Rows

From [baselines-and-spikes](resolved/baselines-and-spikes-done.md), on the same machine and
outputs: idle RSS and PSS, idle wakeups per minute (target for the first
milestones: **two** with a clock placed, the clock's timer plus the compositor's
`wl_buffer.release` for each frame it draws, and **zero** with no module placed;
ratified, see [Decisions](#decisions)), CPU over a fixed window while switching
workspaces, peak memory, stripped binary size, installed closure size
([nix-package](resolved/nix-package-done.md) keeps fonts out of it), startup to first frame,
plus lines of code and direct dependency count.

Also **a multi-day soak**: RSS and fd count sampled over days with the bar
running through suspend/resume, DPMS wake and hotplug, since the bugs people
report in other bars are growth and CPU loops, not one-frame costs
([robustness-and-limits](robustness-and-limits.md)). Neither number is found
anywhere public for the competitors (no measured RSS or wakeup benchmarks turned
up in research), so the published comparison is itself a contribution.

Published in `docs/scootbar/README.md` with the method, by
`scripts/scootbar-bench` (reusing `scripts/scootbg-bench`'s runner), with each
milestone's table kept, not overwritten.

## Appearance looks (flush against floating)

[appearance](resolved/appearance-done.md) was done when the flush and floating
looks had measured costs published here. `scripts/scootbar-appearance-hw-test.sh`
measures them (four looks: flush-opaque, rounded-opaque,
rounded-translucent, floating), on real `--tty` hardware for the numbers that
count; [testing.md](../../../dev/research/scootbar-testing.md#the-appearance-hardware-test) has the method.

Measured 2026-09-30 on the Asahi M2 (NixOS aarch64, 8 CPUs), `--tty` on VT 2,
DejaVu Sans as the clock's font (`SCOOTBAR_HW_FONT`), release builds of scoot
and scootbar made on the box from `main` at `ee8948f` (the run's `environment.txt`
records the script's tree, `653e370`, not the binaries'; the script's only
change from `ee8948f` is the font option). One run, 14 PASS, 0 FAIL. **Two outputs
were live**, the panel (eDP-1, 2560x1600) and an external monitor (DP-1,
1920x1080), both at scale 1, and the default `outputs = "all"` put a bar on
each: RSS and the redraw costs below are for **two bars**, so they are not
comparable as they stand with the one-output clock-scope numbers above (rerun
with `outputs = ["eDP-1"]` for that). Idle is 20 s after settling; a redraw is
one of 300 whole-bar redraws (`scootbar msg reload`); the cursor number is
scoot's CPU per pointer move over the bar in an 8 s paced sweep.

| Look | scootbar RSS kB | idle wakeups / 20 s | idle jiffies | whole-bar redraw: scootbar / scoot ms | cursor move over the bar: scoot ms |
| --- | --- | --- | --- | --- | --- |
| flush-opaque | 3872 | 0 | 0 | 0.20 / 0.10 | 0.86 |
| rounded-opaque | 3920 | 0 | 0 | 0.23 / 0.13 | 0.81 |
| rounded-translucent | 4496 | 2 | 0 | 0.23 / 0.13 | 0.86 |
| floating | 3936 | 0 | 0 | 0.23 / 0.13 | 0.81 |

How to read it. Jiffies are 10 ms, so one jiffy over 300 redraws is 0.033 ms:
the +0.03 ms of every rounded or floating look against flush is **one jiffy,
not a measured cost**, and the cursor rows differ by less than the script's
own rule (trust a difference only past a jiffy per hundred moves). What the
run does show: a rounded, translucent or floating bar costs no more than a
flush one that this method can resolve, and all four idle at 0 jiffies. The
raw files (`summary.tsv`, `pixels.tsv`, `environment.txt`, screenshots,
protocol traces) are not committed.

**One bar, twice** (same box, same day, release builds of the tree at `f619928` (`main` at
`ec12fa7` plus the script's outputs option), `SCOOTBAR_HW_OUTPUTS=eDP-1` so the DP-1 monitor stayed live
but carried no bar; one `damage_buffer` request per run confirms one bar). These
are the numbers to compare with the one-output clock-scope baselines, and two
runs give the run-to-run noise:

| Look | scootbar RSS kB (A / B) | idle wakeups / 20 s (A / B) | idle jiffies | whole-bar redraw: scootbar / scoot ms (A; B) | cursor move: scoot ms (A / B) |
| --- | --- | --- | --- | --- | --- |
| flush-opaque | 3632 / 3936 | 0 / 0 | 0 / 0 | 0.17 / 0.07; 0.20 / 0.13 | 0.86 / 0.78 |
| rounded-opaque | 3680 / 3696 | 0 / 0 | 0 / 0 | 0.17 / 0.07; 0.17 / 0.10 | 0.84 / 0.81 |
| rounded-translucent | 3696 / 3680 | 0 / 0 | 0 / 0 | 0.17 / 0.10; 0.20 / 0.07 | 0.81 / 0.81 |
| floating | 3680 / 4016 | 0 / 2 | 0 / 0 | 0.17 / 0.10; 0.17 / 0.07 | 0.81 / 0.81 |

All eight look-windows idle at 0 jiffies. The run-to-run RSS swing on one look
is about 300 kB (flush 3632 against 3936, floating 3680 against 4016), so RSS
differences under roughly that are noise. The translucent look's RSS was 560 to
624 kB above the others in the two-bar run; in both one-bar runs it is level
with them, so that gap did not reproduce and is not a finding. The occasional
two context switches in a window (2 of 12 windows, against about 4 expected if a
minute tick lands in a 20 s window a third of the time) are consistent with the
clock's tick; no trace was taken to show it, and two switches per tick is assumed.

The rule applies as ever: none of these rows may regress the clock-scope
numbers above, and a look that costs real CPU or memory is off by default
(they all are: the default look is flush, square and opaque).

## M4 follow-ups: hover, state colors, dots, disc (measured 2026-10-02)

The [appearance follow-ups](resolved/appearance-followups-done.md) draw nothing the
existing looks do not: the `hover` token and the workspaces state colors
(`active-color`, `inactive-color`) recolor the same fills, and dots and
the grown disc are small maximally-rounded fills of the kind the pill
costs above. Micro-measured in release on the dev VM (x86_64, seven-segment
test font at a 50-pixel em, so the discs are ~50 device pixels — several
times real size): a dots redraw costs about 6 us per dot (25/49/100 us for
4/8/16 workspaces, linear, one fill each, no allocation), and a grown disc
about 8.5 us against 5 us for the plain pill it replaces, once per
workspace change. None of the four adds a file descriptor, a timer or a
wakeup — the contract test holds every module to the loop's source budget,
and these add no sources — so idle RSS, wakeups and jiffies are unchanged
by construction. No full hardware run: there is no new row for the bench
to regress, only recolored and bounded fills.

## M5 network: module-level cost (measured 2026-10-02, full bench pending)

The [network module](resolved/network-module-done.md) adds two netlink
sockets to the poll set, a `timerfd` only while a WiFi network is shown (10 s
signal re-read), a pidfd only while its picker runs, and a 5 s one-shot
retry timer only after a resync — no polling anywhere. The contract test
holds every module to the loop's source budget (5 sources at most here, of
63). Idle wakeups, live through the module harness: 1 in 20 quiet seconds
on ethernet (dev VM, aarch64), 2 in 20 quiet seconds on WiFi (Asahi M2, three
runs: exactly the timer's two ticks; one earlier run caught a background
scan completing, a real event). A scan-heavy window adds real-event wakes
against the same bound (the live test allows 4). Memory is fixed shapes: two
64 KiB read buffers, a 32-entry scan array, outboxes of a few hundred bytes
of dump requests, SSIDs sanitized once at parse time into ≤32-byte strings.
No new dependencies (the Cargo feature adds none); the release binary is
1,643,240 bytes on aarch64 and links only libc, libm and libgcc_s. No full
`scripts/scootbar-bench` run (idle RSS/PSS/jiffies/size rows): it needs the
bench runner under a compositor, which this lane did not have — the rows
above are the module's published cost until that run happens.

## M5 brightness: module-level cost (measured 2026-10-02, full bench pending)

The [brightness module](resolved/brightness-module-done.md) adds one netlink uevent
socket to the poll set, and nothing else: no timer exists anywhere in it
(re-reads happen on a backlight uevent, or synchronously inside the
`invoke` that wrote), so there is no periodic wakeup by construction. The
contract test holds every module to the loop's source budget (1 source
here, of 63), and the module's own test pins that count. Idle wakeups,
live through the module harness: 0 in quiet seconds on any machine (no
event, no wake; a driver that chatters uevents is drained into one
re-read per turn, as the storm test pins). Memory is fixed shapes: two
small stack buffers per file read, one 8 KiB drain buffer per turn, the
device name kept once. No new dependencies (the Cargo feature adds none);
the release binary is 1,708,768 bytes on aarch64 (the dev VM), +65,528
against the network module's 1,643,240 on the same box and profile, and
links only libc, libm and libgcc_s. The level itself is cross-checked two
ways on the Asahi M2: the bar's rounding (107 of 509 shows 21%) agrees
with `brightnessctl`'s independent 21%, and the module's tests pass there
against the real backlight. No full `scripts/scootbar-bench` run (idle
RSS/PSS/jiffies/size rows): it needs the bench runner under a
compositor, which this lane did not have — the rows above are the
module's published cost until that run happens.

## M6 tray and the D-Bus client: module-level cost (measured 2026-10-02)

The [tray](resolved/tray-done.md) is the [shared D-Bus client's](resolved/dbus-client-done.md)
first consumer, so this is the cost of both. By construction: the bus
socket is one source in the poll set (with `OUT` only while a write waits
or staged messages wait their turn), or one inotify watch on the socket's
directory while there is no bus; a one-shot timer exists only while an
item waits out the 50 ms floor between reads of it, or (30 s) after the
bus kept dropping the bar, and not otherwise; no thread, no polling. No
new dependency (`Cargo.lock` is unchanged). The contract test holds the
module to the loop's source budget (2 sources at most, of 63).

**Method.** Release builds (`lto = "fat"`, stripped) of `origin/main`
(`a60852c2e`) and of the branch at code commit `6a2662cd7` (`crates/` tree
`7bc1a04525c8`), each `git archive`d to the dev VM (aarch64, 6 CPUs, rustc
1.97.1) and built with its own target dir; a headless `scoot` (an existing
release build, used read-only), a private `dbus-daemon` 1.16.2, and the
items real D-Bus peers: Python scripts on `jeepney`, an independent
marshaller, each owning an item name, registering, and answering `GetAll`
with a pixmap. One bar per run, sampled from `/proc/PID` after 14 s of
settling and again 60 s later (`VmRSS`, `Pss`, voluntary context switches,
fds), **one run per row**, on a VM with load about 0 to 1 from other work.
Wakeup counts are per process and exact for the window; the RSS and PSS
differences under about 130 kB are not resolved by one run (two rounds of
this table, a different commit apart, disagreed by that much on the
unplaced rows). The scripts and raw logs are in
[`bench/m6-tray-vm`](../../../dev/benches/scootbar/m6-tray-vm/README.md).

| Row | RSS kB | PSS kB | wakeups in 60 s | fds |
|---|---|---|---|---|
| `main`, no module placed | 3636 | 2083 | 0 | 7 |
| branch, tray built, no module placed | 3764 | 2211 | 0 | 7 |
| `main`, clock | 4056 | 2293 | 2 | 8 |
| branch, tray feature off, clock | 4044 | 2292 | 2 | 8 |
| branch, tray built and not placed, clock | 4172 | 2420 | 2 | 8 |
| branch, tray alone, **no bus** | 4028 | 2292 | **0** | 8 |
| branch, tray alone, bus, no items | 4028 | 2291 | **0** | 8 |
| branch, tray alone, bus, 1 item | 4224 | 2484 | **0** | 8 |
| branch, tray alone, bus, 8 items | 4256 | 2507 | **0** | 8 |
| branch, tray and clock, bus, 1 item | 4264 | 2433 | 2 (the clock's) | 9 |

How to read it. **Zero wakeups**, tray alone, with no bus, a bus and no
items, and a bus with one and with eight items on it: nothing in the
tray's idle state wakes the bar, and the only wakeups in the rows with a
clock are the clock's two a minute (its tick and the compositor's buffer
release). One thread throughout. Against the same layout without the tray
placed, the first item costs about 90 kB RSS (4172 to 4264, with the
clock) or about 200 kB (4028 to 4224, tray alone), and each of seven more
about 5 kB (the 8-item row is 32 kB over the 1-item row); those deltas are
at or under what one run resolves, so read them as "tens to a couple of
hundred kB", not as a model. With the tray built but not placed, RSS was
about 125 kB over `main` in this round (3636 to 3764, 4056 to 4172) and
level with it in the first round: the larger binary's pages, or noise.

**Binary** (aarch64, stripped), measured on the three builds with `size`
and `readelf` because the file size alone is quantized to 64 KiB steps:

| Build | file bytes | `.text` | `.text`+`.rodata`+`.eh_frame*`+`.gcc_except_table`+`.data*` |
|---|---|---|---|
| `main` `a60852c2e` | 1,774,304 | 1,360,520 | 1,680,819 |
| branch, `--features` default minus `tray` | 1,839,840 (+65,536) | 1,363,400 (+2,880) | 1,684,131 (+3,312) |
| branch, default (tray on) | 1,905,376 (+131,072) | 1,457,416 (+96,896) | 1,793,315 (+112,496) |

So the **feature off is not free and not byte-identical to `main`**: it
costs about 3.3 KB of loaded sections (edits outside the tray module that
a tray-off build still carries: `render.rs`'s span for an icon-only
module, the resampling filter moved out of `image.rs` into the shared
`sample.rs`, the help and config text; not bisected further), which
crosses a 64 KiB boundary on disk, so the file is 65,536 B larger. The **tray on
costs about 94 KB of `.text`, 109 KB of loaded sections over the feature
off** (112 KB, +6.7%, over `main`), which the file size shows as another
65,536. `ldd` still shows only libc, libm and libgcc_s, and `Cargo.lock`
is byte-identical to `main`'s. The feature is in `default`, the way every
module is, which the maintainer decided knowing the above; the smallest
build (`--no-default-features`) has none of it, and that is where the row
is bought back.

**Which rows of the rules regress.** Rule 1 (no row regresses against the
previous milestone beyond noise, except a row the new module adds): the
stripped binary size row regresses by 131,072 B on disk (+7.4%, 112,496 B
or +6.7% of loaded sections), and tray built but unplaced regresses idle
RSS by about 125 kB in one of two rounds (within what a single run
resolves). Idle wakeups, jiffies, fds and threads do not regress in any
row, with the tray placed or not. The binary row is the same shape as
every module before it (brightness was +65,528 B over the network build);
the rule's own exception covers only a row the module adds,
so this is a regression for the maintainer to waive or not, as the M3 gate
entry below was.

**Maintainer's ruling (2026-10-02, given in chat): the stripped-binary size
regression is waived.** It covers the tray's +131,072 B on disk (+112,496 B of
loaded sections) in the default build, and only that row. Nothing else is
waived: no other row regresses beyond what one run resolves, and the
unplaced-tray idle RSS reading stays a one-run observation, not an accepted
cost. `tray` stays in the default features by the same decision.

**Maintainer's ruling (2026-10-03, given in chat): the tooltips binary-size
row is waived.** It covers `.text` +13,440 B (+0.9%) and `.rodata` +320 B in
the default build (the file's on-disk size is unchanged at 1,905,376 B, padded
in 64 KiB steps), and only that row. Nothing else is waived. The independent
review judged the row within rule 1's noise margin, so no waiver was strictly
needed; the ruling is given regardless. Numbers:
[tooltips-done](resolved/tooltips-done.md#evidence).

**Maintainer's ruling (2026-10-07, given in chat: "Waive the size thing."): the
tray themed-icon-names binary-size row is waived.** It covers the PNG decoder
the default `tray` feature now links to draw items that send only `IconName`
(release file +131,072 B, `.text` +65,760 B, `.rodata` +24,568 B against `main`
at `ae10e90bc`, same toolchain), and only that row. Nothing else is waived: idle
wakeups, fds and threads do not move, and the idle RSS reading (+about 150 kB
over base, inside the run-to-run noise) stays a measurement, not an accepted
cost. The gated alternative (themed icons behind `icon-image`, default build
+2,272 B `.text`) was measured and not chosen. Numbers:
[tray-icon-themes-done](resolved/tray-icon-themes-done.md).

**Maintainer's ruling (2026-10-08, given in chat: "Size trio is approved"):
the binary-size rows of three scootbar changes are waived**, and only those
rows: #515 (coalesce a runaway tray item's redraws, release file +1,280 B),
#520 (per-output font size, +1,344 B) and #523 (session buses on abstract
sockets, +1,760 B). Each was within the run-to-run size noise but over the
strict zero-growth reading, so the ruling is recorded here rather than assumed.
Nothing else is waived: idle wakeups, fds, threads and RSS were measured in each
PR and stay measurements. This is a one-time ruling for these three, not a
standing noise margin; the margin question remains open.

**A runaway item.** One item re-announcing its icon as fast as the bar
re-reads it, for 20 s (`flood.sh` in the PR): the bar read it 434 times
(the 50 ms floor), used 0.14 CPU-seconds (0.7% of a core), made about 68
wakeups a second, and its RSS did not move. Without the floor (the first
version of the module) the same item was read 20,354 times in 20 s and cost
1.93 CPU-seconds (9.7% of a core) and 1,850 wakeups a second, which is what
put the floor in. Many such items are bounded by the 32-item cap. A flood
of 60,000 signals from a peer that is not an item costs the connection
nothing (a real-daemon test), at the price of the bar working through them.

**Against Waybar** (rule 2), the same harness, nixpkgs' Waybar 0.15.0 with
only a `tray` module and the same item on the same private bus, measured
in the first round (not repeated; nothing about it depends on this
commit): RSS 49,528 kB, PSS 42,607 kB, 7 to 8 threads, 14 fds, against
scootbar's 4.0 to 4.2 MB, 2.3 to 2.5 MB, 1 thread and 8 fds with the tray
alone and one item. Its main thread made no context switch in the 60 s
either (23 and 23; the other threads' counters are not comparable, one
thread exited in the window). scootbar is about a twelfth of Waybar's RSS,
and nothing is behind it on a row both have. Yambar's tray is not measured
(no build of it on the box).

**Not measured**, and the rows above do not claim them: the Asahi M2 and
real hardware (this lane had the dev VM only; nothing here depends on a
GPU or a display); the full `scripts/scootbar-bench` rows (startup,
switching CPU), which need the bench runner under a compositor; the soak
(suspend and resume, DPMS, days of uptime) for growth; a real Qt, GTK or
Electron app as the item; yambar. Rule 2 for the tray is therefore passed
against Waybar and **open against yambar**.

## M6 media: module-level cost (measured 2026-10-03)

The [media module](resolved/media-module-done.md) is the second consumer of
the [D-Bus client](resolved/dbus-client-done.md), on its own connection. By
construction: the bus socket is one source in the poll set (with `OUT` only
while a write or staged messages wait), or one inotify watch on the socket's
directory while there is no bus; a one-shot timer exists only while a player
waits out the 50 ms floor between reads of it, while a change of title
waits out the 100 ms between draws, or (30 s) after the bus kept dropping
the bar; no thread, no polling. The bus filters what reaches the
bar: `NameOwnerChanged` of the `org.mpris.MediaPlayer2` namespace and
`PropertiesChanged` of the Player interface on the one MPRIS object, so
unrelated apps and a player's `Seeked` never wake it (a test against a real
`dbus-daemon` sends both, and was checked to fail when the namespace filter
is removed). No new dependency (`Cargo.lock` is unchanged). The contract
test holds the module to the loop's source budget (3 sources at most while
live: the bus and the two timers, of 63).

**Method.** Release builds (`lto = "fat"`, stripped) of `main` at `c2fa2df02`
(the tooltips PR merged: its own waived `.text` is in this baseline), of the
branch at code commit `4d2207598` (`crates/` tree
`c5a935bdbccedcf7eed359182362b998bbb38aa1`; the commits after it change tests
only) with the default features, and of the same with the default features
minus `media`, each built on the dev VM (aarch64, 6 CPUs, rustc 1.97.1) with
its own target dir; a headless `scoot` (an existing release build, used
read-only), a private `dbus-daemon` 1.16.2, and the players real D-Bus peers:
Python on `jeepney`, an independent marshaller (`player.py`), and a real mpv
0.41.0 with its own MPRIS script. One bar per run, sampled from `/proc/PID`
after 14 s of settling and again 60 s later (`VmRSS`, `Pss`, voluntary context
switches, fds), **one run per row**, on a VM another agent was building and
testing on (load 3 to 7 in the windows). Wakeup counts are per process and
exact for the window; the RSS and PSS differences under about 130 kB are not
resolved by one run (PSS also moves with what else maps the binary: the
media-built row below reads 2323 and 1464 kB in two reruns of the same
binary, `logs/measure-rerun-row2.txt`). The scripts and raw logs are in
[`bench/m6-media-vm`](../../../dev/benches/scootbar/m6-media-vm/README.md).

| Row | RSS kB | PSS kB | wakeups in 60 s | fds |
|---|---|---|---|---|
| `main`, no module placed | 3816 | 2258 | 0 | 7 |
| branch, media built, no module placed | 3888 | 2323 | 0 | 7 |
| branch, media feature off, no module placed | 3828 | 2263 | 0 | 7 |
| `main`, clock | 4236 | 2476 | 2 | 8 |
| branch, media feature off, clock | 4248 | 2473 | 2 | 8 |
| branch, media built and not placed, clock | 4312 | 2533 | 2 | 8 |
| media alone, **no bus** | 4148 | 2403 | **0** | 8 |
| media alone, bus, **no player** | 4156 | 2401 | **0** | 8 |
| media alone, bus, one paused player | 4392 | 2548 | **0** | 8 |
| media alone, bus, one playing player | 4388 | 2549 | **0** | 8 |
| media alone, bus, eight playing players | 4392 | 2546 | **0** | 8 |
| media alone, bus, one real mpv playing a file | 4372 | 2545 | **0** | 8 |
| media alone, bus, mpv playing its `lavfi` sine | 4376 | 2536 | 60 | 8 |
| media and clock, bus, one playing player | 4388 | 2541 | 2 (the clock's) | 9 |

How to read it. **Zero wakeups** with no bus, with a bus and no player, with
one player paused or playing, with eight, and with a real mpv playing a
file: nothing in the module's idle state wakes the bar, and the only wakeups
in the rows with a clock are the clock's two a minute. One thread
throughout. The one row with wakeups is mpv's synthetic `lavfi` source,
whose duration keeps changing, so its script re-sends its (unchanged)
metadata about once a second (60 in 60 s; read off `dbus-monitor`): the
bar parses each, finds nothing changed, draws nothing (one stime tick in
the window) and the row is the player's traffic, not polling. Placing the
module costs the font every module needs (3816 to 4148 kB, with the clock's
4236 for comparison). The first player shown costs about 230 kB RSS over a
bus with none (4156 to 4392 kB: its title's glyphs rasterized and cached, and
the draw), and seven more cost nothing this resolves (4388 with one playing,
4392 with eight). With the feature built but not placed RSS is +72 kB over
`main` with no module placed (3888 against 3816; the feature-off build is +12)
and +76 kB with the clock (4312 against 4236, against the feature-off build's
+12): about 60 kB over the feature off in both, under one run's resolution,
and the same sign in the earlier runs of this table on earlier trees of the
same module (+64 and +80 kB).

**A runaway player.** One stub signalling as fast as its loop runs, for
20 s (`flood.sh`): Position only (10,143 signals): 10,019 bar wakeups, 0.12
CPU-seconds (0.6% of a core), RSS flat at 4216 kB (the tests pin that it draws
nothing and reads nothing); a new title each time (9,564 signals): 9,717
wakeups, 0.17 CPU-seconds (0.85% of a core), RSS 4208 to 4216 kB; the status
flipping between Playing and Paused each time (9,909 signals): 10,058 wakeups,
0.15 CPU-seconds (0.75% of a core), RSS flat at 4216 kB. The runs did
not count draws: that they are ten a second is pinned by the unit tests (the
flap test hears one signal a turn, 400 of them in 10 ms, and counts 400 draws
without the hold). Work per wake is bounded (4 pumps of 64 events), a read of
a player is at most one in flight and 20 a second, and the cost is the
player's to pay in its own signals: about 13 microseconds of bar CPU for a
position, 15 to 17 for a title or a flip. **Held changes were the second
version**: the first drew each change, and a title flood (10,127 signals)
cost 18,754 wakeups and 0.79 CPU-seconds (3.95% of a core), a redraw and the
compositor's release of the frame it replaced for each; the first hold
covered titles only, and review found a state flap (and a switch of the
player shown) still drew per signal, capped only by the pump limit. Every
change but the module appearing or emptying now goes through the 100 ms draw
gap, as the window title's retitles do, and the first change after a quiet
spell is still drawn in its own turn. (Per signal the client makes six small
allocations, owning the header strings and the body: `Conn::dispatch`, not
this module's, and negligible at a player's rates.)

**Binary** (aarch64, stripped), measured with `readelf` because the file
size alone is quantized to 64 KiB steps:

| Build | file bytes | `.text` | `.text`+`.rodata`+`.eh_frame*`+`.gcc_except_table`+`.data*` |
|---|---|---|---|
| `main` (`c2fa2df02`) | 1,905,376 | 1,470,856 | 1,807,587 |
| branch, default minus `media` | 1,905,376 (+0) | 1,473,512 (+2,656) | 1,810,683 (+3,096) |
| branch, default (media on) | 1,970,912 (+65,536) | 1,516,232 (+45,376) | 1,860,499 (+52,912) |

The media module costs about 43 KB of `.text` and 50 KB of loaded sections
over the feature off (the MPRIS readers, the link and the module); the feature built but off costs 3.3 KB of loaded sections
(edits outside the module that a media-off build still carries: the
window title's ellipsis moved into a shared file, the config and help text),
which does not cross a 64 KiB boundary on disk here. `ldd` still shows only
libc, libm and libgcc_s, and `Cargo.lock` is byte-identical to `main`'s.

**Which rows of the rules regress.** Rule 1 (no row regresses against the
previous milestone beyond noise, except a row the new module adds): the
stripped binary size row regresses by 65,536 B on disk (+3.4%, 52,912 B or
+2.9% of loaded sections). Idle wakeups, jiffies, fds and threads do not
regress in any row, with the module placed or not, and idle RSS and PSS are
within what one run resolves (the largest: +64 kB RSS with the clock over the
feature off, 4312 against 4248 kB). The size row is the same shape as every
module before it, and the rule's own exception covers only a row the module
adds, so it was a regression for the maintainer to waive or not.

**Maintainer's ruling (2026-10-03, given in chat): the stripped-binary size
regression of the media module is waived.** It covers the module's row in the
default build, and only that row: +65,536 B on disk, +47,416 B of loaded
sections and +40,352 B of `.text` as measured when the ruling was given, and
the figures above (+52,912 B and +45,376 B, against the post-tooltips `main`
and with the review round's code, which added about 5 KB) are the same row.
Nothing else is waived: no other row regresses beyond what one run resolves.
`media` stays in the default features by the same decision.

**Not measured**, and the rows above do not claim them: rule 2 for the media
module (a competitor's equivalent: Waybar's `mpris` module is not in the
nixpkgs 0.15.0 build on the box, which is built without `libplayerctl`, so
there was nothing to put beside it; yambar has no MPRIS module), the Asahi M2
and real hardware, the full `scripts/scootbar-bench` rows (startup, switching
CPU), the soak, and a real Spotify, Firefox or Chromium as the player (mpv
and two stubs only; the stubs and mpv name themselves differently and one
sends artists as lists, neither of which proves a browser's habits).

## M6 bluetooth: module-level cost (measured 2026-10-03)

The [bluetooth module](../cli.md#bluetooth) is the third consumer of
the [D-Bus client](resolved/dbus-client-done.md), the first on the
system bus, on its own connection. By construction: the bus socket is one
source in the poll set (with `OUT` only while a write or staged messages
wait), or one inotify watch on the socket's directory while there is no
bus; a one-shot timer exists only while an object waits out the 50 ms
floor between reads of it, while a set re-read waits out its own, while a
change of text waits out the 100 ms between draws, or (30 s) after the bus
kept dropping the bar; a pidfd only while the picker runs; no thread, no
polling. The bus filters what reaches the bar: `NameOwnerChanged` of
exactly `org.bluez` and the object-manager and `PropertiesChanged`
signals under `/org/bluez`, so anything else on the system bus never
wakes it (a test against a real `dbus-daemon` sends both, and fails when
the namespace filter is removed). No new dependency (`Cargo.lock` is
unchanged). The contract test holds the module to the loop's source
budget (4 sources at most while live: the bus, the two timers and the
picker's pidfd, of 63).

**Method.** Release builds (`lto = "fat"`, stripped) of `main` at
`66a4fcfc9` (claim commits only; the tree is the merge base), of the
branch at code commit `1cde0dbe` with the default features, and of
the same with the default features minus `bluetooth`, each built on the
dev VM (aarch64, rustc 1.97.1) with its own target dir; a headless `scoot`
(an existing release build, used read-only), a private `dbus-daemon`
1.16.2 as the *system* bus (`DBUS_SYSTEM_BUS_ADDRESS`), and BlueZ a raw
Perl peer (an independent marshaller: `scripts/bluez.pl`, fixtures
marshalled by the module's own test builders). One bar per run, sampled
from `/proc/PID` after 14 s of settling and again 60 s later (`VmRSS`,
`Pss`, voluntary context switches, fds), **one run per row**, on a VM
other agents were building and testing on. Wakeup counts are per process
and exact for the window; RSS and PSS differences under about 130 kB are
not resolved by one run. The scripts and raw logs are in
[`bench/m6-bluetooth-vm`](../../../dev/benches/scootbar/m6-bluetooth-vm/README.md).

| Row | RSS kB | PSS kB | wakeups in 60 s | fds |
|---|---|---|---|---|
| `main`, no module placed | 3880 | 2325 | 0 | 7 |
| branch, bluetooth built, no module placed | 3896 | 2329 | 0 | 7 |
| branch, bluetooth feature off, no module placed | 3888 | 2321 | 0 | 7 |
| `main`, clock | 4312 | 2534 | 2 | 8 |
| branch, bluetooth feature off, clock | 4312 | 2534 | 2 | 8 |
| branch, bluetooth built and not placed, clock | 4316 | 2525 | 2 | 8 |
| bluetooth alone, **no bus** | 4160 | 2409 | **0** | 8 |
| bluetooth alone, bus, **no BlueZ** | 4168 | 2412 | **0** | 8 |
| bluetooth alone, bus, BlueZ idle (adapter on, one device connected) | 4388 | 2541 | **0** | 8 |
| bluetooth and clock, bus, BlueZ idle | 4392 | 2545 | 2 (the clock's) | 9 |

How to read it. **Zero wakeups** with no bus, with a bus and no BlueZ,
and with an idle BlueZ showing `Headset 72%` throughout: nothing in the
module's idle state wakes the bar, and the only wakeups in the rows with
a clock are the clock's two a minute. One thread throughout. Placing the
module costs the font every module needs (3880 to 4160 kB, with the
clock's 4312 for comparison). The connected device shown costs about 220
kB RSS over a bus with no BlueZ (4168 to 4388 kB: its name's glyphs
rasterized and cached, and the draw). With the feature built but not
placed RSS is +16 kB over `main` with no module placed (3896 against
3880; the feature-off build is +8) and +4 kB with the clock (4316 against
4312): within what one run resolves.

**A runaway BlueZ.** One stub signalling `Connected` 10,000 times as fast
as its loop runs (`flood`, in the PR): about 2,000 bar wakeups, 0.03
CPU-seconds, RSS flat at 4416 kB, then silence; the final state is
correct. The unit test pins the draw side (at most two draws for 400
alternating flips in milliseconds). Work per wake is bounded (4 pumps of
64 events), a read of an object is at most one in flight and 20 a second,
and the cost is BlueZ's to pay in its own signals.

**Binary** (aarch64, stripped), measured with `readelf` because the file
size alone is quantized to 64 KiB steps:

| Build | file bytes | `.text` | `.text`+`.rodata`+`.eh_frame*`+`.gcc_except_table`+`.data*` |
|---|---|---|---|
| `main` (`66a4fcfc9`) | 1,970,912 | 1,520,328 | 1,860,499 |
| branch, default minus `bluetooth` | 1,970,912 (+0) | 1,523,176 (+2,848) | 1,863,531 (+3,032) |
| branch, default (bluetooth on) | 2,036,448 (+65,536) | 1,581,576 (+58,400) | 1,929,755 (+66,224) |

The bluetooth module costs about 57 KB of `.text` and 65 KB of loaded
sections over the feature off (the BlueZ readers, the link and the
module); the feature built but off costs 3.0 KB of loaded sections
(edits outside the module that a bluetooth-off build still carries: the
config and help text), which does not cross a 64 KiB boundary on disk
here. `ldd` still shows only libc, libm and libgcc_s, and `Cargo.lock`
is byte-identical to `main`'s.

**Which rows of the rules regress.** Rule 1 (no row regresses against the
previous milestone beyond noise, except a row the new module adds): the
stripped binary size row regresses by 65,536 B on disk (+3.3%, 66,224 B
or +3.6% of loaded sections). Idle wakeups, jiffies, fds and threads do
not regress in any row, with the module placed or not, and idle RSS and
PSS are within what one run resolves. The size row is the same shape as
every module before it, and the rule's own exception covers only a row
the module adds, so it is a regression for the maintainer to waive or
not.

**Maintainer's ruling (2026-10-03, given in chat): the stripped-binary size
regression of the bluetooth module is waived.** It covers the module's row in
the default build, and only that row: +65,536 B on disk, +66,224 B of loaded
sections and +58,400 B of `.text` over `main` as measured above (the
independent review's own release builds gave the same +65,536 B on disk and
+61,760 B of `.text`, the difference being build-path noise of a few KB
seen across all of its builds). Nothing else is waived: no other row
regresses beyond what one run resolves. `bluetooth` stays in the default
features by the same decision.

**Not measured**, and the rows above do not claim them: rule 2 for the
bluetooth module (Waybar's bluetooth module beside scootbar's at the same
scope; yambar has none), the Asahi M2 and real hardware (this lane had
the dev VM only; a real adapter and headset need a human at the Asahi
box: filed as [bluetooth-real-hardware](../backlog/bluetooth-real-hardware.md)),
the full `scripts/scootbar-bench` rows (startup, switching CPU), the
soak, and a real BlueZ (the peer is scripted; its fixtures are
marshalled by the module's own builders, and busctl verified them
independently).
## M6 tray hardening and one bus lifecycle (measured 2026-10-03)

The [tray hardening](../resolved/tray-review-hardening-done.md) and the tray's move onto
the shared [`link` lifecycle](../resolved/tray-onto-dbus-link-done.md): a per-pump byte
budget while discarding an over-cap message, replies refused when their
sender is not the callee (measured: `dbus-daemon` 1.16.2 delivers a forged
reply, `dbus-broker` 37 does not), an unknown-drop event that resolves the
flight of a reply skipped unread, a big-endian length read right, pruned
hosts, and the tray's ~250-line bus-lifecycle copy deleted (one lifecycle
for both consumers; one connection per consumer stands, decided in the
[spike](../../../dev/spikes/scootbar/dbus-client.md#one-connection-per-consumer-decided-2026-10-03)).
No behavior change by design; this is the proof.

**Method.** Release builds (`lto = "fat"`, stripped) of `origin/main` at
`d29a05c5` and of the branch at code commit `4b197e086` (`crates/` tree
`f288b8c738ad36009f12c41219fd8e52e4c57525`), each `git archive`d to the
dev VM (aarch64, 6 CPUs, rustc 1.97.1) and built with its own target dir;
a headless `scoot` (an existing release build, used read-only), a private
`dbus-daemon` 1.16.2, and the items the same `jeepney` peers as the M6
tray round. One bar per run, sampled from `/proc/PID` after 14 s of
settling and again 60 s later (`VmRSS`, `Pss`, voluntary context
switches, fds), **one run per row**, on a VM other agents were benching
on (load about 1 to 5 in the windows). Wakeup counts are per process and
exact for the window; RSS differences under about 130 kB are not resolved
by one run. Raw logs: the bench scripts are the M6 tray round's
(`bench/m6-tray-vm/scripts/`, paths adapted); the rows' logs were not
committed.

| Row | RSS kB | PSS kB | wakeups in 60 s | fds |
|---|---|---|---|---|
| `main`, tray alone, **no bus** | 4152 | 2393 | **0** | 8 |
| branch, tray alone, **no bus** | 4156 | 2393 | **0** | 8 |
| `main`, tray alone, bus, no items | 4160 | 2404 | **0** | 8 |
| branch, tray alone, bus, no items | 4156 | 2404 | **0** | 8 |
| `main`, tray alone, bus, 1 item | 4352 | 2592 | **0** | 8 |
| branch, tray alone, bus, 1 item | 4352 | 2591 | **0** | 8 |
| `main`, tray alone, bus, 8 items | 4368 | 2619 | **0** | 8 |
| branch, tray alone, bus, 8 items | 4388 | 2539 | **0** | 8 |

How to read it. **Zero wakeups** in all eight rows: nothing in the
hardened paths wakes the bar, and the link's lifecycle idles the same as
the tray's old copy. Against the same tree's `main`, RSS is level in
every row (+4, -4, +0 and +20 kB: none resolved by one run). Against the
M6 tray round's rows the branch reads about 130 kB higher in each (4156
against 4028 with no bus, 4388 against 4256 with eight items) — that
round's tree predates the media and tooltips modules, which this tree
carries built but unplaced, and one run's resolution ends at about that
number, so read it as "level within what one run resolves", not as a
model of where the kilobytes went. One thread throughout.

**Binary** (aarch64, stripped), `readelf` sections as in the earlier
rounds:

| Build | file bytes | `.text` | `.text`+`.rodata`+`.eh_frame*`+`.gcc_except_table`+`.data*` |
|---|---|---|---|
| `main` (`d29a05c5`) | 1,970,912 | 1,516,232 | 1,860,499 |
| branch (`4b197e086`) | 1,970,912 (+0) | 1,518,376 (+2,144) | 1,862,539 (+2,040) |

The hardened client and the deleted copy net to about 2 KB of `.text`
(+0.1%) and no byte on disk (the file is quantized to 64 KiB steps).
`ldd` still shows only libc, libm and libgcc_s, and `Cargo.lock` is
byte-identical to `main`'s.

**Which rows of the rules regress.** Rule 1 (no row regresses beyond
noise): none does — idle wakeups, RSS, PSS, fds and threads are level
with the same tree's `main` in every row, and the size row moves 2 KB
of `.text` (+0.1%, inside any noise reading of it) and nothing on disk.
No row is waived here, and none needs to be: there is no regression on
any row for the maintainer to waive or not.

**Review round (2026-10-03).** The size row re-measured on the review
round's code after its rebase onto the bluetooth merge (the record does
not say whether that tree already had the round's last code commit,
`e51dc18d2`, a few lines releasing bluetooth's reads on an unknown drop;
the later rebase onto #401 touches none of this PR's files), against same-tree `main` `ff200643a`
past the bluetooth merge, by the same method (`git archive`d to the dev
VM, own target dirs). An earlier version of this paragraph named the
pre-rebase commit `d6415c5cc`, which has no bluetooth module and cannot
have produced these binaries; the 2,036,448 B below shows the measured
tree carried it. Results: file 2,036,448 B on both sides (+0); `.text` 1,583,304 against
1,580,808 (+2,496, +0.2%); loaded sections (`.text`+`.rodata`+`.eh_frame*`+
`.gcc_except_table`+`.data*`) 1,932,723 against 1,929,755 (+2,968).
The idle rows above stand — nothing in the round touches an idle path
(the new code runs per reply and per over-cap message only). `ldd` still
shows only libc, libm and libgcc_s, and `Cargo.lock` is byte-identical
to `main`'s. No row regresses; nothing waived. (An earlier measure of
this round, against the pre-bluetooth `main` `408946cd5`, read
1,970,912 B / 1,522,728 vs 1,520,328: same shape, smaller tree on both
sides.)

**The 60 MiB stream** (the budget's own test, socketpair, debug build on
the same VM): before the budget one pump read 25,745,728 bytes; after,
the same stream drains in 1,868 pumps with the longest at 1.70 ms, and
the idle state asks for no `OUT`.

**Fuzz.** The `dbus` target at the branch tree, `-s none`,
`-max_len=70000`, the committed corpus plus regressions: 6,410,554 runs
in 301 s, no finding.

**Not measured**, and the rows above do not claim them: the Asahi M2 and
real hardware, the full `scripts/scootbar-bench` rows, the soak, a real
Qt, GTK or Electron app as the item, yambar (rule 2 stays as the M6 tray
round left it: passed against Waybar, open against yambar).

## M6 network popup list (measured 2026-10-03)

The [native WiFi list](../cli.md#network) (PR #403) adds scrolling, an
ellipsis cut and a closing button to the [popup](../cli.md#popups), and
`connect N` to the network module. Release builds (`lto = "fat"`,
stripped) on the dev VM, `main` at `d9dfe4d23` against the branch's code,
the network module placed, the popup closed:

| Row | `main` | branch |
| --- | --- | --- |
| stripped file | 2,101,984 B | 2,101,984 B (+0) |
| `.text` | 1,581,224 B | 1,589,544 B (+8,320, +0.5%) |
| loaded sections | 1,942,155 B | 1,949,759 B (+7,604, +0.4%) |
| idle RSS (60 s) | 4792 kB | 4796 kB (+4, within one run) |
| idle wakeups (60 s) | 0 | 0 |
| fds / threads | 9 / 1 | 9 / 1 |

`ldd` still shows only libc, libm and libgcc_s, and `Cargo.lock` is
unchanged. The popup-open rows were not measured (the dev VM has no
scan to show). The independent review audited the method but did not
rebuild release to re-measure.

**Maintainer's ruling (2026-10-03, given in chat): the `.text` growth of
the network popup list is waived.** It covers `.text` +8,320 B (+0.5%)
and the loaded sections' +7,604 B, and only that row; the file does not
grow. Nothing else is waived.

## M6 power menu (measured 2026-10-04)

The [power module](../cli.md#power) (PR #414): a popup of Lock, Log out,
Suspend, Reboot and Shut down, a confirm click on the destructive rows,
logind over the shared D-Bus client, connected lazily on first use.
Release builds (`lto = "fat"`, stripped) on the Asahi M2, `readelf -S -W`,
the same tree with the feature off and on:

| Build | file bytes | `.text` | loaded sections |
| --- | --- | --- | --- |
| `main` | 2,167,520 | 1,650,760 | 2,008,783 |
| branch, default minus `power` | 2,167,520 | 1,652,744 | 2,011,975 |
| branch, default | 2,167,520 (+0) | 1,696,072 (+43,328) | 2,059,936 (+47,961) |

Idle, the module placed, 60 s windows: with every row overridden and the
popup never opened, 0 voluntary switches, 7 fds, 5536 kB RSS; with real
logind, the popup opened once and closed, 0 switches, 8 fds (the one bus
socket), 5248 kB. `Cargo.lock` unchanged. The `cli.rs` help matrix the
module doubled (263 to 519 arms) compiles one arm per build, so it costs
source, not binary (filed as `cli-help-matrix`).

**Maintainer's ruling (2026-10-04, given in chat): the `.text` growth of
the power module is waived.** It covers `.text` +43,328 B (+2.6%) and the
loaded sections' +47,961 B, and only that row; the file does not grow.
Nothing else is waived.

## M6 icons on exec and push (measured 2026-10-04)

`icon`, `icon-path`, `icon-image` and `show-text` on `[exec.NAME]` and
`[push.NAME]`, and a per-update `icon` key in the payload (PR #421).
Release builds (`lto = "fat"`, stripped) on the dev VM, `readelf -S -W`,
`main` against the branch, re-measured by the review:

| Build | file bytes | `.text` | `.rodata` |
| --- | --- | --- | --- |
| `main` `7059028da` | 2,167,520 | 1,695,912 | 134,183 |
| branch `42eebee9a` | 2,233,056 (+65,536) | 1,702,440 (+6,528) | 134,375 (+192) |

The file grows by one 64 KiB alignment page for about 6.8 KB of code and
data. Idle, two exec loops and one push placed, 60 s windows: 0 wakeups
both, RSS level, 13 fds and 1 thread both. `Cargo.lock` unchanged.

**Maintainer's ruling (2026-10-04, given in chat): the size growth of the
exec and push icons is waived.** It covers `.text` +6,528 B (+0.38%) and
the file's one-page step, and only those rows. Nothing else is waived.

## M6 multi-radio scan (measured 2026-10-04)

The [multi-radio scan filter](../cli.md#network) (PR #422): only the
shown radio's scan is dumped and listed (the shown interface's where it
is a scanning station, else the associated station's, else the first
idle station's), and AP-mode interfaces are never dumped. Release
builds (`lto = "fat"`, stripped) on the dev VM (aarch64, rustc 1.97.1),
base `7059028da` against the branch head with the review round's
follow-ups (`retarget()` on deauth, the in-flight station attribution),
each built with its own target dir, `readelf -S -W`:

| Build | file bytes | `.text` |
| --- | --- | --- |
| base `7059028da` | 2,167,520 | 1,695,912 |
| branch head | 2,167,520 (+0) | 1,697,512 (+1,600, +0.09%) |

Idle, the network module placed and the popup closed: the ticket's
ratchet rows read level RSS and 0 wakeups in 60 s on both sides (9 fds,
1 thread). Nothing in the change adds a timer, a file descriptor or a
thread — `retarget()` runs on the existing netlink event path, and the
station fix reads the already-held in-flight dump. `ldd` still shows
only libc, libm and libgcc_s, and `Cargo.lock` is identical on both
sides. The +1,600 B matches the independent review's re-measurement;
the +1,856 B first written in the ticket reproduced in neither.

**Maintainer's ruling (2026-10-04, given in chat): the `.text` growth
of the multi-radio scan is waived.** It covers `.text` +1,600 B
(+0.09%) in the default build, and only that row; the file does not
grow. Nothing else is waived.

## M6 network child replacement (measured 2026-10-04)

The [network child replacement](resolved/network-child-stuck-done.md)
(PR #428, with its review round): a second `connect`/`menu` ends the
running child and starts the new one (`SIGTERM` to its own process
group, `SIGKILL` past 100 ms, reaped either way; drop ends both), and
the scan-list reset belongs to the dump it was queued for — a
mid-refill dump's late pages only append, a refill already owed
coalesces instead of queueing twice, and the `socketpair` runs before
the old child ends. Release builds (`lto = "fat"`, stripped) on the
Asahi M2 (aarch64, rustc 1.97.1 via `nix develop`), base `origin/main`
at `aacdd8a82` against the branch at code commit `9507b4739`, each with
its own target dir, `readelf -S -W`:

| Build | file bytes | `.text` | `.rodata` |
| --- | --- | --- | --- |
| base `aacdd8a82` | 2,233,056 | 1,704,040 (`0x1a0068`) | 134,759 (`0x20e67`) |
| branch head | 2,233,056 (+0) | 1,705,288 (`0x1a0548`, +1,248, +0.07%) | 134,887 (`0x20ee7`, +128) |

Idle by construction: no new file descriptor, timer or thread (two
bools on the existing scan state; the queued refill coalesces), and the
contract test still pins the loop's source budget (3 with nothing
running, 4 with a child). `ldd` still shows only libc, libm and
libgcc_s, and `Cargo.lock` is unchanged.

**Maintainer's ruling (2026-10-04, given in chat): the stuck-child fix's
binary-size row is waived.** It covers `.text` +1,248 B (+0.07%) and
`.rodata` +128 B in the default build (the file's on-disk size is unchanged),
and only that row. Nothing else is waived.

## M6 popup corners (measured 2026-10-04)

The [rounded popups](../cli.md#popups) (`popup-corners.md`, PR #429):
`bar.popup-radius` (unset: the bar's `radius`), drawn by scootbar itself
in the popup's own buffer with transparent corners, the border following
the arc at one logical pixel at every scale, the rows clipped to the
inside arc. The corner tables are built once per open popup and read
every frame it is drawn; the buffers are `ARGB8888` only while rounded.

**Method.** Release builds (`lto = "fat"`, stripped) on the Asahi M2
(NixOS aarch64, rustc 1.97.1), `main` at `802019d1e` against the branch
head, each with its own target dir (`readelf -S -W` for the sections);
`tests/popup_bench.rs` `idle` (60 s, volume placed, popup closed) and
`cycles` (100 open/close against the pulse fake, release bar, debug
headless scoot) on both builds; the paint cost from a temporary
`--release` unit timer over 500 full repaints of a 262x162 volume popup
(removed before the PR). One run per row, on a box other agents were
building on, so treat small deltas as unresolved.

| Build | file bytes | `.text` | loaded sections (`.text`+`.rodata`+`.eh_frame*`+`.gcc_except_table`+`.data*`) |
|---|---|---|---|
| `main` (`802019d1e`) | 2,233,056 | 1,704,040 | 2,069,431 |
| branch, default | 2,233,056 (+0) | 1,708,776 (+4,736, +0.28%) | 2,074,495 (+5,064, +0.24%) |

`ldd` still shows only libc, libm and libgcc_s, and `Cargo.lock` is
identical on both sides: no new dependency.

| Row | `main` | branch |
|---|---|---|
| idle RSS kB (60 s) | 4752 | 4736 (-16, one run) |
| idle wakeups | 0 | 0 |
| threads / fds / shm mappings | 1 / 8 / 2 | 1 / 8 / 2 |
| popup open RSS kB | 4896 | 4896 (+144 over idle, both) |
| open fds / shm mappings | 8 / 3 | 8 / 3 |
| CPU per open+close | 548.8 us | 573.1 us (+24.3 us, +4.4%, one run each) |
| wakeups per open+close | 4.00 | 4.00 |
| after 100 cycles: RSS / fds / mappings | level | level (no leak either way) |
| one full popup repaint | n/a (square) | 14,948 ns square, 25,615 ns rounded (+10,667 ns, +71%) |

How to read it. Nothing in the change adds a timer, a file descriptor
or a thread — a closed popup holds no memory (its buffers drop with
it), an open one that nothing changes makes no wakeups — so idle RSS,
wakeups, fds and threads are level by construction, and the runs agree.
The repaint cost is per dirty frame of an open popup only (the popup
draws nothing while closed): 25.6 us against 14.9 us square, about an
eighth of a whole-bar redraw, from clearing to transparent and the two
arc fills. The +24.3 us a cycle is one run each on a shared box and is
not resolved from noise; the paint timer beside it bounds the bar's own
share at about +10.7 us a frame. Screenshots of the volume, network and
power popups in all three example looks, before and after, are linked
from the ticket; the tray menu has none (no dbusmenu peer on the box —
see the ticket).

**Which rows of the rules regress.** Rule 1: the stripped binary size
row regresses by 4,736 B of `.text` (+0.28%, 5,064 B or +0.24% of
loaded sections; the file does not grow), for the maintainer to waive
or not. No other row regresses beyond what one run resolves.

**Maintainer's ruling (2026-10-04, given in chat): the popup corners'
binary-size row is waived.** It covers `.text` +4,736 B (+0.28%; +5,064 B of
loaded sections) in the default build, and only that row. Nothing else is
waived: the CPU per open+close row stays a one-run observation, not an
accepted cost.

## M6 tray redraw coalescing (measured 2026-10-08)

The [runaway redraws](resolved/tray-redraw-coalesce-done.md) fix (PR #515): an item's
new icon or title, and a menu's new rows, past the first after a quiet
spell wait out a 100 ms draw gap (the media/bluetooth/window-title
pattern), instead of redrawing with every re-read. Appearing, emptying
and mode changes still draw at once; the 50 ms re-read floor is
untouched, and the draw timer exists only while a change is held.

**Method.** Release builds (`lto = "fat"`, stripped): sizes of
`origin/main` at `b843f333a` against the branch head (code commit
`cde0d2117`), each with its own target dir; the flood and idle runs of
`origin/main` at `59cf18f89` (claim commits only between it and
`b843f333a`, no code) against the fix on its base, whose
`crates/scootbar/src/modules/tray/` tree is byte-identical to the head's
(verified by diff after the rebase). All on the Asahi M2 (NixOS
aarch64, rustc 1.97.1 via the dev shell); a headless `scoot` from the
same tree (used read-only), a private `dbus-daemon` 1.16.2, and the
items `jeepney` peers (the flood item is
`bench/m6-tray-vm/scripts/item.py` unchanged; the menu flood is a new
peer serving one versioned row and flooding `LayoutUpdated`, run from
scratch scripts, not committed). One bar per run; load beside every
number (other agents building throughout). Redraws are counted by a
scratch `eprintln` on each committed frame (tray alone, no clock),
reverted before the PR, not a committed counter.

| Run (20 s flood) | load (1 min) | reads | redraws (frames) | wakeups/s | bar CPU s | scoot CPU s |
|---|---|---|---|---|---|---|
| base, icon flood A | 3.92 | 445 | — | 69.2 | 0.07 | 0.06 |
| base, icon flood B | 4.49 | 446 | — | 61.8 | 0.07 | 0.08 |
| branch, icon flood A | 5.63 | 448 | — | 66.1 | 0.05 | 0.04 |
| branch, icon flood B | 6.08 | 448 | — | 72.4 | 0.06 | 0.05 |
| base, icon flood, frames | 0.51 | 441 | 444 (22.2/s) | — | — | — |
| branch, icon flood, frames | 0.31 | 442 | 233 (11.6/s) | — | — | — |
| base, menu flood A | 5.63 | 403 layouts | — | 221.5 | 0.08 | 0.00 |
| base, menu flood B | 4.23 | 399 layouts | — | 218.5 | 0.11 | 0.00 |
| branch, menu flood A | 2.73 | 397 layouts | — | 217.0 | 0.13 | 0.00 |
| branch, menu flood B | 1.80 | 402 layouts | — | 217.1 | 0.11 | 0.00 |

How to read it. Reads are unchanged by design (the floor backstops
them across turns: ~445 in 20 s both sides, ~400 layouts both sides).
Redraws halve: 444 frames against 442 reads on base (every re-read
redraws, as the ticket says) to 233 on the branch, ~22 to ~12 a
second. Wakeups do not move with them: the icon flood stays at about
60 to 72 a second (the signal-plus-reply traffic per round trip
dominates, and the draw-gap timer replaces the saved
`wl_buffer.release` wakeup about one for one), and the menu flood at
about 217 to 222 (its ~200 `LayoutUpdated` a second each wake the bar
whatever the bar draws). Bar CPU seconds sit in jiffy noise either way
(a saved frame is a fraction of a millisecond). The unit tests pin
the redraw side where the harness cannot resolve it: a runaway item is
redrawn at most nine times in 600 ms (eight without the fix, failing),
and a flooding menu re-filled at most nine times (eight without).

Idle, 60 s windows, tray with one quiet item (RSS flat throughout,
one thread):

| Row | wakeups in 60 s | fds |
|---|---|---|
| base, tray and clock | 2 (the clock's) | 9 |
| branch, tray and clock | 2 (the clock's) | 9 |
| branch, tray alone, quiet bus | **0** | 8 |

**Binary** (aarch64, stripped), `readelf -S -W`:

| Build | file bytes | `.text` | `.rodata` |
|---|---|---|---|
| `main` (`b843f333a`) | 2,364,128 | 1,785,736 | 164,127 |
| branch (`cde0d2117`) | 2,364,128 (+0) | 1,787,016 (+1,280, +0.07%) | 164,127 (+0) |

`ldd` still shows only libc, libm and libgcc_s, and `Cargo.lock` is
byte-identical to `main`'s.

**Which rows of the rules regress.** Rule 1: the stripped binary size
row regresses by 1,280 B of `.text` (+0.07%; the file does not grow),
for the maintainer to waive or not. No other row regresses: idle
wakeups, RSS, fds and threads are level, and the flood rows move only
the redraw count they were meant to move. No row is waived here, and
none is claimed waived.

**Not measured**, and the rows above do not claim them: the dev VM
(down for this lane; the M2 stood in), the full `scripts/scootbar-bench`
rows, the soak, a real app as the item (the peers are scripted), and
rule 2 against yambar (unchanged from the M6 tray round: passed
against Waybar, open against yambar).

## Font weights (measured 2026-12-01, PR #1045)

`bar.font-weight` (the looks' `fonts.ui-weight`, 500 in Afterglow, the
default). Release builds (`lto = "fat"`, stripped) of base `1779037` and the
PR head, the bar under a headless scoot at 1920×1080, workspaces + clock,
`font = Inter-Regular.otf` (Debian's static Inter: a writable install, so
read into the heap), read 5 s after start with both binaries in the page
cache. kB, three runs each:

| | VmRSS | Pss | Pss_Anon | Pss_File |
| --- | --- | --- | --- | --- |
| base, 400 | 6756 / 6788 / 6724 | 5113 / 4777 / 4712 | 1112 ×3 | 3895 / 3559 / 3494 |
| head, 400 | 6744 / 6808 / 6764 | 4696 / 4766 / 4720 | 1112 / 1108 / 1112 | 3478 / 3552 / 3502 |
| head, 500 | 6804 / 6828 / 6956 | 4793 / 4787 / 4839 | 1124 / 1124 / 1128 | 3563 / 3557 / 3499 |

Per mapping (Pss kB, one run each, same conditions): the binary's text
2724 / 2660 / 2724, its rodata 484 / 496 / 428, the font block on the heap
632 / 632 / 648, every library within 14 kB. No row regresses: at 400 the
head equals the base, and at 500 the bar holds the Medium file *instead of*
the regular one (nothing draws regular, so the regular face is dropped at
load), +16 kB anonymous. Stripped binary: 4,080,608 → 4,150,240 bytes
(+69,632).

A first measurement showed +380 to +420 kB of Pss_File at 400. It was the
method, not the code: the base binary had been copied an hour earlier and
partly evicted, the head's freshly, so fault-around mapped more of the
head's cached text. With both files read into the page cache first (and the
leftover daemons of an earlier interrupted run killed), the rows above are
equal. Measure with both binaries warm.

## M3 gate: clock and workspaces (measured 2026-09-30, does not pass)

Run on the Asahi M2 by `scripts/scootbar-bench`, release scootbar from `main`
at `3211551` (`crates/scootbar` has not changed on `main` since). Tables, machine
readings and the method are in the
[README](../README.md#m3-clock-and-workspaces-on-the-asahi-m2) and
[testing.md](../../../dev/research/scootbar-testing.md#benchmark); the raw runs are
`bench/m3-asahi-*`. This records the findings; it waives no row and moves no
target. Nothing in it was fixed in the PR that recorded it.

**Rule 1 (no row regresses against the last milestone) fails.** The only
published M1 run (`bench/m1-clock`) came from a different machine, so M1's
scootbar (`3801c12`) was rebuilt on the Asahi box and both sides ran the same
harness at the clock scope, A-B-B-A, two runs each; a row counts only when it
regresses in all four pairings. That test is a measurement-method choice
stricter than the rule's "beyond the noise margin"; the maintainer can overrule it
(it leaves scoot idle CPU, flagged in 3 of 4, uncounted).

| Row (gated) | M1 `3801c12` | M3 `3211551` | Pairings regressed |
|---|---|---|---|
| Idle RSS, scoot / sway | 2.9 / 2.9 MiB | 3.5 / 3.5 MiB | 4 and 4 |
| Idle PSS | 1.5 / 1.5 MiB | 2.1 / 2.1 MiB | 4 and 4 |
| Idle heap (`RssAnon`) | 0.3 / 0.3 MiB | 0.4 / 0.5 MiB | 4 and 4 |
| Peak memory (`VmHWM`) | 2.9 / 2.9 MiB | 3.5 / 3.5 MiB | 4 and 4 |
| CPU while switching workspaces (240 switches) | 0.2 / 0.1 ms | 12.0 / 10.5 ms | 4 and 4 |
| Size, stripped binary + non-glibc `ldd` closure | 924,320 B | 1,383,080 B | 4 |

Not counted: idle CPU (scoot flags in 3 of 4 pairings at 0.8 to 1.2 ms, sway
in 1 of 4), startup (0 of 4) and idle wakeups (0 of 4, still 2 a minute).
The wakeups while switching (2 to 242) are not a gated row but are the same
finding as the switching CPU. The noise rule's own false-positive rate: M1
against its own rerun flagged one row (sway `RssAnon`, 272 against 288 kB, one
16 KiB page), exit 1; M3 against its rerun flagged none, exit 0. **Likely
cause of the switching row**, confirmed by a protocol trace: the daemon binds
`ext_workspace_manager_v1` whenever the `workspaces` feature is built, placed
or not (`crates/scootbar/src/daemon/wayland.rs`, the bind before the seat), so a
bar with no workspaces module is woken and parses every workspace change
(one wakeup per switch; open descriptors also went from 5 to 8, which a bound global does not explain). The memory and size
growth is the work since M1 (the module config, `toml`, `serde`, `png`: 6 to 10
direct dependencies; 10,628 to 25,347 lines of Rust, 6,995 to 16,312 outside
`tests.rs` files), not yet attributed row by row.

**Rule 2 (no competitor beats scootbar at the milestone's scope) is not
passed, though no row is lost.** At clock and workspaces, on every gated row
measured, there are 0 competitor wins: Waybar is 15 to 27 times larger in
memory and 18 to 64 times slower while switching, yambar (on sway) is 4 to 8
times larger and 8 times slower while switching; the ties (startup against yambar,
idle wakeups against yambar and Waybar, both on sway) are inside the noise
rule. **yambar on scoot was not compared**: 1.11.0 has no ext-workspace-v1
module, so it cannot show workspaces there and the harness does not invent a
number. The harness counts that as not passed (`report` exits 1); whether
that pair is waived is the maintainer's call, which the rule does not make
for an agent.

**Rule 3 (size of the codebase and dependency count)**: reported above, 6 to
10 direct dependencies and 6,995 to 16,312 lines outside tests, no threshold
to judge them against.

Verdict: **M3's gate does not pass**: rule 1 fails on the rows above, and rule 2
has one pair not compared. Neither was waived here.

**After the fix (2026-09-30, `cbbeffd`, branch `fix/scootbar-unplaced-workspace-bind`).**
The daemon now binds `ext_workspace_manager_v1` and `wl_seat` only while a
workspaces module is placed (at connect, when the global appears later, and
after a `reload`, which also lets them go when the module is removed). One run
of the same harness and settings on the same machine
([`bench/m3-asahi-clock-bindfix`](../../../dev/benches/scootbar/m3-asahi-clock-bindfix/table.md);
a single run, not repeated, so each verdict below is one pairing):
`compare` against [`m3-asahi-clock`](../../../dev/benches/scootbar/m3-asahi-clock/table.md) exits 1
(one flag: sway idle CPU, 0.6 to 0.9 ms, a row the table above already did
not count; switching CPU is better on both compositors) and against
[`m3-asahi-m1-baseline-clock`](../../../dev/benches/scootbar/m3-asahi-m1-baseline-clock/table.md)
exits 1 (11 flags).

- **Fixed: CPU while switching workspaces**, 12.0 / 10.5 ms (scoot / sway) to
  0.2 / 0.2 ms, against M1's 0.2 / 0.1 ms (`compare`: same). Wakeups while
  switching (not gated), 242 to 2, as M1.
- **Still regressed against M1, not touched by this fix:** idle RSS, idle PSS,
  idle heap and peak memory (3.5 / 2.1 / 0.4 / 3.5 MiB, as at M3, against
  M1's 2.9 / 1.5 / 0.3 / 2.9) and size (1,383,080 against 924,320 bytes).
  Idle CPU is flagged on both compositors in this one pairing against M1
  (0.9 to 1.0 ms against 0.6 to 0.9), where the table above did not count it
  (it flagged in 3 of 4 pairings); one run does not settle it.
- **Open descriptors (5 to 8) are not this bind.** A clock-only bar on headless
  scoot holds 8 after the fix, as before it (`ls -l /proc/PID/fd`: three on
  stdio, the clock's timerfd, the daemon's lock file and three sockets, one of
  them listed twice). Binding a global opens none; which of these M1 did not
  have was not traced here. Not a gated row.
- Nothing here waives a row or changes M3's verdict: rule 1 still fails on
  memory and size.

**2026-09-30 note: ironbar and ashell, informational.** The same run was
repeated with ironbar 0.19.0 and ashell 0.10.0 as two extra columns
(`bench/m3-asahi-clock-workspaces-all`, tables in the
[README](../README.md#m3-all-five-bars-on-the-asahi-m2)). They are M0's "if
cheap" pair, not the ratified competitors: **the gate still judges yambar and
Waybar only, and this note changes no rule, target or verdict.** Whether to
promote either into rule 2 is the maintainer's call; the harness lists
them apart (`Informational, not gated`) and never counts them. What the columns
show: **neither beats scootbar on any gated row on scoot or sway**, so there is
no row to report as a loss. Two are ties by the noise rule (startup against
ashell on both compositors; on scoot ashell's median, 28.6 ms, is below
scootbar's 34.4 ms but inside the spread). Elsewhere scootbar is ahead by
8 to 16 times in memory, by about 100 to 160 times in idle wakeups (ironbar 313 a
minute, ashell 194 to 276, against 2) and by 5.7 to 10 times in the CPU of 240
workspace switches. ironbar cannot show the workspaces on scoot (no
ext-workspace-v1), so it is not run there, as yambar. The bind fix (#363) is
not in these numbers, and does not bear on this scope. The caveats that
bound the comparison (ashell's bar height and font size are not options; neither
has a clock interval setting; M0's ashell config used a clock table 0.10.0
ignores) are in the README subsection.

**2026-10-01 note: the M4 stack on the Asahi M2.** The three draft PRs
(#364 pointer input, #366 `button`/`push`/`exec`, #367 the agent interface)
were measured at each layer's tip against `main` and against M3's post-fix
run: one scope (the clock), scootbar alone, the same machine, harness and
settings, one pinned release `scoot` for every run, eleven runs in three rounds
(`bench/m4-asahi-clock-*`; tables and method in the
[README](../README.md#m4-pointer-input-exec-and-the-agent-interface-on-the-asahi-m2)).
**One departure from the baseline, stated plainly:** the M3 post-fix run ran
scoot and sway, and rounds one and two of this run ran **scoot only**; round
three ran both for `main`, #367 and the experiment, and **#364 and #366 have no
sway run**. **Rule 1 (no regression against the last measured state) fails for the
stack; nothing is waived, no target moved, no PR touched by this note.**

- **Regressed against M3 post-fix, per `compare`** (the harness's own
  verdict, exit 1 for each layer): the **size** row at every layer, 1,383,080 B
  to 1,514,152 (#364, +9.5%), 1,579,720 (#366, +14.2%) and 1,645,256
  (#367, +19.0%), against `main` at 1,383,080 (exit 0 in two of three runs; the
  third flags only sway's idle heap, by one page, on byte-identical code); the
  **idle memory** rows, at #366 RSS 3.5 to 3.7, PSS 2.1 to 2.3, heap 0.4 to 0.5
  and peak 3.5 to 3.7 MiB, and at #364 and #367 the heap (0.4 to 0.5 MiB, one or
  two 16 KiB pages). RSS, PSS and peak are +0.13 to +0.20 MiB at every layer in
  every run; which of them `compare` flags in a given run depends on where that
  run falls against a 0.18 MiB margin.
- **Unchanged** (`compare`: same, in every run of every layer): startup, idle
  wakeups (2 a minute), the CPU and wakeups of 240 workspace switches (0.2 ms
  and 2), threads (1). **Idle CPU**, pooled with `verdict()` over #367's three
  runs [1.044, 0.993, 1.096] ms against `main`'s three [0.926, 0.943, 0.951]:
  same (margin 0.128); single runs flag it in places (#367's first run against
  `main`'s first, round three's pair on both compositors, the experiment's
  second run against M3 post-fix), which is the row's noise on this box.
- **The noise rule**: the margin is the largest of 5% of the baseline's
  median, the two sides' spread and the unit's floor (0.1 ms, 0.01 MiB, 1
  unit). Each build against its own other runs on scoot: `main` exits 0 and 0,
  #367 exits 0 and 0, the experiment exits 1 and 0 (idle CPU 1.09 to 1.30 ms).
- **Per-PR compares cannot see the cumulative creep.** #366 against #364 and
  #367 against #366 each exit 0 (+65,568 and +65,536 B, inside the size row's
  5% margin of 75,708 B), while the stack's total is +262,176 B (+19.0%, exit
  1 against `main`). The loaded code and data grew +17.1%; at #366, about half
  of its new text and read-only symbols (53 of 106 KB, by `nm`) is `toml`
  deserialization of the three new table shapes, and sharing one instance
  would save about 33 to 36 KB (estimated, not implemented). The file grows in
  64 KiB-aligned steps, so a layer's size step is its real growth rounded
  across boundaries.
- **An experiment, not in any PR:** `[profile.release.package.scootbar]
  opt-level = "s"` (with `strip = true`, quoted in the README) on #367 takes
  `.text` from 1,105,320 to 927,720 B (-16.1%, 0.3% below `main`'s), the bare
  executable to 1,315,552 B (-13.0% against #367 but **still 65,568 B larger than
  `main`'s 1,249,984**: the "smaller than `main`" lead reproduced for `.text`
  only), the closure to 1,448,648 B (inside the size margin, so `compare` does not
  flag it) and idle RSS/PSS to within the margin of `main`'s. Its idle CPU,
  [1.086, 1.302, 1.062] ms against `main`'s three, is **the same** by the
  pooled verdict (margin 0.265; an earlier two-run reading said regressed); the
  median is +0.14 ms and three runs cannot say whether that is a cost. Redraw
  cost was not measured. The maintainer decides; nothing in the stack changed.
- **Status after the maintainer's ruling (2026-10-01).** The **size** rows are
  accepted by the maintainer (the 2026-10-01 bullet under
  [Decisions](#decisions): "Keep the button and exec inside the bar. Accept it.
  Aim for optimization in usage more than pure disk space."). The **memory
  rows are still regressed** and tracked by
  [m4-usage-optimization](resolved/m4-usage-optimization-done.md); the fixed heads re-measured
  ([the README's final stack](../README.md#m4-final-stack-the-fix-round-re-measured))
  show size and idle PSS flagged against `main` on both compositors, and idle
  RSS, heap, CPU, wakeups, startup and the switching CPU not. **Nothing else is
  waived**, and no target moved. (Later the same day the maintainer also
  accepted the idle memory growth and cancelled the optimization: see the last
  Decisions bullet.)
- Not remeasured: rule 2 (competitors), which nothing in this stack touches,
  and what *using* the new modules costs (the dev VM's table in
  [exec-push-button-modules-done](resolved/exec-push-button-modules-done.md)).

## Rules

- Release builds only (`lto = "fat"`, `panic = "abort"`).
- Compare after idle settles; say how it was detected.
- **Size is the binary plus what it links**, not the bare executable: a bar that
  links libwayland, pixman and a font library is not smaller for keeping them in
  shared objects. The bare-executable figure is published but not gated.
- After a milestone, every PR touching drawing, the event loop or a module re-runs
  the benchmark.

## Decisions

Ruled by the maintainer at the first milestone that measured them (#324,
`module-api-and-clock`). An agent does not waive a row or move a target; these
were the maintainer's calls.

- **Idle wakeups: two a minute is the target** (user, 2026-09-29: "I'm good with
  2"), for a bar with a clock placed; zero with no module placed. The second
  wakeup is the compositor's `wl_buffer.release` for the buffer each tick's commit
  replaced (about 1 ms later on scoot, 0.2 ms on sway; every `wl_shm` client gets
  it once per frame). The only protocol-legal way found to avoid it is a fresh
  buffer per frame, which costs more than one wakeup. Still below yambar's 2.6 to
  4 a minute. A later change that adds wakeups beyond these fails the ratchet as
  before.
- **Binary size is judged with what the binary links** (user, 2026-09-29,
  accepting a larger executable than yambar's). The bare executable is 849 KB
  against yambar's 407 KB, but yambar also links libwayland, pixman and fcft.
  The row is the binary plus its linked closure, which is how scootbg's own
  benchmark counts it. The M0 baselines recorded the installed closures (yambar
  771 MB, Waybar 1,037 MB, ironbar 1,232 MB, ashell 720 MB, nixpkgs default
  features); scootbar links only glibc, libm and libgcc_s. Its own closure,
  measured when `packages.scootbar` landed
  ([nix-package](resolved/nix-package-done.md#evidence)), is 49 MB with no
  font, published on the clock's table in
  [the README](../README.md#baselines).
- **M4's binary size is accepted; optimize usage, not disk** (user, 2026-10-01:
  "Keep the button and exec inside the bar. Accept it. Aim for optimization in
  usage more than pure disk space."). Accepted, at the numbers measured on the
  Asahi M2 ([the README](../README.md#m4-pointer-input-exec-and-the-agent-interface-on-the-asahi-m2)):
  `button`, `push` and `exec` stay in the default features and in the bar's
  binary, and the **size row** (binary plus closure) at 1,383,080 B on `main`
  to 1,645,256 B at the #367 tip, +19.0%, about +65 KB per layer, is not a
  regression to be worked down. **Not accepted, and not waived: the idle
  memory rows.** The words are about size and about where optimization effort
  goes; the idle RSS/PSS growth of +0.13 to +0.20 MiB per layer is still a
  regression against M3 post-fix and against `main`, to be worked down as a usage-optimization
  item ([m4-usage-optimization](resolved/m4-usage-optimization-done.md)). Nothing else in the
  ratchet moves.
- **M4's idle memory is accepted as it stands; no order-file machinery** (user,
  2026-10-01, on being shown that a linker order file would buy about 0.25 MiB
  of idle PSS against pre-M4 `main` and 0.45 MiB against the merged stack, for
  about 1,700 lines of build script, tooling and CI: "Let's cancel all this.
  I'm happy with the current size" and "Way too much risk for less than .5mb
  savings"). This **supersedes** the "not accepted, and not waived" half of the
  2026-10-01 bullet above: the idle RSS/PSS growth of M4 (+0.11 to +0.20 MiB,
  idle PSS about 2.24 MiB against `main`'s 2.11) is accepted by the maintainer
  at the numbers measured in [the README](../README.md#m4-final-stack-the-fix-round-re-measured).
  [m4-usage-optimization](resolved/m4-usage-optimization-done.md) is closed
  without a code change; PR #372 was closed unmerged and its branch
  (`perf/scootbar-m4-usage`) kept for reference. The rule itself is unchanged:
  a **later** change that grows an idle row beyond the margin fails the ratchet
  as before. Nothing else is waived.
