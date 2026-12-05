# Benchmarks

Measured resource use: the method, the numbers, and what each can and
cannot show. Some rows are not like-for-like; each place is marked.
scoot's own tiers on real hardware (dumb buffers + pixman vs GPU scanout on
an Apple M2) are in [`Asahi.md`](../../Asahi.md) Test 4, summarised in
[backends](https://www.scoot.sh/scoot/backends.md#which-renderer-draws-the-frames).

- [Whole-desktop idle cost on the Asahi M2: scoot vs niri vs Hyprland vs GNOME vs KDE Plasma (2026-10-05)](#whole-desktop-idle-cost-on-the-asahi-m2-scoot-vs-niri-vs-hyprland-vs-gnome-vs-kde-plasma-2026-10-05)
- [scoot vs niri on a real GPU, nested and `--tty` (2026-09-25)](#scoot-vs-niri-on-a-real-gpu-nested-and---tty-2026-09-25)
- [scoot vs niri, nested on the dev VM (2026-09-24)](#scoot-vs-niri-nested-on-the-dev-vm-2026-09-24)

## Whole-desktop idle cost on the Asahi M2: scoot vs niri vs Hyprland vs GNOME vs KDE Plasma (2026-10-05)

What each desktop costs at rest, set up the way its own project recommends.
scoot's compositor is the lightest of the five (75.6 MB PSS with the
wallpaper up, against niri's 83, Hyprland's 128, KWin's 126 and
gnome-shell's ~160) and scootbar is 7–9x lighter than waybar. scoot's
session used the most CPU (0.60% of a core), and 35 of its 36 ticks were
the session's 1 s poll and the user-manager round trips it caused
([idle-poll](https://linear.app/yackey-labs/issue/YAC-852)); without it
the session is ~0.03%, the lightest.

### What ran

| | |
|---|---|
| Machine | Apple MacBook Air M2 under Asahi Linux (NixOS 26.11pre-git, kernel 7.1.13, Mesa 26.2.2 `asahi`), eDP-1 + DP-1 connected as found, panel at 100% (509/509) for every round, volume 100%, Wi-Fi as is |
| scoot | 0.1.0, origin/main at `5f96802` (a `path:` input of a throwaway wrapper flake, so the tree is pinned by construction), desktop profile `programs.scoot.desktop.enable = true`, `look = "moonrise"` (idle/lock, notifications, keymap, bar, wallpaper; clipboard slot off) |
| niri | 26.04 (`programs.niri.enable`) + its wiki's [Important software](https://github.com/YaLTeR/niri/wiki/Important-software) (mako, xdg-desktop-portal-gtk + xdg-desktop-portal-gnome + gnome-keyring, an auth agent, xwayland-satellite) and [Getting Started](https://github.com/YaLTeR/niri/wiki/Getting-Started) defaults (waybar 0.15.0 spawned, animations on, alacritty/fuzzel/swaylock defaults noted, foot used for the measurement) |
| Hyprland | 0.56.2 (`programs.hyprland.enable`, uwsm off — plain `start-hyprland`, the upstream default) + its wiki's [Must have](https://wiki.hypr.land/Useful-Utilities/Must-have/) (mako, PipeWire, xdg-desktop-portal-hyprland, hyprpolkitagent 0.1.3, Qt 5+6 Wayland, fonts) + the wiki's [status-bar example](https://wiki.hypr.land/Useful-Utilities/Status-bars/) (waybar) + hyprpaper/hypridle/hyprlock |
| GNOME | `services.desktopManager.gnome.enable` defaults (gnome-session 50.1, gnome-shell + mutter 50.4) |
| KDE Plasma | `services.desktopManager.plasma6.enable` defaults (plasma-workspace 6.7.5, kwin 6.7.5) |

Matched everywhere: the moonrise wallpaper in fill mode, foot 1.28.0 with
one idle shell, a bar with workspaces, clock, network, volume and battery
(scootbar; waybar under niri and Hyprland; the stock shells elsewhere), DP-1
at scale 1.0, idle notification daemons, PipeWire + WirePlumber + rtkit,
and idle policy of dim 2 min, lock 4 min, screens off 5 min where it could
be set. Deviations: eDP-1 at 1.5 except Hyprland (1.6) and GNOME (1.667),
which would not take 1.5; scoot's bar without the moonrise example's exec
pollers; swaylock under niri and Hyprland.

### Method

One wrapper flake provided all five sessions behind greetd. Per desktop, 3
rounds: log in, open one foot, settle 170 s (so the 240 s lock never fires),
sample 60 s as root: per-process utime+stime from `/proc/<pid>/stat`,
voluntary and involuntary switches from `status`, PSS and RSS from
`smaps_rollup`. Home state was reset between desktops, and every round was
audited for processes left from the last. Reported: median and range.

### Results

Whole-session totals (uid 1001 including the user manager, one idle foot,
and every daemon the session runs): median of 3 rounds, range in brackets.
CPU is ticks per 60 s at `_SC_CLK_TCK` = 100 (36 ticks = 0.60% of a core);
wakeups are voluntary context switches per 60 s.

| desktop | CPU ticks | % of a core | wakeups | PSS | RSS |
|---|---|---|---|---|---|
| scoot | 36 [35–37] | 0.60 | 470 [458–477] | 197 MB [197–203] (no wallpaper drawn; ~209 with it up) | 331 MB [331–359] |
| niri | 3 [3–6] | 0.05 | 184 [179–185] | 443 MB (range not recorded) | 938 MB [937–938] |
| Hyprland | 24 [21–25] | 0.40 | 1173 [1170–1205] | 385 MB [384–385] | 693 MB [692–693] |
| GNOME | 32 [23–33] | 0.53 | 295 [190–320] | 657 MB [656–662] | 1563 MB [1562–1569] |
| KDE Plasma | 10 [9–11] | 0.17 | 213 [154–384] | 764 MB [760–772] | 1752 MB [1748–1785] |

Per-role medians (ticks / wakeups per 60 s / PSS; one idle foot everywhere):

| role | scoot | niri | Hyprland | GNOME | KDE |
|---|---|---|---|---|---|
| compositor | 1 / 18 / 63.6 MB (no wallpaper drawn; 75.6–75.9 with it up) | 2 / 85 / 83 MB | 1 / 235 / 128.5 MB | 27 / 58–97 / ~160 MB | 1 / 18–60 / 126–132 MB |
| bar / shell | 0 / 39 / 4.6 MB (scootbar) | 1–2 / 66 / 34.4 MB (waybar) | 1 / 66 / 42 MB (waybar) | in-shell | 6–7 / 93–135 / 266–271 MB (plasmashell) |
| wallpaper | 0 / 0 / 2.1–14.7 MB (scootbg: 2.1 with no wallpaper drawn, 14.7 with it up) | 0 / 0 / 2.0 MB (swaybg) | 0–1 / 20 / 40.5 MB (hyprpaper) | in-shell | in-shell |
| notifications | 0 / 0 / 3.7 MB (mako) | 0 / 0 / 7.4 MB (mako) | 0 / 0 / 3.2 MB (mako) | in-shell | in-shell |
| idle / lock | 0 / 0 / ~1 MB (swayidle) | 0 / 0 / ~1 MB | 0 / 0 / ~1 MB | 2–3 / 44–104 / 2.4 MB (gsd-power) | 1 / 2 / 19 MB (powerdevil) |
| portals | on-demand (0 at sample) | 0 / ~5 / 52 MB (always on) | on-demand (0 at sample) | 0 / 3 / 44 MB | 1 / 7 / 44 MB |
| polkit agent | — (profile has none yet) | 0 / 0 / 26 MB | 0 / 0 / 27 MB | in-shell | 0 / 0–1 / 14 MB |
| audio (PipeWire etc.) | 0 / ~0 / ~44 MB | 0 / ~0 / ~42 MB | 0 / ~0 / ~40 MB | 0 / ~0 / ~40 MB | 0 / ~0 / ~43 MB |
| terminal (foot+bash) | 0 / ~0 / 26–29 MB | 0 / ~0 / 19 MB | 0 / 45 / 25–26 MB | 0 / ~0 / 14 MB | 0 / ~0 / 20–21 MB |
| XWayland | — (off by default) | 0 / 0 / 46 MB | 0 / 0 / 41 MB | 0 / 0 / 77 MB | 0 / 0 / 40 MB |
| session plumbing | 35 / ~410 / 46–51 MB | 0 / ~27 / 110 MB | 22 / ~810 / 32 MB | 0–5 / 126–259 / 262 MB | 1 / 34–180 / 103–110 MB |

Notes:

- scoot's bar idles at 4.6 MB against waybar's 34–42 MB with slightly fewer
  wakeups; the bar wakes only when its text changes
  ([second-wakeups](https://linear.app/yackey-labs/issue/YAC-1066)).
- With the wallpaper up scootbg holds its output-sized buffer (~12 MB PSS
  here) where swaybg drops client buffers after upload
  ([image-retention](https://linear.app/yackey-labs/issue/YAC-1098)).
- The 17 MB `[stack]` row in the mapping split was a classifier artifact (a
  client shm buffer); live `[stack]` is 128 kB
  ([compositor-stack-pss](https://linear.app/yackey-labs/issue/YAC-574)).
- The ~15 MB `kunifiedpush-distributor` came with Plasma installed
  system-wide, not with the scoot profile
  ([kunifiedpush-sessions](https://linear.app/yackey-labs/issue/YAC-685)).
- Power (screens at 509, 120 s average while discharging): scoot 9.73 W,
  niri 9.67 W, within what the method resolves. The 80% charge limit left
  no discharge window for the other three.

### What these numbers do not show

- foot's PSS is not comparable across desktops: window geometry was not
  controlled.
- The endpoint-diff sampler misses processes that live entirely inside the
  window.
- GNOME's settle has a long tail; its medians are corroborated by a 300 s
  sample.
- Totals include what each desktop gives you (settings, indexers, online
  accounts, XWayland); bytes alone punish the fuller desktops for features
  scoot lacks.

## scoot vs niri on a real GPU, nested and `--tty` (2026-09-25)

Both compositors' GLES paths on an Apple M2 under Asahi Linux (Mesa 26.2.2
`asahi`), nested and owning the real panel over `--tty`. The full method is
[`Asahi.md`](../../Asahi.md) Test 9. scoot `main` at `e1dce6f`; niri 26.04
from nixpkgs. CPU is the compositor's process total (`/proc/PID/stat`), ms.

### Summary

- **With a real GPU, scoot's GPU tier used the least total CPU for relayout
  and pointer motion on the panel**: 2.7% of a core on a relayout storm
  against niri's 4.6–4.9%, 9.2–9.6% under pointer motion against 22–23.5%.
  These are totals, not like-for-like work: `--tty` has no frame counts, and
  nested niri draws about three frames per relayout action to scoot's one.
- **pixman is the wrong choice with a GPU**: 7.1 ms per animated frame
  nested against niri's 2.4, and 44% of a core for relayout on the panel.
  It stays the right default without one.
- **Per animated frame, scoot-gles on the read-back path matches niri**
  (2.47 ms against 2.35).
- **Idle**: neither scoot tier woke in 20 s; niri woke 65–74 times on the
  panel. Memory with three terminals on the panel: 94 MB (pixman), 102 MB
  (GLES), 127 MB (niri).
- **Screenshots** over each compositor's IPC: 20–25 ms of CPU per 2560x1600
  capture on scoot-gpu, 27–32 on pixman, 41–44 on niri; through `grim`, all
  12–15 ms.

### Nested (cage with GLES as the host, 1600x1000, three rounds, medians)

| scene | scoot-pixman | scoot-gles (read-back) | scoot-gles (dma-buf, `gpu-scanout`) | niri, anim off | niri, anim on |
|---|---|---|---|---|---|
| idle 20 s | 0 | 0 | 0 | 10 | 0 |
| pointer, 1200 events | 90 | 100 | 100 | 750 | 760 |
| relayout, 200 actions | 1760 | 510 | 250 | 580 | 630 |
| shot-ipc, 10 | 100 | 80 | 80 | 160 | 160 |
| shot-grim, 10 | 50 | 30 | 40 | 40 | 40 |
| animate 10 s | 2940 | 1270 | 820 | 1290 | 1270 |
| ms per relayout frame (DIAG) | 8.78 | 2.53 | not run | 0.94 | 1.01 |
| ms per animated frame (DIAG) | 7.10 (41/s) | 2.47 (51/s) | not run | 2.38 (54/s) | 2.35 (54/s) |

As on the VM, nested scoot presents no frames for pointer motion because
the host draws the pointer, while niri redraws (628 frames, 1.2 ms each).

### `--tty` on the real panel (2560x1600, scale 1.5 on both, two rounds)

Each cell is round 1, then round 2. `t9b.sh` ran its scenes back to back, with no idle wait between them.

| scene | scoot-pixman | scoot-gpu | niri, anim off | niri, anim on |
|---|---|---|---|---|
| idle 20 s | 0, 0 | 0, 0 | 0, 10 | 0, 0 |
| relayout 10 s | 4390, 4350 | 270, 270 | 470, 460 | 490, 470 |
| pointer 10 s (ydotool) | 3470, 3160 | 960, 920 | 2210, 2220 | 2210, 2350 |
| shot-ipc, 10 | 270, 320 | 200, 250 | 420, 440 | 410, 430 |
| shot-grim, 10 | 150, 150 | 120, 120 | 140, 130 | 120, 130 |

The pointer row is CPU per second at whatever rate ydotool's
one-fork-per-event loop reached. scoot-pixman took about a third fewer
wakeups there, which suggests it served fewer events. **Not measured:**
input-to-present latency, and frame counts on `--tty`.

## scoot vs niri, nested on the dev VM (2026-09-24)

The cost of running each on the same workload, on the dev VM, where niri
could run only nested and every GLES row (niri's and scoot's
`--renderer gles`) rasterises on llvmpipe. Nothing here is a claim about
real hardware; the real-GPU half is the section above. niri is a much
fuller compositor, and some of its footprint pays for features scoot lacks.

### Summary

- **Without a GPU**, scoot's default pixman renderer is far cheaper than
  niri's only option, software GLES: 1.9–2.5 ms of CPU per presented frame
  against 14–16 ms, 49 MB RSS with three terminals against 185 MB, first
  frame 27 ms after start against 113 ms, and no idle wakeups against ~3 a
  second.
- **On the same GL stack (llvmpipe), niri is the more efficient renderer**:
  14.2 ms per relayout frame against scoot-gles's 20.5, and more frames to
  an animating client (54/s against 43). The scoot-gles memory growth per
  screenshot in the table below was a bug, since
  [fixed](https://linear.app/yackey-labs/issue/YAC-649); the other rows are
  unaffected.
- **Part of scoot's lower totals is less work**: nested, scoot draws no
  pointer of its own, while niri composites its pointer into every frame.
- **Screenshots**: over its own IPC scoot took 11 ms wall and 9 ms CPU
  against niri's 34 and 44 (niri also copies to the clipboard and tries a
  notification); through `grim` niri was faster (43 ms against 56), since
  scoot holds a `grim` capture until its next frame tick.

### What ran

| | |
|---|---|
| Machine | the dev VM (`vm/`): NixOS aarch64 under QEMU on an Apple-silicon Mac, 4 vCPUs, 3.9 GB RAM, kernel 6.18.50, virtio-gpu with no 3D |
| scoot | `main` at `fe41921`, `cargo build --release -p scoot -p scootctl` under the repo's own release profile (fat LTO, `codegen-units = 1`), built on the VM with `CARGO_BUILD_JOBS=1`, peak RSS 1.66 GB. Binary sha256 `e6e30f71…dbc65`, 5,854,232 bytes. |
| niri | 26.04 from nixpkgs (`/nix/store/ww71z668r7kprqxwncl8xhsyjg6sxgr7-niri-26.04`), built by nixpkgs from niri's own release profile (thin LTO, `overflow-checks = true`, line-table debuginfo; see the caveats) |
| Host | cage 0.3.1 (wlroots), headless backend, **pixman** renderer, run with `-d` (see below), one 1600x1000 output at scale 1 and 60 Hz |
| Clients | foot 1.28.0 with an empty config, grim 1.5.0 |
| GLES | Mesa 26.2.2 llvmpipe (LLVM 21.1.8). scoot-gles's log names it. niri's logs from these runs do not: niri's default log filter hides Smithay's "GL Renderer" line. llvmpipe is inferred for niri because the VM has no other GL driver (its EGL probe of virtio-gpu fails, and a later niri run with the renderer logged named llvmpipe). The harness now logs it for niri too. |

Four variants in rotating order for three rounds, each in a fresh session:
scoot-pixman (`scoot --nested --width 1600 --height 1000`, no config),
scoot-gles (the same with `--renderer gles`), niri-off
([`scripts/niri-ab/niri-anim-off.kdl`](../../scripts/niri-ab/niri-anim-off.kdl):
scoot's gaps, column width and ring as far as niri allows, animations off)
and niri-on (the same with niri's default animations). Each session starts
three `foot`s, then runs six scenes, each after the compositor goes idle:

| Scene | What happens |
|---|---|
| idle | 20 s with nothing happening |
| pointer | 1200 absolute pointer motions at 120 Hz for 10 s, alternating between two points in two different windows. They are injected into the **host** by one persistent `zwlr_virtual_pointer_v1` device ([`scripts/niri-ab/vptr`](../../scripts/niri-ab/vptr)), so both compositors get the same `wl_pointer` events from the same source. |
| relayout | 200 layout actions at 20 a second, cycling focus left, left, right, right, then move column left and right, through each compositor's own IPC client |
| shot-ipc | 10 captures through each compositor's own screenshot path, 200 ms apart, pointer omitted |
| shot-grim | 10 captures by `grim` against the nested session, 200 ms apart |
| animate | a fourth `foot` prints a line about every 16 ms for 10 s |

A second pass (`DIAG=1`) logs the host's protocol traffic to count frames
and time the first one; no CPU number comes from it.

### Results

Medians of three rounds, range in brackets. "cpu ms" sums
`/proc/PID/task/*/schedstat` over threads alive at both ends; "process ms"
is `/proc/PID/stat`'s utime+stime and keeps exited threads. They agree
within a tick except niri's IPC screenshots, encoded on a short-lived
thread (marked †: use "process ms"). Clients, IPC clients and the host are
not counted.

#### CPU per scene

| scene | variant | cpu ms | process ms | cpu % of a core | wakeups/s | µs per event | frames/s (DIAG) |
|---|---|---|---|---|---|---|---|
| idle (20 s) | scoot-pixman | 0.0 [0.0–0.0] | 0 | 0.0 | 0.0 [0.0–0.0] | – | 0 |
| | scoot-gles | 0.0 [0.0–0.0] | 0 | 0.0 | 0.0 [0.0–0.0] | – | 0 |
| | niri-off | 6.9 [6.9–6.9] | 10 [10–10] | 0.0 | 3.1 [3.1–3.1] | – | 0 |
| | niri-on | 6.8 [6.6–6.9] | 10 [10–20] | 0.0 | 3.1 [3.1–3.1] | – | 0 |
| pointer (1200 events) | scoot-pixman | 82.8 [82.2–84.3] | 80 [70–90] | 0.8 | 228 [228–228] | 69 [68–70] | 0 |
| | scoot-gles | 93.8 [91.9–96.8] | 100 [100–100] | 0.9 | 229 [228–229] | 78 [77–81] | 0 |
| | niri-off | 9625 [9577–9628] | 9630 [9580–9630] | 91.5 | 1586 [1584–1594] | 8021 [7980–8023] | 56.5 |
| | niri-on | 9664 [9568–9736] | 9660 [9560–9740] | 91.9 | 1589 [1588–1591] | 8053 [7973–8114] | 56.7 |
| relayout (200 actions) | scoot-pixman | 375 [370–379] | 380 [360–380] | 3.7 | 95 [94–95] | 1875 [1850–1895] | 20.0 |
| | scoot-gles | 4119 [4104–4213] | 4110 [4100–4220] | 41.1 | 522 [521–522] | 20595 [20521–21065] | 20.1 |
| | niri-off | 8454 [8407–8496] | 8450 [8400–8490] | 84.2 | 1633 [1615–1640] | 42484 [42248–42694] | 59.3 |
| | niri-on | 8520 [8380–8562] | 8520 [8380–8570] | 85.0 | 1949 [1947–1955] | 43025 [42322–43032] | 59.3 |
| shot-ipc (10) | scoot-pixman | 83.3 [82.1–86.5] | 90 [90–90] | 3.7 | 22 [22–23] | 8332 [8207–8645] | 0 |
| | scoot-gles | 59.8 [58.3–59.9] | 60 [50–60] | 2.7 | 18 [18–18] | 5977 [5835–5987] | 0 |
| | niri-off | 352 [342–360] † | **440 [420–450]** | 17.9 (process) | 133 [130–136] † | **44000** (process) | 0 |
| | niri-on | 349 [347–361] † | **440 [440–450]** | 17.9 (process) | 133 [128–134] † | **44000** (process) | 0 |
| shot-grim (10) | scoot-pixman | 41.5 [40.5–41.9] | 40 [30–40] | 1.6 | 26 [26–26] | 4146 [4050–4193] | 0 |
| | scoot-gles | 47.1 [44.7–48.6] | 50 [40–50] | 1.8 | 26 [26–26] | 4708 [4471–4860] | 0 |
| | niri-off | 314 [311–314] | 320 [310–320] | 12.4 | 112 [105–115] | 31389 [31121–31428] | 0 |
| | niri-on | 299 [296–315] | 300 [290–310] | 11.9 | 110 [108–113] | 29911 [29578–31464] | 0 |
| animate (10 s) | scoot-pixman | 1226 [1215–1263] | 1230 [1210–1270] | 12.2 | 151 [151–151] | – | 49.8 |
| | scoot-gles | 7892 [7753–7893] | 7880 [7750–7890] | 78.8 | 1010 [1002–1021] | – | 43.0 |
| | niri-off | 8020 [7935–8051] | 8020 [7920–8060] | 80.1 | 1688 [1686–1693] | – | 54.1 |
| | niri-on | 8030 [8029–8038] | 8030 [8020–8040] | 80.2 | 1684 [1681–1690] | – | 54.1 |

#### CPU per presented frame

Main-pass CPU median divided by DIAG-pass frame median (a ratio of
medians).

| scene | scoot-pixman | scoot-gles | niri-off | niri-on |
|---|---|---|---|---|
| pointer | no frames | no frames | 16.20 ms (594 frames) | 16.21 ms (596) |
| relayout | 1.87 ms (201 frames) | 20.49 ms (201) | 14.16 ms (597) | 14.34 ms (594) |
| animate | 2.46 ms (499 frames) | 18.35 ms (430) | 14.82 ms (541) | 14.81 ms (542) |

#### Memory

`/proc/PID/smaps_rollup` in MB; Pss shmem is Pss − anon − file (for
scoot-pixman, mostly the clients' `wl_shm` buffers). About 72–76 MB of both
scoot-gles's and niri's Pss is file-backed Mesa and LLVM. The scoot-gles
jump after screenshots predates the fix noted above.

| when | variant | Rss | Pss | Pss anon | Pss file | Pss shmem | threads |
|---|---|---|---|---|---|---|---|
| empty session | scoot-pixman | 29.1 | 26.0 | 13.9 | 5.9 | 6.3 | 1 |
| | scoot-gles | 122.5 | 118.9 | 39.9 | 72.7 | 6.3 | 10 |
| | niri-off | 165.5 | 142.9 | 54.7 | 75.7 | 12.5 | 16 |
| | niri-on | 165.5 | 142.9 | 54.7 | 75.7 | 12.5 | 16 |
| three `foot`s | scoot-pixman | 48.8 | 38.6 | 14.0 | 5.8 | 18.8 | 1 |
| | scoot-gles | 148.8 | 140.9 | 52.8 | 72.3 | 15.8 | 10 |
| | niri-off | 185.3 | 155.5 | 63.7 [63.6–63.8] | 74.4 | 17.4 | 16 |
| | niri-on | 185.6 | 155.8 | 64.1 | 74.3 | 17.4 | 16 |
| after 20 screenshots | scoot-pixman | 61.7 | 48.3 | 20.4 | 5.9 | 22.0 | 3 |
| | scoot-gles | **283.6** | 274.0 | **184.2** | 72.4 | 17.4 | 12 |
| | niri-off | 217.9 [205.4–218.0] | 205.9 [193.5–206.1] | 89.6 [77.2–89.8] | 92.6 | 23.7 | 17 |
| | niri-on | 212.9 | 201.0 | 84.7 | 92.6 | 23.7 | 17 |
| end (after animate) | scoot-pixman | 68.0 | 51.4 | 20.4 | 5.8 | 25.2 | 3 |
| | scoot-gles | 289.8 | 277.0 | 184.2 | 72.3 | 20.6 | 12 |
| | niri-off | 208.6 [208.6–214.7] | 193.4 [193.2–199.4] | 74.1 [74.0–80.2] | 92.4 | 26.8 | 17 |
| | niri-on | 219.2 | 203.9 | 84.7 | 92.3 | 26.8 | 17 |

#### Startup

Milliseconds from `exec` of the compositor.

| variant | IPC answering | first frame committed to the host (DIAG) |
|---|---|---|
| scoot-pixman | 15.6 [6.7–17.4] | 27.1 [24.8–27.2] |
| scoot-gles | 41.7 [41.1–47.2] | 62.8 [62.4–63.2] |
| niri-off | 112.7 [111.8–114.6] | 112.9 [111.5–114.7] |
| niri-on | 114.6 [113.7–123.9] | 111.6 [109.7–112.8] |

#### Screenshot latency

Wall milliseconds per capture, across all 30 captures of each kind, from
the start of the client command to a complete PNG on disk.

| variant | own IPC | PNG bytes | grim | PNG bytes |
|---|---|---|---|---|
| scoot-pixman | 11.3 [7.0–13.0] | 40,537 | 55.9 [50.1–58.0] | 10,240 |
| scoot-gles | 9.4 [8.7–10.4] | 40,537 | 56.1 [48.2–59.6] | 10,239 |
| niri-off | 34.3 [28.7–38.2] | 11,774 | 43.0 [35.4–44.6] | 10,225 |
| niri-on | 33.9 [29.8–38.1] | 11,775 | 42.6 [31.4–44.7] | 10,225 |

#### Binaries

| | scoot | niri |
|---|---|---|
| size | 5.85 MB (stripped by the release profile) | 35.4 MB as shipped by nixpkgs (not stripped); 23.4 MB stripped |
| shared libraries (`ldd`) | 22 | 59 |

scoot's list is libinput, libseat, libudev, libxkbcommon, pixman and their
dependencies. libEGL and libGLESv2 are loaded at runtime only under
`--renderer gles`, so `ldd` does not show them; the Pss-file column above
does. niri also links EGL, GBM, PipeWire, pango/cairo, fontconfig/freetype
and the X11 client libraries. Its runtime closure in the Nix store is 738 MB.

### What these numbers do not show

- **A VM and llvmpipe**: every GLES number is software rasterisation on 4
  vCPUs, nested, paced by the host's 60 Hz frame callbacks.
- **The pointer row compares different work**: niri re-renders its pointer
  57 times a second; scoot `--nested` only dispatches input.
- **Relayout uses two IPC clients** (`niri msg action` takes ~16 ms per call
  against 0.5 ms), and niri's 59.3 frames a second may just be the host's
  60 Hz cap.
- **The screenshot paths are not the same work**, and niri's latency is
  timed through a coarser polling loop.
- **The release profiles differ**: scoot fat LTO, `codegen-units = 1`; niri
  thin LTO with `overflow-checks` and line-table debuginfo.
- **The configs are close, not identical**: niri's ring takes its width out
  of the layout, scoot's sits in the gap.
- **`gpu-scanout` changes nothing nested on a pixman host** (no
  `linux-dmabuf`), so it was not run separately here.
- **Input-to-present latency was not measured.**
- **Keep niri's config on local disk**: on a 9p mount its file watcher adds
  ~55 wakeups a second.

### Reproducing

On a machine with `cage`, `wlr-randr`, `foot` and `grim` on `PATH`:

```sh
cargo build --release -p scoot -p scootctl
cargo build --release --manifest-path scripts/niri-ab/vptr/Cargo.toml --target-dir /tmp/vptr
NIRI=$(nix build --no-link --print-out-paths nixpkgs#niri)/bin/niri
common="SCOOT=$PWD/target/release/scoot SCOOTCTL=$PWD/target/release/scootctl NIRI=$NIRI VPTR=/tmp/vptr/release/nab-vptr"
env $common OUT=/tmp/niri-ab scripts/niri-ab-bench.sh
env $common OUT=/tmp/niri-ab-diag DIAG=1 scripts/niri-ab-bench.sh
scripts/niri-ab/summarize.sh /tmp/niri-ab /tmp/niri-ab-diag
```

About 16 minutes per pass at the defaults. Keep `OUT` on a local disk.

