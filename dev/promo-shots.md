# Promo screenshots and clips

`scripts/promo-shots.sh` makes promo screenshots and short clips. They show
native scoot running real apps on one shipped look. Re-run it every
release, and after a look changes.

```sh
cargo build --release -p scoot -p scoot-look -p scootbg -p scootbar -p scootnotify -p scootlaunch -p scootlock
scripts/promo-shots.sh stills afterglow ~/promo   # PNGs at three sizes
scripts/promo-shots.sh clips  afterglow ~/promo   # MP4, GIF and WebP, and the tour
scripts/promo-shots.sh all    linen     ~/promo   # both
```

To show scoot on NixOS, run the same script [in a NixOS VM](#on-nixos).

It needs nix and unprivileged user namespaces. The apps, fonts and tools
(`scripts/promo-packages`: fastfetch, btop, Helix, yazi, lazygit, foot, wtype, ffmpeg,
util-linux, Inter, JetBrains Mono, Nerd Font symbols) come from the nixpkgs rev that
`flake.nix` pins. They are fetched on the first run and kept out of the dev
shell. A run of `all` takes about ten minutes.

Each run writes a new set and moves `OUT/LOOK/latest` to it; see
[Re-running](#re-running).

## What it writes

`stills` writes `SET/SIZE/NAME.png` (lossless), where `SET` is the run's
set (`OUT/LOOK/latest` once the run is done):

| Size | Output |
| --- | --- |
| `4k` | 3840x2160 at scale 2 |
| `1080p` | 1920x1080 |
| `ultrawide` | 3440x1440 |

| Name | Shows |
| --- | --- |
| `hero` | fastfetch alone on a workspace, with a scoot wordmark for a logo, or on NixOS the NixOS logo and OS line |
| `duo` | Helix on `crates/scoot-core/src/layout.rs` beside btop |
| `trio` | lazygit (a third), yazi (a half) and `git log --graph` (a third): wider than the screen, so the history runs off the right edge |
| `launcher` | scootlaunch searching `he` over the duo |
| `notification` | three scootnotify cards over the duo |
| `switcher` | the window switcher held open |
| `lock` | scootlock |

`clips` records at 1920x1080 and writes `SET/clips/NAME.mp4`
(H.264, constant 60 fps), `NAME.gif` (960 px wide, 25 fps) and
`NAME.webp` (the same size), plus `capture.txt`:

| Name | Shows |
| --- | --- |
| `opening` | the session coming up: the wallpaper alone, then the bar arriving, then Helix, btop, lazygit and yazi opening one at a time with scoot's open animation, more than fit, so the strip scrolls as they open |
| `notification` | a scootnotify card sliding in, dismissed, then the notification centre opening with it in the history, and closing |
| `columns` | focus walking right to the end of a four-column strip (`Super+L`), so the off-screen columns slide in and the first ones leave on the left, back again (`Super+H`), then a workspace switch and back (`Super+Ctrl+J/K`) |
| `switcher-alt`, `switcher-super` | Alt or Super held, Tab tapped three times, then released |
| `launcher` | scootlaunch opening, `btop` typed, then Escape |
| `lock` | `Super+Escape`, the password typed, unlocked |

It also writes `tour.mp4` (H.264) and `tour.webm` (VP9): the `opening`,
`notification`, `columns`, `switcher-super` and `lock` clips joined end
to end with hard cuts, silent, about 25 seconds. A clip that was not made
(no `lock` without a throwaway PAM service) is left out, and the script
says so. To re-make the tour from clips already recorded, without a new
session, see [Re-running](#re-running).

Use release builds. While a lock starts, scoot shows black until
scootlock's first frame is up, so nothing of the desktop shows. A
release scootlock is up within one captured frame (0.07 s at the
capture's 20 frames per second). A debug one takes about 0.4 s, a black
gap the lock clip and the tour show. The script picks the release
binaries when all seven are built, warns when it falls back to debug, and
warns when a debug binary is newer than its release one.

Each session's logs go in a `logs/` directory beside its output (`SET/1080p/logs/`, `SET/clips/logs/`).

| Variable | Default | Meaning |
| --- | --- | --- |
| `BIN` | `release/` under `$CARGO_TARGET_DIR` (else `target/`) if all seven binaries are there, else `debug/` | where the scoot binaries are |
| `SIZES` | `4k 1080p ultrawide` | the sizes `stills` shoots |
| `CLIP_SIZE` | `1080p` | the size `clips` records at |
| `NIXPKGS` | the `flake.nix` rev, as a shallow `git+https` ref | where the apps come from |
| `PROMO_APPS` | unset | the packages in `scripts/promo-packages`, already built, as space-separated store paths. nix is then not needed. The [NixOS VM](#on-nixos) sets it |
| `PROMO_COMMIT` | `HEAD` | the commit whose history the apps show (see [Neutral by construction](#neutral-by-construction)) |
| `SETTLE` | `2` | seconds a new window gets to draw before the wait for a quiet screen |

## On NixOS

`nix run .#promo` boots a NixOS VM built from this flake and runs the same
script in it, so fastfetch shows the NixOS logo and OS line because that is
the system it runs on. Never get there by editing `/etc/os-release` or a
picture.

```sh
nix run .#promo -- all afterglow ~/promo
nix run .#promo -- --only hero,duo stills linen ~/promo
```

The set lands in `OUT/LOOK` as any other, and `SIZES`, `CLIP_SIZE`,
`SETTLE` and `PROMO_COMMIT` work as above. What differs:

- It shoots `HEAD`, with release binaries built from the checkout, so it
  refuses a checkout with uncommitted changes.
- It takes a shipped look's name and `--only`. For your own look, config or
  bar, or for `--replace` and `--stitch`, use the script itself.
- Clips need `/dev/kvm`. Without it the VM is emulated: `stills` still runs,
  slowly, and `clips` and `all` are refused.
- The VM uses 4 cores and 8 GB of memory. Its disk goes in `$TMPDIR`
  (default `/tmp`) and is deleted when it ends.

CI runs it by hand only, one job per look, and keeps each set as an
artifact for 14 days:

```sh
gh workflow run promo.yml -f look=both -f mode=all
gh run download RUN_ID --dir ~/promo-ci
```

`-f commit=SHA` sets `PROMO_COMMIT`. Add `--ref BRANCH` to shoot a branch.
Check each clip's line in `capture.txt` (the run's log prints it). On the
hosted runners the stills are promo quality, but some clips are not: the
notification clip had 4 to 16 hitches in every run, and the launcher and
lock clips from 0 to 18. Run it again, or record those on a faster or
quieter machine.

The VM is `nix/promo.nix`, and `scripts/promo-nixos.sh` is the part that
runs outside it. `nix flake check` evaluates the VM but does not build it.

## Re-running

Run it again with the same arguments and it makes a new set; it never
writes into an old one.

```
OUT/LOOK/
  .promo-shots                 marker: this script made the directory
  latest -> runs/20261212T101500Z
  runs/
    20261211T090000Z/          an earlier set, kept
    20261212T101500Z/          .promo-shots, 1080p/, clips/
    .20261212T120000Z.partial/ a run that failed or is still going
```

A run writes into `runs/.STAMP.partial` and is renamed to `runs/STAMP`,
with `latest` moved to it, only once everything succeeded. A run that
fails leaves `latest` where it was and keeps its partial set for the
logs. `STAMP` is the UTC start time. Run one look at a time: a
`--replace` deletes every other set of the look, including another run's
partial set, and that run then stops without moving `latest`.

The script only writes into an `OUT/LOOK` that it made itself (it holds
`.promo-shots`) or that is empty, and refuses a `runs` that is a symlink.
Anything else it refuses, so pick another `OUT`.

| Option | Does |
| --- | --- |
| `--only NAME[,NAME...]` | shoots only those stills or clips, into a new set. `tour` re-stitches the tour from that run's clips, so `--only notification,tour` re-records one clip and rebuilds the tour |
| `--replace` | once the new set is done, deletes the look's other sets, failed partials included. It deletes only directories holding `.promo-shots` and says which others it left. A run that fails deletes nothing |
| `--stitch DIR` | re-makes the tour without a session. Given a look directory (`~/promo/afterglow`), it takes the newest copy of each tour clip across the finished sets (never a `.partial` one) and writes a new set holding only the tour, warning when those sets' `run.json` name a different look, config or bar. Given a `clips/` directory, it writes the tour there, and refuses if one exists |

```sh
scripts/promo-shots.sh --only notification clips afterglow ~/promo
scripts/promo-shots.sh --stitch ~/promo/afterglow
scripts/promo-shots.sh --replace all afterglow ~/promo
```

Each set holds a `run.json` saying what it was made from: the look, where
it came from (`shipped` or `path`) and a sha256 over its files, sha256s of
the `--config` and `--bar` files, the commit the apps show, whether the
checkout had uncommitted changes, the mode, `--only`, the sizes and whether
the binaries were release or debug builds. It names no path on your
machine. A `--stitch` set's `run.json` lists the clips it joined.

### What changes from run to run

With the same checkout, binaries, look and `PROMO_COMMIT`, the windows,
layout, text and colors come out the same. These still vary:

- The clock: the bar, scootlock and the notification times show the time
  the run happened. Pinning it would need a fake clock in every client.
- Frame timing: the clips are timed by the compositor's 60 Hz frame grid,
  but the apps (and the script's pauses) run on the wall clock, so frames
  land at slightly different moments and clip lengths can differ by a
  frame or two. A busy machine shows as hitches (see `capture.txt`).
- btop's process list: process ids and CPU figures.
- The history the apps show follows `HEAD`. Set `PROMO_COMMIT` (any
  commit-ish, such as a release tag) to pin it.

## Your own look, config and bar

Edits show on the next run with no other step. The session reads the
looks straight from the checkout's working tree, uncommitted changes
included, so an edit to `looks/afterglow/look.toml` (colors, opacity, the
bar's shape) is in the next shot. Code edits are different: the apps show
a copy of committed history (`HEAD`, or `PROMO_COMMIT`), and the binaries
are whatever `BIN` holds, so rebuild after changing them.

To try something without editing the checkout:

| Argument | Does |
| --- | --- |
| a path as `LOOK` | uses that look directory (any argument holding a `/`, such as `./dusk` or `~/looks/dusk`). It goes in under the `name` its `look.toml` gives, shadowing a shipped look of that name, and the set is written to `OUT/NAME`. Symlinks inside it are followed and the files they point at copied in. A look named like a shipped one shares its `OUT/NAME`, so `--replace` there deletes the shipped look's sets too; give your copy its own name |
| `--config FILE` | your scoot `config.toml`, merged into the session's. The script still sets `[output] scale`, `[layout] column_widths` and `default_column_width`, and the clips' `[virtual_input]`, and drops `[[outputs]]` and `[autostart]`, since the shots depend on them (the script starts the bar, wallpaper and notifications itself; an autostarted bar would be up before the opening shows it arriving). Everything else passes through. Clips press the default binds, so a config that rebinds them changes what a clip does |
| `--bar FILE` | your scootbar `bar.toml`. scootbar must accept it (`scootbar daemon --check`) or the run stops |

```sh
scripts/promo-shots.sh --only hero,duo stills ~/looks/dusk ~/promo
scripts/promo-shots.sh --config ~/scoot.toml --bar ~/bar.toml all afterglow ~/promo
```

These are copied into the scratch directory before the session starts,
so inside they sit at fixed paths, and their real paths join the ones the
process-list check refuses. If scoot cannot parse the merged config, the
run stops rather than shoot on defaults.

## Read capture.txt before you use a clip

Clips are recorded with `scoot record`, which holds one
`ext-image-copy-capture-v1` session for the whole clip and writes a
constant 60 fps stream. Under `--headless`, scoot draws on an exact 60 Hz
grid and stamps each captured frame with its grid time, so the clip plays
at the speed it happened however long a frame took to capture. A frame
the machine could not draw or copy in time repeats the frame before it.

`capture.txt` has a line per clip: its frames, the fresh ones (frames
where the screen changed), and the hitches. A hitch is a frame that came
one to three slots after the frame before it while the screen was
moving, the stutter of a machine that fell behind. A still screen is not
a hitch, and neither is the first change after one. The script warns above
three hitches, and a clip with that many is not promo quality: re-run it
on a quieter machine. wf-recorder (which needs wlr-screencopy) and
wl-screenrec (which needs dmabuf) cannot record scoot, and grim in a loop
reached only 13 to 24 frames a second.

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
  (compositor, look, terminal, font, shell, display). On NixOS, by the
  `ID` in `/etc/os-release`, it shows the NixOS logo and the OS line
  instead of the wordmark. Any other host's distro, and every host's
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
- The opening is recorded from the moment scoot answers IPC. By the first
  captured frame the wallpaper is already up, so the clip opens on the
  wallpaper alone and the bar arrives on camera. Its windows are spawned without the
  `SETTLE` wait: each gets the time its open animation and first frame
  take, then the next opens.
- No login screen: scootgreet is today a headless login for agents and VM
  tests (`scootgreet login`), with no Wayland client or screen to shoot.
  scootui's login parts (avatar, user and session pickers, power menu)
  are library code no binary draws yet. The login clip waits for the
  graphical greeter ([YAC-527](https://linear.app/yackey-labs/issue/YAC-527)).
- No cava: it draws nothing without audio.

## What it expects of the host

The script makes no distro assumptions, so it runs unchanged inside a
NixOS guest. It needs:

- `bash` at `/usr/bin/env bash`, and `nix` with flakes on `PATH` and the
  checkout's own `flake.nix` (for the nixpkgs rev), or `PROMO_APPS`.
- Unprivileged user namespaces (`kernel.unprivileged_userns_clone` or the
  distro's equivalent left on). Everything else, `unshare` and `mount`
  included, comes from the pinned nixpkgs.
- `/etc/passwd`, `/etc/group` and `/etc/nsswitch.conf` to mount over
  (regular files or symlinks, as on NixOS), and `/etc/pam.d` for the unlock
  clip. Without `/etc/pam.d` the unlock clip is skipped.
- `/bin/sh`, for the throwaway PAM service's password check.
- A writable `$TMPDIR` (default `/tmp`) for the scratch directory. Any
  length works: inside the namespaces it is always `/tmp/scoot`.

## The site and README tour

The docs site's homepage plays the afterglow tour right under its hero, and the
README shows its poster, linked to the site. Both come from one promo set:

```sh
PROMO_COMMIT=<a good-looking commit> scripts/promo-shots.sh --replace all afterglow ~/promo
scripts/promo-site-assets.sh --built-from "$(git rev-parse HEAD)" ~/promo/afterglow/latest
```

`--built-from` names the commit the release binaries were built from (the
set's `run.json` records only the commit the apps show). It must be on
`origin/main` when the clone has that ref, so fetch first if it just landed. It writes:

| File | What |
| --- | --- |
| `site/public/tour/tour.webm` | VP9, 1280x720, no audio: what browsers pick first |
| `site/public/tour/tour.mp4` | H.264, 1280x720, no audio, faststart: the fallback |
| `site/public/tour/tour-poster.webp` | the frame at `--poster-at` (default 9.5 s: Helix, btop and a notification) |
| `site/public/tour/tour.json` | provenance: `--built-from`, the commit the apps show, the look, the binaries |
| `docs/assets/tour-poster.webp` | the same frame under a play badge, for the README |

It also points the commit link in both captions (the tour's figcaption in
`site/src/content/docs/index.md`, the line under the README poster) at
`--built-from`. Commit the lot together.

It refuses, and writes nothing, when the set has no `clips/tour.mp4` or
`run.json`, has a `run.json` that is not one JSON object, was made with debug binaries (a `--stitch` set records none, so
give it the set that recorded the clips), shows an unpinned commit (set
`PROMO_COMMIT`), came from a checkout with uncommitted changes, or is not
afterglow (the captions credit afterglow's wallpaper, ESO/M. Kornmesser,
CC BY 4.0). It also refuses when a video comes out over 3 MB or a poster
over 250 KB, the budgets `site/scripts/test-tour-hero.mjs` holds the
committed files to. If the tour's content changes, update the video's
`aria-label` in `index.md` and the poster's alt text in `README.md` by
hand.

The current tour was captured with grim in a loop at about 24 frames a
second, so motion stutters a little. Clips are now recorded at 60 fps
(see [Read capture.txt before you use a clip](#read-capturetxt-before-you-use-a-clip)); re-run the two commands
above to replace it.
