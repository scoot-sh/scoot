# Promo screenshots and clips

`scripts/promo-shots.sh` makes promo screenshots and short clips. They show
native scoot running real apps on one shipped look. Re-run it every
release, and after a look changes.

```sh
cargo build -p scoot -p scoot-look -p scootbg -p scootbar -p scootnotify -p scootlaunch -p scootlock
scripts/promo-shots.sh stills afterglow ~/promo   # PNGs at three sizes
scripts/promo-shots.sh clips  afterglow ~/promo   # MP4, GIF and WebP
scripts/promo-shots.sh all    linen     ~/promo   # both
```

It needs nix and unprivileged user namespaces. The apps, fonts and tools
(fastfetch, btop, Helix, yazi, lazygit, foot, grim, wtype, ffmpeg,
util-linux, Inter, JetBrains Mono, Nerd Font symbols) come from the nixpkgs rev that
`flake.nix` pins. They are fetched on the first run and kept out of the dev
shell. A run of `all` takes about ten minutes.

## What it writes

`stills` writes `OUT/LOOK/SIZE/NAME.png` (lossless):

| Size | Output |
| --- | --- |
| `4k` | 3840x2160 at scale 2 |
| `1080p` | 1920x1080 |
| `ultrawide` | 3440x1440 |

| Name | Shows |
| --- | --- |
| `hero` | fastfetch alone on a workspace, with a scoot wordmark for a logo |
| `duo` | Helix on `crates/scoot-core/src/layout.rs` beside btop |
| `trio` | lazygit (a third), yazi (a half) and `git log --graph` (a third): wider than the screen, so the history runs off the right edge |
| `launcher` | scootlaunch searching `he` over the duo |
| `notification` | three scootnotify cards over the duo |
| `switcher` | the window switcher held open |
| `lock` | scootlock |

`clips` records at 1920x1080 and writes `OUT/LOOK/clips/NAME.mp4`
(H.264, constant 60 fps), `NAME.gif` (960 px wide, 25 fps) and
`NAME.webp` (the same size), plus `capture.txt`:

| Name | Shows |
| --- | --- |
| `columns` | focus walking right to the end of a four-column strip (`Super+L`), so the off-screen columns slide in and the first ones leave on the left, back again (`Super+H`), then a workspace switch and back (`Super+Ctrl+J/K`) |
| `switcher-alt`, `switcher-super` | Alt or Super held, Tab tapped three times, then released |
| `launcher` | scootlaunch opening, `btop` typed, Escape, then a notification arriving |
| `lock` | `Super+Escape`, the password typed, unlocked |

Each session's logs go in a `logs/` directory beside its output. The
script never overwrites: if a size directory (or `clips/`) it would write
already exists under `OUT/LOOK`, it stops before doing anything. Remove it,
or pick another `OUT`.

| Variable | Default | Meaning |
| --- | --- | --- |
| `BIN` | `$CARGO_TARGET_DIR/debug`, else `target/debug` | where the scoot binaries are |
| `SIZES` | `4k 1080p ultrawide` | the sizes `stills` shoots |
| `CLIP_SIZE` | `1080p` | the size `clips` records at |
| `NIXPKGS` | the `flake.nix` rev, as a shallow `git+https` ref | where the apps come from |
| `SETTLE` | `2` | seconds a new window gets to draw before the wait for a quiet screen |

## Clips stutter where capture is slow

Read `capture.txt` before you use a clip. It gives the frames per second the
capture really caught. scoot offers only `ext-image-copy-capture-v1` with
shm buffers, so neither wf-recorder (which needs wlr-screencopy) nor
wl-screenrec (which finds no format to use) can record it. The script runs
grim in a loop instead and stamps each frame with the wall clock, so a clip
keeps real time but repeats frames where the capture fell behind.

On a loaded 4-CPU box that came to 13–20 frames per second, so slides
visibly stutter. The script warns below 50. Those clips show what the
motion is, but they are not promo quality.

## Neutral by construction

The script re-runs itself inside new user, mount, UTS, PID and network
namespaces. Inside them:

- The user is `scoot`, in a fake `/etc/passwd` and `/etc/group`, and the
  hostname is `scoot`. fastfetch, lazygit, btop and scootlock read these
  through the passwd database, not `$USER`.
- `HOME` and `XDG_*` are a scratch directory, removed on exit.
- The system bus and nscd are hidden, so no Bluetooth device or account
  name gets through. The only network link is a placeholder `eth0`, so the
  bar shows no Wi-Fi name, and `/sys` is remounted for that network, so
  nothing reads the host's interface counters.
- fastfetch shows a scoot wordmark and only what the session is
  (compositor, look, terminal, font, shell, display). The host's distro,
  kernel, CPU, memory and uptime describe the machine the script ran on,
  so they stay out. For the same reason btop shows only its process list,
  not its CPU, memory and network boxes.
- The process list holds only the session, so btop shows no host process.
  Before the session starts the script re-runs itself from fixed paths:
  the scratch directory at `/tmp/scoot` (binaries in `/tmp/scoot/bin`),
  the checkout at `/tmp/src` and the output at `/tmp/out`. So no command
  line holds your home, checkout, build or temp path, wherever you run it
  from. Before every shot and clip it checks `/proc` for any command line
  that names one of those paths, and stops if it finds one.
- The repo the apps show is a copy of this checkout's last eight commits,
  re-committed as `scoot <scoot@scoot>` with the subjects and dates kept.
  The newest commit's change is left uncommitted, so lazygit and
  `git diff` have something to show.
- `/etc/pam.d` is a throwaway with one `scootlock` service. It accepts
  `scoot` through `pam_exec`, for the unlock clip. The real `/etc/pam.d` is
  never touched: the bind mount exists only in the namespace.

If the namespaces can't be made, the script stops; it never shoots
without them. Still, look over every shot at 100% before it goes anywhere.

## How it drives the session

- The session starts once scootbg reports its wallpaper drawn, so no shot
  catches a bare background.
- Windows are spawned with `scoot msg action spawn`. A window counts as
  ready once `scoot msg windows` lists it with a size, `SETTLE` has passed
  and `scoot msg wait-idle --quiet-ms 400` has returned.
- Keys go through scoot's IPC input injection (`scoot msg key`,
  `scoot msg type`), which uses the default binds.
- The switcher clips are the exception. IPC `key` presses and releases a
  whole combo at once, which would commit the switcher at once, so there
  `wtype` holds Alt or Super on a virtual keyboard. The clips session turns
  on `[virtual_input] enabled` and `binds` for that.
- The config is zero-config except for the output scale and
  `column_widths = [0.3333, 0.5, 0.6667, 1.0]`, so three columns fit on
  one screen.
- Helix and btop use the look's own leaves (`apps/helix.toml`,
  `apps/btop.theme`), wired the way `scoot look apply` tells a user to wire
  them. foot uses the look's foot config. yazi, lazygit and fastfetch use
  the terminal palette.
- Each clip is cut to its action: from 0.3 s before the first input to
  0.5 s after the last, using the wall-clock stamp on every captured
  frame. Each lands between 3 and 8 seconds.
- No login screen: scootgreet is today a headless login for agents and VM
  tests, with no graphical greeter to shoot. Add one when it has a screen.
- No cava: it draws nothing without audio.

## What it expects of the host

The script makes no distro assumptions, so it runs unchanged inside a
NixOS guest. It needs:

- `bash` at `/usr/bin/env bash`, `nix` with flakes on `PATH`, and the
  checkout's own `flake.nix` (for the nixpkgs rev).
- Unprivileged user namespaces (`kernel.unprivileged_userns_clone` or the
  distro's equivalent left on). Everything else, `unshare` and `mount`
  included, comes from the pinned nixpkgs.
- `/etc/passwd`, `/etc/group` and `/etc/nsswitch.conf` to mount over
  (regular files or symlinks, as on NixOS), and `/etc/pam.d` for the unlock
  clip. Without `/etc/pam.d` the unlock clip is skipped.
- `/bin/sh`, for the throwaway PAM service's password check.
- A writable `$TMPDIR` (default `/tmp`) for the scratch directory. Any
  length works: inside the namespaces it is always `/tmp/scoot`.
