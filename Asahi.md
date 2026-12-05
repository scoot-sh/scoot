# Running scoot on Apple Silicon (Asahi Linux)

The runbook for the questions only a split render/display GPU can answer: AGX
renders, `apple,dcp` drives the connectors. Each test says what to run and
what to look for, then the current answer in one line. Full results, with
builds and raw logs, are in Linear:
[Asahi M2: hardware test results](https://linear.app/yackey-labs/document/asahi-m2-hardware-test-results-747ad136c18c). Rerun a test on another Apple
Silicon model, or when the code it covers changes.

## Why this machine

- **The DRM split.** The "GPU whose PCI parent has `boot_vga=1`" heuristic
  assumes the 3D GPU and the display controller are one DRM device. Under
  Asahi they are not, and there is no PCI GPU for the rule to match. scoot
  tries every DRM device on the seat, and `--gpu PATH` skips the search.
- **A real GPU.** The dev VM renders in software (llvmpipe), so nothing
  measured there says what GPU rendering, dma-buf layouts or direct scanout
  cost or do on hardware.

## Safety

Nothing here can strand you out of your own desktop:

- **Test 1 needs no VT.** It runs `--headless` inside your normal session;
  Ghostty still uses the real Asahi GL stack.
- **Test 2 may need no VT either**: if scoot is already your desktop
  session, the read-only listing in that section answers it from inside it.
- **Every `--tty` test takes a VT.** Under `--tty`, scoot binds
  `Ctrl+Alt+F1` through `Ctrl+Alt+F12` to VT switching after the config
  loads, and they win over any colliding config bind, so
  `Ctrl+Alt+F<your desktop's VT>` always gets you back.
- `Super+Shift+e` quits scoot (not `Super+Shift+q`, one slipped Shift from
  `Super+q`, close window).
- **Stay on the VT while measuring**: a compositor on an inactive VT is
  paused, and its numbers look spectacular for the wrong reason.
- **Set `SCOOT_SOCKET` per test instance** when scoot is your desktop. The
  default socket is the live session's, so a bare `scoot msg` reads and
  screenshots your real desktop, and the output looks plausible.
- **Strip ANSI escapes before grepping a log**:
  `sed 's/\x1b\[[0-9;]*m//g'`. A missing field in a log full of escapes
  reads like an answer.

## Build

```sh
git clone https://github.com/scoot-sh/scoot && cd scoot
nix build                      # -> ./result/bin/scoot
nix build .#scoot-gpu          # -> ./result-scoot-gpu/bin/scoot, with the gpu-scanout tier (Test 4)
mkdir -p /tmp/fx
```

Without Nix you need a Rust toolchain plus the compositor's system
dependencies (libseat, libinput, libxkbcommon, pixman, udev and friends);
`nix develop` provides them.

---

## Test 1 — Ghostty at `[output] scale = 1.5`

**Answer (2026-09-18): not reproducible.** Ghostty maps and draws at both
1.5 and 2.0 ([entry](https://linear.app/yackey-labs/issue/YAC-648)).

**The question.** Does Ghostty load at `scale = 1.5` on this machine? A
failure with a client-side EGL/GL error means the defect is not scoot's
scaling; a Wayland protocol error means it is a scoot bug.

```sh
printf '[output]\nscale = 1.5\n' > /tmp/fx/s15.toml
printf '[output]\nscale = 2.0\n' > /tmp/fx/s20.toml

ghostty --version                   # record this
```

Run at 1.5:

```sh
SCOOT_SOCKET=/tmp/fx/t15.sock WAYLAND_DEBUG=1 \
  ./result/bin/scoot --headless --width 1280 --height 800 \
  --config /tmp/fx/s15.toml \
  -- ghostty --gtk-single-instance=false -e sh -c "sleep 60" \
  > /tmp/fx/ghostty-1.5.log 2>&1 &

sleep 12
SCOOT_SOCKET=/tmp/fx/t15.sock ./result/bin/scoot msg windows
SCOOT_SOCKET=/tmp/fx/t15.sock ./result/bin/scoot msg screenshot --out /tmp/fx/g15.png
```

Then the same with `--config /tmp/fx/s20.toml` and a *different* socket
(`/tmp/fx/t20.sock`), writing `/tmp/fx/ghostty-2.0.log` and `/tmp/fx/g20.png`.

**Traps that have produced false results:**

- **A socket shared with the live session** (see Safety).
- **Too short a sleep.** GTK4/Ghostty need about 7 s to map under software
  GL; a 4–5 s wait reads as "no windows mapped".
- **A command that exits.** `ghostty -e true` closes before the poll and
  reads as "doesn't load" at every scale. Hence `-e sh -c "sleep 60"`.

**What to look for.** `msg windows` listing a Ghostty window and a
screenshot with drawn content means it loaded. If 1.5 fails, send the log
lines after the first `wl_surface.commit` and any EGL/GL error.

**`--nested` cannot test this**: scoot refuses output scaling there, because
the host owns the window's scale, so the client always sees
`preferred_scale(120)`. Only `--headless` and `--tty` can.

## Test 2 — which DRM device `--tty` drives

**Answer (2026-09-18): the automatic search finds `apple,dcp`; `--gpu` is
not needed** ([entry](https://linear.app/yackey-labs/issue/YAC-894)).

**The question.** Does the automatic search find the display controller on
Apple Silicon, and if not, does `--gpu` fix it?

First, from your normal desktop session, see what the split looks like:

```sh
ls -l /dev/dri/
for c in /sys/class/drm/card*; do
  printf '%s -> %s\n' "$c" "$(readlink -f "$c/device/driver")"
done
```

Then switch to a free VT (**Ctrl+Alt+F3**), log in, and run the **automatic**
search first — whether the fallback works here is the actual open question,
and `--gpu` would mask the answer:

```sh
cd ~/scoot
RUST_LOG=info ./result/bin/scoot --tty -- foot 2>&1 | tee /tmp/fx/tty-auto.log
```

If that fails, name the display controller explicitly (adjust the path from
the listing above):

```sh
RUST_LOG=info ./result/bin/scoot --tty --gpu /dev/dri/card1 -- foot 2>&1 \
  | tee /tmp/fx/tty-gpu.log
```

**What to look for in the log.**

- `drm: driving this device` — the winner, with its path. This is the line
  that answers the question.
- `drm: device unusable` — each rejected candidate and what it said. On a
  working fallback you should see the render node rejected and the display
  controller accepted.
- `Operation not supported (os error 95)` — the known failure signature of
  loading KMS resources from the render-only device.
- `Unable to become drm master, assuming unprivileged mode` — expected and
  harmless on every non-root `--tty` run on a modern kernel; not a failure.
- With `--gpu`, possibly `the chosen device is not in udev's list for this
  seat, so display changes on it will not be noticed`. That is a real
  tradeoff, not an error: hotplug is followed only for devices udev lists as
  GPUs on this seat, so naming one outside that list costs Test 3.

`--gpu PATH` replaces the search with exactly that device; it still has to
open through the session and pass the same KMS probe.

**Once you know the right device, stop retyping it.** `~/.config/scoot/config.toml`:

```toml
[tty]
gpu = "/dev/dri/card1"
```

`--gpu` wins when both name one. A wrong path is a startup error naming the
key, never a silent fallback; an empty `gpu = ""` is an error on every
backend, and a set value is ignored with a warning outside `--tty`.

---

## Test 3 — connector fallback on a real unplug (issue #48)

**Answer (2026-09-25): both monitors are driven at once on both tiers, and a
physical DP-1 unplug and replug removes and re-adds its output.** Falling
back onto a *different* connector has run on the dev VM
([record](https://linear.app/yackey-labs/issue/YAC-896)).

**Needs** an external display on USB-C (DP alt mode): check for a second
`card2-*` connector after plugging it in; none means an Asahi DCP limit to
establish before blaming scoot. It also needs the `--tty` seat: if scoot is
your desktop session, that session is the one to test.

With scoot running under `--tty` and both displays plugged in, unplug the
one scoot is driving. Expected: the output is removed and its windows are
adopted, and scoot keeps running rather than black-screening. Capture the
log with `tee`, and note which connector it started on (`scoot msg outputs`
names it).

## Test 4 — CPU vs GPU rendering, on a GPU that is actually a GPU

**Answer (2026-09-21): scanout comes up on the split topology and costs 4–5x
less CPU than the CPU tier** ([entry](https://linear.app/yackey-labs/issue/YAC-659)).
`scripts/asahi-test4.sh` runs the whole test and writes its own report.

**The question.** On the dev VM's software rasteriser, GLES with read-back
costs 18–31x pixman and GPU scanout ~1.5x. What do they cost on a real GPU?
Needs a `gpu-scanout` build (`nix build .#scoot-gpu`) and the `--tty` seat.
If scanout does not come up at all, that matters more than any timing.

### The metrics that matter, in order

FPS is the wrong headline number: scoot renders on damage, so frame rate
mostly measures what clients asked for.

1. **Idle CPU.** Sample jiffies over a fixed window with nothing moving:

   ```sh
   pid=$(pgrep -x scoot); read -r a b < <(awk '{print $14, $15}' /proc/$pid/stat)
   sleep 10
   read -r c d < <(awk '{print $14, $15}' /proc/$pid/stat)
   echo "jiffies over 10s: $(( (c-a) + (d-b) ))"
   ```
2. **Frame cost under damage.** One window scrolling, then several.
3. **Memory.** `grep VmRSS /proc/$pid/status`; a GBM swapchain is three
   buffers at panel resolution.
4. **Power**, if you care about the laptop: scanout may cut CPU wakeups
   and raise GPU draw.

### Method

Alternate the two tiers, at least four rounds each, and report medians with
the spread, not a best-of: a single A/B pair once read as a 70% regression
that was noise.

```sh
# tier A: CPU, the default
scoot --tty -- foot
# tier B: GPU scanout
scoot --tty --renderer gles -- foot        # gpu-scanout build
```

Confirm the tier before trusting a number: the startup line says
`scanout="gpu"` or `scanout="dumb"`, and `--renderer gles` without the
feature keeps pixman with a warning. A missing `scanout=` field means the
grep failed (strip escapes first), not that you are on the dumb tier.

## Test 5 — does a fullscreen video go direct on a real GPU

**Answer (2026-09-25): yes once the pointer is hidden**: mpv goes direct
with ~60% less compositor CPU. `apple,dcp` has no cursor plane, so a
visible pointer ruled out every attempt until Test 17
([entry](https://linear.app/yackey-labs/issue/YAC-656)). Planes: 1 primary,
1 overlay (2 on kernel 7.1.13), 0 cursor.

**The question.** Does a real GL client's buffer, allocated by Mesa on the
AGX render node, import onto `apple,dcp` and go direct when the window is
fullscreen, and what does it save? Same VT and build as Test 4:

```sh
mkdir -p /tmp/fx
RUST_LOG=info,scoot=debug,smithay::backend::drm::compositor=trace \
  ./result-scoot-gpu/bin/scoot --tty --renderer gles \
  > /tmp/fx/t5.log 2>&1 &
# a GL client, fullscreen, drawing continuously -- any of:
WAYLAND_DISPLAY=wayland-1 mpv --fs --vo=gpu --gpu-context=wayland --loop some-video.mkv &
WAYLAND_DISPLAY=wayland-1 glmark2-wayland --fullscreen --run-forever &
sleep 10
sudo cat /sys/kernel/debug/dri/*/state > /tmp/fx/t5-kms-fullscreen.txt
scootctl screenshot --out /tmp/fx/t5-fs.png
scootctl action toggle-fullscreen; sleep 5          # the same client, tiled
sudo cat /sys/kernel/debug/dri/*/state > /tmp/fx/t5-kms-tiled.txt
scootctl action toggle-fullscreen; sleep 5
# quit scoot (Super+Shift+e), then:
sed 's/\x1b\[[0-9;]*m//g' /tmp/fx/t5.log > /tmp/fx/t5.clean.log
grep -o 'testing direct scan-out .* on plane::Handle([0-9]*)' /tmp/fx/t5.clean.log | grep -o 'plane::Handle([0-9]*)' | sort | uniq -c
grep -o 'successfully assigned element .* to plane::Handle([0-9]*)' /tmp/fx/t5.clean.log | grep -o 'plane::Handle([0-9]*)' | sort | uniq -c
grep 'eligibility changed\|Testing Formats' /tmp/fx/t5.clean.log | head
grep -o 'failed to assign element[^,]*\|skipping direct scan-out[^,]*\|could not import[^,]*' /tmp/fx/t5.clean.log | sort | uniq -c | head
```

The counts above are per plane handle. The primary is the plane that, in
`t5-kms-tiled.txt`, shows a scoot-allocated fb whose `crtc-pos` is the
whole mode (`2560x1600+0+0`); `plane[N]` there is `plane::Handle(N)` here.

What each answer means:

- `eligibility changed ... to=Eligible`, `testing direct scan-out` and
  `successfully assigned` lines on the primary's handle, and the primary in
  `t5-kms-fullscreen.txt` on an fb that is not one of the tiled run's:
  **direct scanout works here.** The screenshot should show the video
  frame, not a stale one.
- `Eligible`, `testing direct scan-out` on the primary, but no
  `successfully assigned`, with `test failed` / `format ... not supported` /
  import failures: the client's buffer cannot be scanned out by
  `apple,dcp` (the import across the AGX→DCP split, or the plane refusing
  `LINEAR` or that size). Send the lines -- that is the next ticket. (A
  `no cached fb, exporting new fb` line is *not* a failure: Smithay prints
  it for every buffer's first, successful export too.)
- `Eligible` but **no** `testing direct scan-out` on the primary at all: the
  frame was allowed but Smithay never tried. Over the default (non-black)
  background it only tries a window that is opaque edge to edge; a client
  whose buffer has an alpha channel and sets no opaque region is not, and
  composites every frame. Worth knowing which client that was -- mpv and
  games usually are opaque, but not all.
- No `Eligible` at all: the window was not covering the output (check the
  client really went fullscreen), or something stayed above it.

`wayland-1` is whatever socket the log's `scoot is up` line names. If it
does go direct, a CPU comparison is worth one more minute: the same client
fullscreen vs tiled (toggle as above), twice each, alternating, sampling the
compositor for 10 s each time --

```sh
p=$(pgrep -x scoot); a=$(awk '{print $14+$15}' /proc/$p/stat); sleep 10
b=$(awk '{print $14+$15}' /proc/$p/stat); echo "jiffies/10s: $((b-a))"
```

## Test 6 — the GLES tier's dma-buf formats, and what GPU clients do with them

**Answer (2026-09-25): 162 pairs (54 formats x tiled-compressed, tiled and
`LINEAR`); GL clients pick compressed, and Mesa follows the scanout tranche
to `LINEAR`.** mpv's `dmabuf-wayland` cannot run here (no hardware decoder:
the AVD firmware is missing)
([entry](https://linear.app/yackey-labs/issue/YAC-650),
[scanout tranche](https://linear.app/yackey-labs/issue/YAC-657)).

**The question.** Under `--renderer gles` the `zwp_linux_dmabuf_v1` feedback
is the GPU driver's whole import set. What does AGX offer, does a GL client
allocate a non-`LINEAR` layout, does a video player hand over `NV12`, and
does a fullscreen client follow the scanout tranche?

**Part A — the advertised table, both GLES tiers.** The offscreen tier needs
no VT; the `--tty` tier does.

```sh
mkdir -p /tmp/fx
# offscreen GLES (headless: no window appears; scoot keeps running after
# the command exits, hence the kill)
RUST_LOG=scoot=debug ./result-scoot-gpu/bin/scoot --headless --renderer gles \
  -- sh -c 'wayland-info -i zwp_linux_dmabuf_v1 > /tmp/fx/t6-table-headless.txt' \
  > /tmp/fx/t6-headless.log 2>&1 &
sleep 5; kill %1
# GPU scanout tier, from a VT
RUST_LOG=scoot=debug ./result-scoot-gpu/bin/scoot --tty --renderer gles \
  -- sh -c 'wayland-info -i zwp_linux_dmabuf_v1 > /tmp/fx/t6-table-tty.txt' \
  > /tmp/fx/t6-tty.log 2>&1 &
sleep 8; kill %%
sed -i 's/\x1b\[[0-9;]*m//g' /tmp/fx/t6-*.log
grep 'dmabuf feedback' /tmp/fx/t6-*.log
grep -c '= ' /tmp/fx/t6-table-*.txt              # pairs per tier
grep -v LINEAR /tmp/fx/t6-table-headless.txt | head -20   # the non-linear layouts
grep -E "NV12|P010" /tmp/fx/t6-table-*.txt
```

(`wayland-info` is in `nixpkgs#wayland-utils`.) Expected: a `pairs=` count
well above 57 with Apple-vendor modifiers under `grep -v LINEAR`. `pairs=2`
means the driver answered no modifier query. The two tiers' tables
differing is worth a line on its own.

**Part B — a GL client and a video player, on the `--tty` tier.**

```sh
RUST_LOG=info,scoot=debug ./result-scoot-gpu/bin/scoot --tty --renderer gles \
  > /tmp/fx/t6b.log 2>&1 &
# which modifier does Mesa pick from the new table?
WAYLAND_DISPLAY=wayland-1 WAYLAND_DEBUG=1 es2gears_wayland 2> /tmp/fx/t6-gears.trace &
sleep 5; scootctl screenshot --out /tmp/fx/t6-gears.png; kill %2
grep -m3 'zwp_linux_buffer_params_v1.*add(' /tmp/fx/t6-gears.trace   # last two args: modifier hi, lo
grep -c 'create_pool(' /tmp/fx/t6-gears.trace                        # >0 means it fell back to wl_shm
# a video player handing over dma-bufs (hardware decode if this machine has one)
WAYLAND_DISPLAY=wayland-1 mpv --fs --vo=dmabuf-wayland --hwdec=auto --msg-level=all=v \
  --loop some-video.mkv > /tmp/fx/t6-mpv.log 2>&1 &
sleep 10; scootctl screenshot --out /tmp/fx/t6-mpv.png
sudo cat /sys/kernel/debug/dri/*/state > /tmp/fx/t6-kms-mpv.txt; kill %2
grep -E 'Using DRM device|hwdec|upload|VO:|failed|error' /tmp/fx/t6-mpv.log | head -20
```

(`es2gears_wayland` is in `nixpkgs#mesa-demos`.) What each answer means:

- **The GL client's `add(` modifier is not `0, 0`** and the screenshot
  shows gears: GPU clients render into their native layout. A non-zero
  `create_pool(` count means the client never used dma-bufs.
- **The client disappears, or the log has `import refused`**: the most
  important thing this test can find. Send the trace and the log.
- **mpv plays with `--vo=dmabuf-wayland` and the screenshot shows the
  video**: zero-copy video works. mpv refusing the VO says this machine has
  no decoder path, a finding about the machine, not scoot.
- **A fullscreen buffer that goes direct** must have the same fb modifier
  in `t5-kms-fullscreen.txt` as the client's `add(`. scoot refuses a
  framebuffer that lost its tiled layout and logs `not scanning out a
  client buffer whose framebuffer lost its tiled layout` at `debug`; that
  line means this machine's GBM drops modifiers, and scrambled tiles on
  screen mean the guard missed a case.

**Part C — the scanout tranche.** On the GPU tier the fullscreen window gets
per-surface feedback whose first tranche is flagged `scanout`, names the
display device, and lists the layouts the primary plane accepts
(`docs/protocols.md`). Does Mesa move into one and go direct?

```sh
RUST_LOG=info,scoot=debug,smithay::backend::drm::compositor=trace \
  ./result-scoot-gpu/bin/scoot --tty --renderer gles > /tmp/fx/t6c.log 2>&1 &
# tiled first, then fullscreen: the feedback changes on the transition
WAYLAND_DISPLAY=wayland-1 WAYLAND_DEBUG=1 es2gears_wayland 2> /tmp/fx/t6c-gears.trace &
sleep 5; scootctl action toggle-fullscreen; sleep 8
sudo cat /sys/kernel/debug/dri/*/state > /tmp/fx/t6c-kms-fullscreen.txt
scootctl screenshot --out /tmp/fx/t6c-fs.png
scootctl action toggle-fullscreen; sleep 5; kill %2
# the same with a client that asks for presentation feedback
WAYLAND_DISPLAY=wayland-1 WAYLAND_DEBUG=1 mpv --fs --vo=gpu --gpu-context=wayland \
  --loop some-video.mkv 2> /tmp/fx/t6c-mpv.trace &
sleep 10; sudo cat /sys/kernel/debug/dri/*/state > /tmp/fx/t6c-kms-mpv.txt; kill %2
# quit scoot (Super+Shift+e), then:
sed -i 's/\x1b\[[0-9;]*m//g' /tmp/fx/t6c.log
grep 'scanout tranche\|scanout steering changed\|eligibility changed' /tmp/fx/t6c.log
grep -c 'get_surface_feedback' /tmp/fx/t6c-*.trace          # did the client ask at all
grep 'tranche_flags\|tranche_target_device' /tmp/fx/t6c-gears.trace | head
grep 'zwp_linux_buffer_params_v1.*add(' /tmp/fx/t6c-gears.trace | awk '{print $NF, $(NF-1)}' | uniq -c
grep 'wp_presentation_feedback[@#][0-9]*\.presented' /tmp/fx/t6c-mpv.trace \
  | sed 's/.*, \([0-9]*\))$/\1/' | sort | uniq -c      # count, then flags in decimal
```

What each answer means:

- **`scanout tranche … pairs=N`, then `scanout steering changed steer=Sent`
  after the toggle, a `tranche_flags(1)` in the trace, and the `add(`
  modifier changing to one in the tranche**: Mesa moved into a scannable
  layout. Test 5's `successfully assigned … to plane::Handle(<primary>)`
  lines then mean it went direct. The modifier going back after the second
  toggle is the revert.
- **`eligibility changed … to=NothingOpaqueCovers` or `to=NotTheWindow`**
  while fullscreen, and no steering: Smithay would never offer this buffer
  to the display, usually because the client renders with alpha and sets no
  opaque region (`grep -c set_opaque_region` on its trace). Rerun over a
  black background (`background_color = "#000000"` in `[appearance]`, no
  wallpaper) to see it steered.
- **`the primary plane takes none of the advertised formats`**: send the
  log, Part A's `t6-table-tty.txt` and `sudo drm_info`.
- **The tranche arrives but the `add(` modifier never changes**: Mesa did
  not act on it. Record which device each `tranche_target_device` names
  (`ls -l /dev/dri`): the tranche names the display card, not the render
  node Mesa uses.
- **A second `scanout tranche` line with `lost=1`**: this machine's GBM
  loses that modifier, and scoot dropped it and re-sent the tranche.
- **mpv's `presented` flags**: `9` is `vsync | zero_copy` (direct), `1` is
  composited. Only `1` while the primary took the buffer is a scoot bug.

## Test 7 — explicit sync (`linux-drm-syncobj-v1`) on a real GPU

**Answer (2026-09-25): offered on the display device, and `vkcube` uses it**
([entry](https://linear.app/yackey-labs/issue/YAC-698)).

**The question.** scoot offers explicit sync where a DRM device can import
timeline syncobjs, trying the display device first and the render nodes
second. Does the global come up here, on which device, and does a real
Vulkan client use it? Same VT and build as Test 5:

```sh
RUST_LOG=info,scoot=debug ./result-scoot-gpu/bin/scoot --tty --renderer gles \
  > /tmp/fx/t7.log 2>&1 &
sleep 4
WAYLAND_DISPLAY=wayland-1 wayland-info -i wp_linux_drm_syncobj_manager_v1 > /tmp/fx/t7-global.txt
# a Vulkan client (nixpkgs#vulkan-tools); Mesa's WSI uses explicit sync when
# the global is present and the driver supports it
WAYLAND_DISPLAY=wayland-1 WAYLAND_DEBUG=1 vkcube --wsi wayland 2> /tmp/fx/t7-vkcube.trace &
sleep 6; scootctl screenshot --out /tmp/fx/t7-vkcube.png
scootctl action toggle-fullscreen; sleep 6
scootctl screenshot --out /tmp/fx/t7-vkcube-fs.png
sudo cat /sys/kernel/debug/dri/*/state > /tmp/fx/t7-kms-fs.txt
kill %2
# quit scoot (Super+Shift+e), then:
sed -i 's/\x1b\[[0-9;]*m//g' /tmp/fx/t7.log
grep 'explicit sync\|explicit-sync candidate' /tmp/fx/t7.log
grep -c 'import_timeline' /tmp/fx/t7-vkcube.trace
grep -c 'set_acquire_point' /tmp/fx/t7-vkcube.trace
grep -m3 'protocol error\|killed' /tmp/fx/t7.log
```

What each answer means:

- **`explicit sync (wp_linux_drm_syncobj_manager_v1) offered device=…`**
  names the device. `not offered`, with both `explicit-sync candidate`
  lines at debug, means neither could; send the log.
- **`import_timeline` and `set_acquire_point` above zero and the cube
  spinning in both screenshots**: a Vulkan client runs with explicit sync.
  Zero with the global present means Mesa chose implicit sync.
- **The cube freezes, stutters or disappears**: a release or acquire point
  went wrong. Send the trace, the log and the `protocol error` grep.
- **On an NVIDIA machine**, the same steps answer the question that matters
  most for NVIDIA users.

## Test 8 — `--nested --renderer gles` handing its frames to the host as dma-bufs

**Answer (2026-09-25): nested CPU 1.8–2x lower and host CPU 2.2–3x lower,
pixels identical; niri imports scoot's compressed buffers intact**
([entry](https://linear.app/yackey-labs/issue/YAC-750)).

**The question.** A `gpu-scanout` `--nested --renderer gles` scoot copies
each frame on the GPU into a buffer shared with the host instead of reading
it back into `wl_shm`. Does that save CPU on a real GPU?

**Part A — scoot hosting scoot, no VT.** Needs `foot` on `PATH`; both builds
from the same commit:

```sh
for build in result result-scoot-gpu; do
  SCOOT=./$build/bin/scoot HOST_SCOOT=./result/bin/scoot PREFIX=/tmp/fx/t8-$build \
    scripts/nested-dmabuf-bench.sh | tee /tmp/fx/t8-$build.txt
done
grep -h 'presentation:\|frames:\|resizes:\|pixels:' /tmp/fx/t8-*.txt
```

What each answer means:

- **`presentation:`** reads `by read-back ... no gpu-scanout feature` for
  `result` and `by dma-buf (no read-back)` for `result-scoot-gpu`. A gpu
  build that reads back names why: send its `-inner.log`.
- **`frames:` ms/tick, nested and host**: the number this test is for.
- **`resizes:`** may rise a little; fd counts must match before and after.
- **`pixels: ... identical`** on both builds. `DIFFERENT` is a bug: send
  both PNGs.

### Part B -- nested inside your own desktop

The daily-drive case: a host whose importer is not Smithay's and likely
offers tiled or compressed layouts. If your session is scoot, run another
compositor on a VT (`sway` or `niri` from `nix shell`) and say which. From
a terminal in that desktop:

```sh
for build in result result-scoot-gpu; do
  WAYLAND_DEBUG=client RUST_LOG=info,scoot::compositor::nested=debug \
    ./$build/bin/scoot --nested --renderer gles --socket /tmp/fx/t8b.sock \
    > /tmp/fx/t8b-$build.log 2>&1 &
  pid=$!; sleep 3
  SCOOT_SOCKET=/tmp/fx/t8b.sock ./result/bin/scoot msg action spawn foot sh -c \
    'i=0; while :; do i=$((i+1)); printf "\r%08d" $i; sleep 0.033; done'
  sleep 5
  j0=$(awk '{print $14 + $15}' /proc/$pid/stat); sleep 20
  j1=$(awk '{print $14 + $15}' /proc/$pid/stat)
  echo "$build: $((j1 - j0)) jiffies over 20 s at ~30 Hz" | tee -a /tmp/fx/t8b.txt
  SCOOT_SOCKET=/tmp/fx/t8b.sock ./result/bin/scoot msg screenshot --no-cursor \
    --out /tmp/fx/t8b-$build.png
  kill $pid; wait $pid
done
sed -i 's/\x1b\[[0-9;]*m//g' /tmp/fx/t8b-*.log
grep -h 'nested: presenting' /tmp/fx/t8b-*.log
grep -c 'zwp_linux_buffer_params_v1@[0-9]*\.created' /tmp/fx/t8b-result-scoot-gpu.log
grep -c 'zwp_linux_buffer_params_v1@[0-9]*\.failed' /tmp/fx/t8b-result-scoot-gpu.log
grep -m3 'zwp_linux_buffer_params_v1@[0-9]*\.add(' /tmp/fx/t8b-result-scoot-gpu.log
grep -h ' WARN \| ERROR ' /tmp/fx/t8b-*.log | head
```

Take a screenshot of the scoot window with your desktop's own tool too.

What each answer means:

- **`presenting to the host by dma-buf ... modifiers=[...]`** for the gpu
  build: the host takes scoot's buffers directly. `by read-back ...
  reason=` names why not.
- **`created` above zero and `failed` zero**: every buffer imported. A
  `failed` must be followed by exactly one `presenting to the host by
  read-back into wl_shm from now on` warning with scoot still drawing.
- **The two `jiffies` lines**: nested CPU, read-back against dma-buf. If
  close, rerun without `WAYLAND_DEBUG=client`.
- **Your desktop's screenshot against `t8b-*.png`**: the same picture, the
  right way up. Scrambled blocks mean a layout mismatch: send both and the
  `add(` lines.

## Test 9 — scoot vs niri on a real GPU

**Answer (2026-09-25), except input latency: on the real panel scoot-gpu
used the least total CPU for relayout and pointer motion; pixman the
most.** Numbers are in [`dev/benches/benchmarks.md`](dev/benches/benchmarks.md).

**The question.** The dev VM's scoot/niri A/B could only run niri nested on
llvmpipe. What do the GLES rows and a real `--tty` session cost here?

Needs: `niri` (`nix build nixpkgs#niri -o /tmp/fx/niri`), `cage`,
`wlr-randr`, `foot` and `grim` on `PATH`, both scoot builds from
[Build](#build), plus `scootctl` (`nix build .#scootctl -o result-scootctl`).
It also needs the benchmark's pointer helper:
`cargo build --release --manifest-path scripts/niri-ab/vptr/Cargo.toml --target-dir /tmp/fx/vptr`.

### Part A — nested, no VT

The same script and scenes as the VM run, with the host (cage, headless)
on GLES so both nested compositors can use the AGX.

```sh
common="HOST_RENDERER=gles2 SCOOTCTL=$PWD/result-scootctl/bin/scootctl NIRI=/tmp/fx/niri/bin/niri VPTR=/tmp/fx/vptr/release/nab-vptr"
env $common SCOOT=$PWD/result/bin/scoot OUT=/tmp/fx/t9a scripts/niri-ab-bench.sh
env $common SCOOT=$PWD/result/bin/scoot OUT=/tmp/fx/t9a-diag DIAG=1 scripts/niri-ab-bench.sh
# the gpu-scanout tier: the same session, presenting by dma-buf
env $common SCOOT=$PWD/result-scoot-gpu/bin/scoot VARIANTS=scoot-gles OUT=/tmp/fx/t9a-gpu scripts/niri-ab-bench.sh
scripts/niri-ab/summarize.sh /tmp/fx/t9a /tmp/fx/t9a-diag > /tmp/fx/t9a.md
```

Check each of these before trusting any row:

- `grep -h "GL Renderer" /tmp/fx/t9a/r1-*/inner.log` names the AGX, not
  `llvmpipe`, once each for niri and scoot-gles. A niri log without the
  line means its log filter was lost.
- `grep -h "presenting to the host" /tmp/fx/t9a-gpu/r1-*/inner.log` says
  `by dma-buf`.
- `/tmp/fx/t9a/notes.log` is empty or absent. A line there means a window
  never mapped, a compositor never went idle, or a session timed out;
  `host.log` says whether cage could allocate its output.

### Part B — `--tty`, needs a VT

Run each compositor as the session on a spare VT and measure from a `foot`
inside it. `Ctrl+Alt+F<n>` works in niri too, even with this config's empty
binds. Alternate the tiers, at least twice each: scoot (dumb + pixman),
niri, scoot-gpu `--renderer gles`, niri, and so on.

```sh
# the benchmark's niri config binds no keys, so start its foot from the config;
# and keep niri from starting xwayland-satellite (see below)
{ cat scripts/niri-ab/niri-anim-off.kdl; echo 'spawn-at-startup "foot"'
  printf 'xwayland-satellite {\n    off\n}\n'; } > /tmp/fx/niri-t9.kdl
# on a spare VT, one of:
./result/bin/scoot --tty -- foot
./result-scoot-gpu/bin/scoot --tty --renderer gles -- foot
RUST_LOG=niri=debug,smithay::backend::renderer::gles=info \
    /tmp/fx/niri/bin/niri -c /tmp/fx/niri-t9.kdl 2>/tmp/fx/t9b-niri.log
```

The config keeps niri from starting `xwayland-satellite`, whose CPU
`sample.sh` would not count; check with `pgrep -a xwayland-satellite`.
scoot runs without `--xwayland` for the same reason.

Open two more `foot`s (`Super+Return` in scoot, `niri msg action spawn --
foot` in niri), put `$PWD/result-scootctl/bin` on `PATH`, and run from one
of them. `session` makes `sample.sh` measure the compositor it runs inside.

```sh
S=scripts/niri-ab/sample.sh; O=/tmp/fx/t9b.tsv
# columns: label comm wall_s proc_cpu_ms cpu_ns wakeups threads rss_kb pss_kb.
# Compare proc_cpu_ms (the process total). cpu_ns misses threads that exit
# inside the window, and niri encodes every screenshot on one: on the dev VM
# cpu_ns missed 19-23% of niri's screenshot CPU (dev/benches/benchmarks.md).
$S session 20 idle >> $O
# relayout, through the compositor's own IPC (use the scoot or the niri line)
$S session 10 relayout -- sh -c 'while :; do scootctl action focus-column left; sleep 0.05; scootctl action focus-column right; sleep 0.05; done' >> $O
$S session 10 relayout -- sh -c 'while :; do niri msg action focus-column-left; sleep 0.05; niri msg action focus-column-right; sleep 0.05; done' >> $O
# pointer, kernel-level and so the same for both: needs ydotoold running with
# /dev/uinput access (nixpkgs#ydotool). One fork per event, so the rate is
# whatever the machine manages: compare CPU per second, not per event.
$S session 10 pointer -- sh -c 'while :; do ydotool mousemove -x 800 -y 0; ydotool mousemove -x -800 -y 0; done' >> $O
# screenshots through the compositor's own path (scoot or niri line), then grim
$S session 30 shot-ipc -- sh -c 'for i in $(seq 10); do scootctl screenshot --no-cursor --out /tmp/fx/t9b.png; sleep 0.2; done' >> $O
$S session 30 shot-ipc -- sh -c 'for i in $(seq 10); do niri msg action screenshot-screen --show-pointer false --path /tmp/fx/t9b.png; sleep 0.2; done' >> $O
$S session 30 shot-grim -- sh -c 'for i in $(seq 10); do grim /tmp/fx/t9b-grim.png; sleep 0.2; done' >> $O
```

On a real `--tty` both compositors draw the pointer, so the pointer row is
new information. Under `--renderer gles`, scoot's memory should stay flat
across the screenshot lines: the RSS column must not climb by about one
frame per capture (~8 MB at 1080p), and, if the driver reports DRM fdinfo,
`grep -h '^drm-total-' /proc/$(pidof scoot)/fdinfo/*` should not grow by a
frame per capture either ([fixed leak](https://linear.app/yackey-labs/issue/YAC-649)).
Quit with `Super+Shift+e` (scoot) or, from a `foot` in niri,
`niri msg action quit --skip-confirmation`.

## Test 10 — does the GPU driver keep a copy of each imported dma-buf plane

**Answer (2026-09-25): yes, one fd per plane
(`copies_per_plane_per_output=1`), and scoot counts it.** After a client
quits, one fd can linger until the next redraw.

**The question.** scoot measures, around the first import, how many fds the
renderer keeps per dma-buf plane and charges them to the client. A driver
that copies later, on the first draw, would log 0 and still hold copies
uncounted, so this compares scoot's real dma-buf fds against the logged
number.

```sh
mkdir -p /tmp/fx
# on a free VT, as in Test 4
RUST_LOG=scoot=info scoot --tty --renderer gles > /tmp/fx/t10.log 2>&1 &
sleep 3
export WAYLAND_DISPLAY=$(grep -o 'wayland-[0-9]*' /tmp/fx/t10.log | head -1)
ls -l /proc/$(pidof scoot)/fd | grep -c /dmabuf: > /tmp/fx/t10-dmabuf-fds.txt   # before
# a GPU client that renders through dma-bufs, with its wire traffic logged
WAYLAND_DEBUG=1 vkcube --wsi wayland 2> /tmp/fx/t10-vkcube.trace &
sleep 8   # let it draw a few hundred frames
ls -l /proc/$(pidof scoot)/fd | grep -c /dmabuf: >> /tmp/fx/t10-dmabuf-fds.txt  # running
grep -c 'zwp_linux_buffer_params_v1#[0-9]*.add(' /tmp/fx/t10-vkcube.trace > /tmp/fx/t10-planes.txt
grep -c 'wl_buffer#[0-9]*.destroy()' /tmp/fx/t10-vkcube.trace >> /tmp/fx/t10-planes.txt
grep 'learned how many fds the renderer keeps' /tmp/fx/t10.log
kill %2; sleep 1
ls -l /proc/$(pidof scoot)/fd | grep -c /dmabuf: >> /tmp/fx/t10-dmabuf-fds.txt  # after
```

What to compare: let `N` be the logged `copies_per_plane_per_output`, `P`
the first line of `t10-planes.txt`, and `B`, `R` the first two lines of
`t10-dmabuf-fds.txt`. With the client holding its swapchain (the second
line of `t10-planes.txt` 0 or small), `R - B` should be about `P x (1 + N)`,
plus the few dma-bufs scoot allocates for itself (3 on the dev VM). Clearly
more, about `P x (2 + N)`, means scoot under-counts on this hardware: send
all four files. The third line should be back near `B` after the client
quits.

## Test 11 — output remove/restore, reconnected modeset, multi-head mode change (dumb tier)

**Answer (2026-09-26): all three legs pass.** Forcing DP-1 off removes its
output and adopts its windows; forcing it on restores them in order under a
fresh output id, and positional binds reach the returned monitor; `--mode
1280x720` drives DP-1 at that mode. A runtime mode switch stays refused by
design (`wlr-output-management` is read-only).

**The virtual-pull rig** stands in for a cable, no hands needed. Start the
session first, then force and trigger (a force with nothing running does
not flip sysfs status), and read every force value back:

```sh
echo off | sudo tee /sys/kernel/debug/dri/2/DP-1/force   # read it back
sudo udevadm trigger --subsystem-match=drm --action=change
# a few seconds later: status=disconnected, 0 modes
echo on | sudo tee /sys/kernel/debug/dri/2/DP-1/force
sudo udevadm trigger --subsystem-match=drm --action=change
# status=connected, 21 modes
```

The override is sticky: reboot afterwards and check that `force` reads
`unspecified`. A monitor left without signal through the reboot drops HPD
for real and needs its power button before the next DP-1 run. Never force
eDP-1.

### Leg 1 — remove: force DP-1 `off`, windows adopted to the panel

With both heads lit and two `foot`s carried to DP-1
(`move-window-to-output-index 1`), force off and trigger. Look for:

```
INFO scoot::compositor::tty::hotplug: drm: this connector went away connector=DP-1
INFO scoot::compositor::tty::hotplug: drm: a display went away; removing its output output=2
```

`scoot msg outputs` lists only eDP-1; `scoot msg windows` shows both windows
on output 1, `visible: false` (adopted to a background workspace, so the
visible panel is unchanged).

### Leg 2 — return: force `on`, workspaces restored, binds follow

Force on and trigger. Look for the output under a **fresh id**, the restore,
and a full-commit modeset:

```
INFO scoot::compositor::tty::hotplug: drm: driving a newly connected display connector=DP-1 crtc=crtc::Handle(68) width=1920 height=1080 scanout="dumb"
INFO scoot::compositor::tty::hotplug: drm: a display was connected; added an output for it connector=DP-1 output=3 width=1920 height=1080
INFO scoot::compositor::reconnect: a display came back; restored its workspaces connector=DP-1 output=3 windows=2
INFO scoot::compositor::tty::dumb: drm: modeset (full commit)
```

Both windows back with identical rects and `visible: true`. Then the
default binds: `super+shift+period` carries a focused eDP-1 window to the
returned head; `super+period` and `super+comma` move focus there and back.

### Leg 3 — multi-head mode change, and the runtime refusal that is by design

`wlr-randr --output DP-1 --mode 1280x720` against the running session must
answer `unknown mode`, rc=1, and leave the session undisturbed: scoot
advertises one mode per output and per-output geometry lives in the config
([entry](https://linear.app/yackey-labs/issue/YAC-783)). Then restart with
`--mode 1280x720`. Look for:

```
WARN scoot::compositor::tty::gpu: drm: connector offers no mode of the requested size; using its preferred mode connector=eDP-1 width=1280 height=720
INFO drm_atomic:create_surface{crtc=crtc::Handle(68) mode=Mode { name: "1280x720", clock: 74250, ... }}
INFO scoot::compositor::tty: drm: driving this device path=/dev/dri/card2 connector=eDP-1 crtc=crtc::Handle(50) width=2560 height=1600 scanout="dumb"
INFO scoot::compositor::tty: drm: driving this device path=/dev/dri/card2 connector=DP-1 crtc=crtc::Handle(68) width=1280 height=720 scanout="dumb"
```

`wlr-randr` lists DP-1 at 1280x720, preferred + current, and a `foot`
carried there draws correctly. `Unable to become drm master, assuming
unprivileged mode` is routine on every non-root `--tty` run.

## Test 12 — GPU-tier runtime add, real replug and multi-head mode change (physical hands)

**Answer (2026-09-26): all three legs pass on the GPU tier.** Powering on a
sleeping monitor adds a GPU-scanout head in ~50 ms; a real unplug adopts
its window and the replug restores it under a fresh id with binds
following; `--mode 1280x720` holds across a replug. Adopted windows feel
like they disappear: that is the designed adopt-as-background-workspace
behaviour, a UX question rather than a failure.

Test 11's three legs on `--renderer gles`, with real power-on and cable
pulls instead of the rig, so no reboot is needed afterwards. Run a udev
monitor and a 0.5 s DP-1 sysfs poll throughout, and count scoot's fds
(`ls /proc/$(pidof scoot)/fd | wc -l`) at each phase.

### Leg 1 — runtime add on the GPU tier: power on a sleeping monitor

Start with DP-1 asleep (`disconnected`, 0 modes) and two `foot`s on eDP-1,
then press the monitor's power button. Look for, within ~50 ms of sysfs
reading `connected`:

```
INFO scoot::compositor::tty::hotplug: drm: driving a newly connected display connector=DP-1 crtc=crtc::Handle(68) width=1920 height=1080 scanout="gpu"
INFO scoot::compositor::tty::hotplug: drm: a display was connected; added an output for it connector=DP-1 output=2 width=1920 height=1080
```

with a second EGL context beside the live one. `super+shift+period` carries
a window there and it draws correctly.

### Leg 2 — real unplug and replug on the GPU tier

Pull the cable with a window focused on DP-1, then plug it back. Look for
the same remove lines as Test 11, then:

```
INFO scoot::compositor::tty::hotplug: drm: driving a newly connected display connector=DP-1 crtc=crtc::Handle(68) width=1920 height=1080 scanout="gpu"
INFO scoot::compositor::tty::hotplug: drm: a display was connected; added an output for it connector=DP-1 output=3 width=1920 height=1080
INFO scoot::compositor::reconnect: a display came back; restored its workspaces connector=DP-1 output=3 windows=1
```

**Every remove must return scoot's fd count to what it was before DP-1
existed** (51 on the M2), so nothing leaks per head. Differences of 3 fds
in other states were seen and not explained; they may be Test 10's
lingering fd.

### Leg 3 — multi-head mode change on the GPU tier, and replug keeps it

Restart with `--mode 1280x720`, check DP-1's mode with `wlr-randr`, then
unplug and replug. Look for the hotplug add honouring the mode:

```
INFO drm_atomic:create_surface{crtc=crtc::Handle(68) mode=Mode { name: "1280x720", ... }}
INFO scoot::compositor::tty::hotplug: drm: a display was connected; added an output for it connector=DP-1 output=3 width=1280 height=720
INFO scoot::compositor::reconnect: a display came back; restored its workspaces connector=DP-1 output=3 windows=1
```

The eDP-1 `connector offers no mode of the requested size` warning repeats
on every hotplug event; it is harmless.

## Test 13 — GPU-tier virtual-pull hotplug add + multi-head mode change (remote, no hands)

**Answer (2026-09-27): both legs pass with the rig.** Re-run this to re-prove
Test 12's GPU-tier add and mode change at a new commit without anyone at
the machine.

Test 11's rig on `--renderer gles`, `RUST_LOG=info,scoot::compositor::tty=debug`.

### Leg 1 — GPU-tier remove then runtime add (virtual-pull)

With both heads up, force DP-1 off: the output is removed and the fd count
returns to its one-head value. Force it on: look for a fresh EGL display
and GLES renderer beside the live ones (a new `egl_context` pointer) and
the add on a fresh id:

```
INFO egl{native="/dev/dri/card2" platform="PLATFORM_GBM_KHR" version=(1, 5)}:egl_context{ptr=105474095193680}:renderer_gles2: ...
INFO scoot::compositor::tty::hotplug: drm: driving a newly connected display connector=DP-1 crtc=crtc::Handle(68) width=1920 height=1080 scanout="gpu"
INFO scoot::compositor::tty::hotplug: drm: a display was connected; added an output for it connector=DP-1 output=3 width=1920 height=1080
```

`wlr-randr` names both heads afterwards, and a window carried to DP-1 with
`super+shift+period` draws correctly.

### Leg 2 — multi-head mode change on the GPU tier, replug keeps it

Restart with `--mode 1280x720`. `wlr-randr --output DP-1 --mode 1920x1080`
answers `unknown mode`, rc=1. Then force off and on; look for:

```
INFO drm_atomic:create_surface{crtc=crtc::Handle(68) mode=Mode { name: "1280x720", clock: 74250, ... }}
INFO egl{native="/dev/dri/card2" platform="PLATFORM_GBM_KHR" version=(1, 5)}:egl_context{ptr=122183987775504}:renderer_gles2: ...
INFO scoot::compositor::tty::hotplug: drm: driving a newly connected display connector=DP-1 crtc=crtc::Handle(68) width=1280 height=720 scanout="gpu"
INFO scoot::compositor::tty::hotplug: drm: a display was connected; added an output for it connector=DP-1 output=3 width=1280 height=720
INFO scoot::compositor::reconnect: a display came back; restored its workspaces connector=DP-1 output=3 windows=1
```

Reboot afterwards to clear the sticky `force=on`, as in Test 11.

## Test 14 — battery/backlight uevents, and `cursor_hide_after_ms` on real hardware

**Answer (2026-09-29): a backlight write through sysfs emits exactly one
change uevent; battery uevents on a capacity change were not observed (the
box stayed on AC at `Full`); and `cursor_hide_after_ms` lets a fullscreen
video go direct under a visible-pointer client (13–14 jiffies per 10 s
against 29–33 composited).** Two overlay planes on kernel 7.1.13, still no
cursor plane.

### Part A — power_supply and backlight uevents (read-only)

```sh
udevadm monitor -k -u -p --subsystem-match=power_supply --subsystem-match=backlight
```

for 300 s, with a sysfs poll of `/sys/class/power_supply/macsmc-battery/`
every 10 s and three backlight writes as root in the middle
(`/sys/class/backlight/apple-panel-bl/brightness`; restore the original
value and read it back at the end). Unplug the charger while it runs if you
can: a capacity step while discharging, and a plug/unplug
(`macsmc-ac` `online`), are the unanswered questions.

Facts a module must handle:

- At `status=Full` the SMC reports `capacity=100` while
  `charge_now/charge_full` is about 96%, so trust `capacity`, not a ratio.
- `time_to_empty_now` and `time_to_full_now` read 0 when not applicable.
- `actual_brightness` differs from `brightness` by rounding.
- Voltage and temperature jitter produces no uevents.
- A backlight change uevent carries no value: re-read sysfs. It also pulls
  in `systemd-backlight@backlight:apple-panel-bl.service` on every change.

### Part B — does `cursor_hide_after_ms` unblock primary-direct (Test 5's trap)?

`scoot --tty --renderer gles` with `[appearance] cursor_hide_after_ms =
1000` set and unset, alternating. mpv `--fs --cursor-autohide=no --vo=gpu
--gpu-context=wayland --hwdec=no --loop`, so only scoot's hide can remove
the pointer. Per session: `scootctl pointer move 400 300`, then `420 320`,
idle, debugfs `dri/2/state` (the primary plane), two 10 s jiffies samples
of the compositor, then one more pointer move, debugfs 0.3 s later, 3 s
idle, debugfs, and one more sample. Look for the primary on mpv's buffer
while hidden and on scoot's swapchain just after the move.

### Part C — overlay window candidates: nothing measurable without implementing

No window is marked `Kind::ScanoutCandidate`, so nothing can ride an
overlay yet. Record the plane inventory with `drm_info` (two overlays,
`LINEAR` only, no opaque `X` formats); the rest needs implementing first.

## Test 15 — `zero_copy` in mpv's `presented` flags under `cursor_hide_after_ms`

**Answer (2026-09-29): mpv sees direct scanout from its side; it stops
within a frame or two of the first pointer motion and resumes about one
delay after the last.**

Four sessions alternating hide set and unset, as in Test 14 Part B, with
`WAYLAND_DEBUG=1` on mpv and
`RUST_LOG=info,scoot=debug,smithay::backend::drm::compositor=trace`:

- Phase **A**: 4 s after launch, no pointer motion yet.
- Phase **B**: `scootctl pointer move 400 300`, then `420 320`, 3 s settle,
  a 10 s window, debugfs in the middle of it.
- Phase **C**: 32 moves 0.25 s apart, so the pointer never sits still for
  the delay; debugfs after the 16th.
- Phase **D**: 3 s settle, a 10 s window, debugfs in the middle.

Mark each phase boundary with the line counts of the mpv trace and the
scoot log, then per phase count the last argument of each
`wp_presentation_feedback….presented(` line (`9` is `vsync | zero_copy`,
`1` is `vsync`) against the log's `testing direct scan-out` and
`successfully assigned element … to plane::Handle(<primary>)` lines. Don't
sample jiffies here: trace logging distorts CPU, and Test 14 has the
numbers.

## Test 16 — per-output scale and mode (`[[outputs]]`) on eDP-1 + DP-1

**Answer (2026-09-29): all six legs and the control pass on the GPU tier**
([entry](https://linear.app/yackey-labs/issue/YAC-783)).

`scoot --tty --renderer gles`, `RUST_LOG=info,scoot=debug`, `foot -e sleep
900` clients under `WAYLAND_DEBUG=1`. Copy the config into the session's
own directory so reloads never edit `~/.config/scoot`:

```toml
[output]
scale = 1.5

[[outputs]]
name = "eDP-1"
scale = 2.0

[[outputs]]
name = "DP-1"
scale = 1.0
mode = "1280x720"
```

### Leg 1 — each output at its own scale and mode

Look for DP-1 driven at the entry's 1280x720 with no `--mode`:

```
drm: driving this device path=/dev/dri/card2 connector=eDP-1 crtc=crtc::Handle(50) width=2560 height=1600 scanout="gpu"
drm: driving this device path=/dev/dri/card2 connector=DP-1 crtc=crtc::Handle(68) width=1280 height=720 scanout="gpu"
```

`scootctl outputs`, `wlr-randr` and `wayland-info` must agree: eDP-1 logical
1280x800 at scale 2, DP-1 1280x720 at scale 1, side by side.

### Leg 2 — a client is told each output's scale, and re-told when it moves

A `foot` opened on eDP-1 is told `preferred_buffer_scale(2)` and
`preferred_scale(240)`; one opened on DP-1 only `preferred_scale(120)` (1 is
the integer default). Carry the first across with `focus-window-id 1` +
`move-window-to-output 2` and back; look for:

```
[16:20:03.418547] wp_fractional_scale_v1#33.preferred_scale(120)   # carried to DP-1
[16:20:03.420371] wl_surface#3.preferred_buffer_scale(1)
[16:20:05.443465] wp_fractional_scale_v1#33.preferred_scale(240)   # and back to eDP-1
[16:20:05.445045] wl_surface#3.preferred_buffer_scale(2)
```

and the carried window re-rendered at 1x in the DP-1 screenshot.

### Leg 3 — a VT switch keeps the entry's mode

`sudo chvt 1; sleep 2; sudo chvt 2`. Look for:

```
session paused; drm master released
session activated
drm: hotplug changed nothing this head is driving connector=eDP-1
drm: hotplug changed nothing this head is driving connector=DP-1
Setting new mode: "2560x1600"
Setting new mode: "1280x720"
```

and debugfs `dri/2/state` still showing `1280x720` on DP-1's CRTC.

### Leg 4 — reload: one output rescaled live, a mode change refused

Edit the copy's DP-1 `scale` to 1.5 and `scootctl reload`:

```
{"type":"reloaded","applied":["outputs.DP-1.scale"],"refused":[]}
```

The DP-1 client is re-told `preferred_scale(180)`. Then edit DP-1's `mode`
and reload:

```
{"type":"reloaded","applied":[],"refused":["outputs.DP-1.mode (takes effect on restart: a reload does not modeset a running output; kept the mode the session started with)"]}
```

### Leg 5 — `wlr-output-management` stays read-only

`wlr-randr --output DP-1 --scale 2` prints `failed to apply configuration`,
rc=1, and `outputs` is unchanged.

### Leg 6 — the lock covers both screens, each at its own scale

`swaylock -c 7a1fa0`. Look for:

```
locking the session
session lock confirmed: every output's blanked frame reached scanout
```

Both screenshots solid swaylock color, and no error or
`dimensions_mismatch` in swaylock's log.

### Control — no `[[outputs]]` entries

The same recipe with `[output] scale = 1.5` only: both heads at 1.5, both
clients told `preferred_scale(180)`, and carrying a window across sends
nothing more.

Not covered here: a hotplug add picking up an entry (the headless suite pins
it) and the pixman tier.

## Test 17 — the drawn cursor on an overlay plane, pointer visible

**Answer (2026-10-06): DCP takes scoot's drawn cursor on overlay plane 45
while fullscreen mpv stays direct on the primary with the pointer visible:
13–15 jiffies per 10 s against 22–33, and pointer motion over a desktop
11 against 17–19** ([entry](https://linear.app/yackey-labs/issue/YAC-654)).

**The question.** With scoot's drawn cursor in a `LINEAR` dma-buf
(`render/cursor_plane.rs`), does `apple,dcp` take it on an overlay plane,
and does a fullscreen window under a visible pointer then go direct?
Compare a build before and after the change, `cargo build --release
--locked -p scoot --features gpu-scanout`, each in its own
`CARGO_TARGET_DIR`, with `cursor_hide_after_ms` unset.

**Method.** `scoot --tty --renderer gles`, `mpv --fs --cursor-autohide=no
--vo=gpu --gpu-context=wayland --hwdec=no --loop` on a 1080p30 clip. One
session: `scoot msg pointer move 400 300`, then `420 320`, 3 s settle,
debugfs `dri/2/state` (planes 35, 40 and 45), two 10 s samples of the
compositor's `utime + stime`, 10 s of pointer motion (a move every 30 ms),
debugfs mid-motion, 3 s settle, debugfs, one more sample, and a screenshot
with and without the pointer. Alternate the builds. A second shape: one
tiled `foot` and the same pointer motion over the desktop.

What to look for:

- **Plane state**: the primary on mpv's buffer and an overlay on a 32x32
  `AR24` buffer moving with the pointer, idle and mid-motion.
- **The trace** (one session at
  `RUST_LOG=info,scoot=debug,smithay::backend::drm::compositor=trace` with
  `WAYLAND_DEBUG=1` on mpv): `successfully assigned` on both planes about
  once per frame, no `test already known to fail`, and mpv's `presented`
  flags `9` on every frame after its first.
- **Before any pointer motion and after a VT switch back**, the cursor is
  already on the overlay: the plane is only offered once the CRTC is lit,
  because DCP fails the overlay test against the modeset frame and Smithay
  remembers the failure.
- **Edges**: park the pointer at the panel's edges and corners. The plane
  is not offered when less than 32 px of it would stay on screen (the
  kernel refuses one smaller after clipping); the frame composites
  instead, and `test failed` must not grow past the startup count.
- **Captures**: `scoot msg screenshot` shows the arrow where the plane is,
  and `--no-cursor` shows the video there.

## What to send back

- `ghostty --version`
- `/tmp/fx/ghostty-1.5.log`, `/tmp/fx/ghostty-2.0.log`
- `/tmp/fx/g15.png`, `/tmp/fx/g20.png`
- `/tmp/fx/tty-auto.log`, and `/tmp/fx/tty-gpu.log` if you needed it
- the `/dev/dri` and driver listings from Test 2
- for Test 3: the log, plus which connector it started on and which you pulled
- for Test 5: `/tmp/fx/t5.clean.log`, both `t5-kms-*.txt`, `t5-fs.png`,
  and the grep output
- for Test 7: `/tmp/fx/t7.log`, `/tmp/fx/t7-global.txt`, the two
  `t7-vkcube*.png`, `t7-kms-fs.txt`, and the grep output (or the whole
  `t7-vkcube.trace` if something went wrong)
- for Test 8: both `/tmp/fx/t8-*.txt`, and the `t8-*-inner.log`,
  `t8-*-host.log` and `t8-*.png` files beside them; for Part B,
  `/tmp/fx/t8b.txt`, both `t8b-*.log` and `t8b-*.png`, your desktop's own
  screenshot, and which desktop it was
- for Test 9: the whole `/tmp/fx/t9a`, `/tmp/fx/t9a-diag` and
  `/tmp/fx/t9a-gpu` directories (raw TSVs and every `inner.log`),
  `/tmp/fx/t9a.md`, and `/tmp/fx/t9b.tsv` with a note of which session each
  block of lines came from
- for Test 6: `/tmp/fx/t6-table-*.txt`, `/tmp/fx/t6-*.log`,
  `/tmp/fx/t6-gears.trace` (or just its `add(` lines), `t6-gears.png`,
  `t6-mpv.log`, `t6-mpv.png`, `t6-kms-mpv.txt`; for Part C `t6c.log`,
  both `t6c-*.trace` (or their `tranche_*`, `add(` and `presented(` lines),
  `t6c-kms-*.txt`, `t6c-fs.png`, and the grep output
- for Test 10: `/tmp/fx/t10.log`, `/tmp/fx/t10-dmabuf-fds.txt`, `/tmp/fx/t10-planes.txt` and `/tmp/fx/t10-vkcube.trace`

Raw logs beat a summary: harness artifacts that looked exactly like the bug
have misled this runbook more than once.
