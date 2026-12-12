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
(fastfetch, btop, Helix, yazi, lazygit, foot, ReGreet, accountsservice,
grim, ffmpeg, Inter, JetBrains Mono, Nerd Font symbols, Adwaita icons) come from the nixpkgs rev that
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
| `hero` | fastfetch alone on a workspace |
| `duo` | Helix on `crates/scoot-core/src/layout.rs` beside btop |
| `trio` | lazygit, yazi and `git log --graph`, a third of the screen each |
| `launcher` | scootlaunch searching `he` over the duo |
| `notification` | three scootnotify cards over the duo |
| `switcher` | the window switcher held open |
| `login` | ReGreet with the look's sheet, font and wallpaper (demo mode) |
| `lock` | scootlock |

`clips` records at 1920x1080 and writes `OUT/LOOK/clips/NAME.mp4`
(H.264, constant 60 fps), `NAME.gif` (960 px wide, 25 fps) and
`NAME.webp` (the same size), plus `capture.txt`:

| Name | Shows |
| --- | --- |
| `columns` | focus walking right across four columns (`Super+L`), then a workspace switch and back (`Super+Ctrl+J/K`) |
| `switcher-alt`, `switcher-super` | Alt or Super held, Tab tapped three times, then released |
| `launcher` | scootlaunch opening, `btop` typed, Escape, then a notification arriving |
| `lock` | `Super+Escape`, the password typed, unlocked |
| `login` | the login screen, the password typed, then the desktop |

Each session's logs go in a `logs/` directory beside its output.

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
- The system bus, nscd and `/var/lib` are hidden, so no Bluetooth device or
  account name gets through. The login screen gets a private system bus
  of its own, with `accounts-daemon` reading the fake passwd file. The only network link is a placeholder `eth0`, so the
  bar shows no Wi-Fi name.
- The process list holds only the session, so btop shows no host process.
  The scoot binaries are mounted under the scratch directory, so no command
  line shows your build path.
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
- The login screen is ReGreet in `--demo` mode, which takes the password
  `pass`. Its sheet comes from `docs/examples/LOOK/regreet.css`, and its
  dark setting, font and wallpaper come from the look, as the NixOS greeter
  module builds them. It runs fullscreen inside the headless session,
  whereas a real greeter runs under cage. The login clip presses
  Return to reach the password prompt, types `pass`, then closes the
  greeter to show the desktop.
- No cava: it draws nothing without audio.
