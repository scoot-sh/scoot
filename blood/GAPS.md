# What the Rust scoot does and Blood's does not

Read on 2026-12-24 in the code, not in the other files here. Nothing was built or run.

**How it was checked.** Config keys and command lines were taken from `site/config-keys/`
and `site/cli-help/`, which Rust tests hold to the programs. Each name was then looked for in
Blood's source, tests left out, here and in the five worktrees beside this one. So a row says
that the code is not there. That a thing is *not* listed says only that its name was found, not
that it behaves the same. Rows marked **(from notes)** rest on a worktree's own notes.

**Where** says who has it: `wear`, `popups`, `seat`, `dmabuf` or `xwayland` (each
`scoot-wt-blood-NAME`, not merged here), or **nobody**.
**Size**: S is under a day of an agent's hours, M a few days, L more.
Rust places are under `crates/`, Blood's under `blood/`.

## In short

| | In worktrees | Nobody has it |
|---|---|---|
| Compositor | 4 | 15 |
| Bar | 7 | 4 |
| Launcher, notifications, lock, login, `scoot look` | 4 | 5 |
| Packaging and checks | 0 | 6 |
| **Together (45 rows)** | **15** | **30** |

Nothing is missing by name in: IPC requests, events and actions (all are there), the default key
bindings (the same list), `scoot msg`, `scootbg`'s commands, `scoot-look`, the portal,
the config keys of the launcher, notifications, lock and looks, and the D-Bus names used.

## The compositor (`scoot`)

| # | What is missing | Rust | Blood place | Where | Size | What waits for it |
|---|---|---|---|---|---|---|
| C1 | **No wallpaper from the settings or a look.** `[wallpaper]` is checked, then "no effect"; Rust runs `scootbg apply-config` | `scoot/src/compositor/wallpaper.rs:256` | `scoot/options.blood:163`, `scoot/change.blood:7` | nobody | M | C2, every change of look |
| C2 | `reload --wait-wallpaper` answers at once; `look_apply` does not name "wallpaper" (the second from notes) | `scoot/src/compositor/ipc/connection.rs:654` | `scoot/obey.blood:111` | nobody | S | after C1 |
| C3 | **Real screens in full**: several at once, plugging, screen power, night light, tablets, touchpad gestures and the six `[gestures]` keys | `scoot/src/compositor/tty/hotplug.rs:77`, `scoot/src/compositor/gesture.rs:118`, `scoot/src/compositor/tablet.rs:108` | `scoot/tty.blood`, `scoot/seatd.blood` | `seat` | L | C6, C9, daily use |
| C4 | **Programs that draw with a GPU** (`zwp_linux_dmabuf_v1` 6) | `scoot/src/compositor/dmabuf.rs:484` | `scoot/globals.blood:4` | `dmabuf` | L | C6, C10, video, games |
| C5 | **X11 programs**: `--xwayland`, `[xwayland] enabled`, `fractional`, two protocols | `scoot/src/cli.rs:288` | `scoot/args.blood:51` | `xwayland` | L | |
| C6 | **The GPU's frames shown without copying them back**: `auto` never picks the GPU on a real screen, no window goes straight to the screen, no pointer plane | `scoot/src/compositor/tty/scanout.rs:664`, `scoot/src/compositor/render/primary_direct.rs:195`, `scoot/src/compositor/render/cursor_plane.rs:101` | `scoot/renderer.blood:60`, `scoot/drm.blood` | nobody | L | needs C3 and C4, and real hardware to try |
| C7 | **Remote control (VNC)**: `zwlr_virtual_pointer_manager_v1` 2, `zwp_virtual_keyboard_manager_v1` 1, `[virtual_input] enabled`, `binds` | `scoot/src/compositor/virtual_input.rs:228` | `scoot/globals.blood:4`, `scoot/hands.blood` | nobody | M | wayvnc, webtops, agents |
| C8 | **A hangup signal should read the settings again.** Only TERM and INT are caught, so by the code SIGHUP ends the session, with all windows in it (not run) | `scoot/src/compositor/sighup.rs:121` | `scoot/sys.blood:245` | nobody | S | |
| C9 | Explicit sync (`linux-drm-syncobj-v1`) is written, but `--tty` does not offer it (from notes) | `scoot/src/compositor/drm_syncobj.rs:230` | `scoot/server.blood` | `dmabuf`, switch open | S | after C3 and C4 |
| C10 | With two outputs and `--renderer gpu` the CPU draws (from notes) | `scoot/src/compositor/render.rs` | `scoot/glass.blood` | nobody | M | C6 |
| C11 | **Programs are not told what desktop this is**: `XDG_CURRENT_DESKTOP`, `XDG_SESSION_TYPE`, `XDG_SESSION_DESKTOP` | `scoot/src/compositor/mod.rs:568` | `scoot/main.blood:148` | nobody | S | portals, screen sharing |
| C12 | **`scoot record`** | `scoot/src/cli.rs:863`, `scoot/src/record.rs` | `scoot/main.blood:32` | nobody | M | promo clips, agents |
| C13 | `--print-default-config [--write]` | `scoot/src/cli.rs:857`, `scoot/src/compositor/config.rs:2076` | `scoot/args.blood:32` | nobody | S | best after shape 1 |
| C14 | `scoot --version` | `scoot/src/cli.rs:856` | `scoot/args.blood:26` | nobody | S | P2 |
| C15 | `scoot help`, `help config`, `help TOPIC`, `--help --json`; `--help` is one short page | `scoot/src/cli.rs:456` | `scoot/main.blood:4` | nobody | S | agents read the JSON |
| C16 | Night light and mode setting by atomic commits, which Apple's display driver needs | `scoot/src/compositor/tty/ctm.rs:59` | `scoot/drm.blood` | nobody | M | after C3, needs hardware |
| C17 | `--nested`: touchpad gestures from the host | `scoot/src/compositor/nested.rs:577` | `scoot/nested.blood` | nobody | S | after C3 |
| C18 | `--nested`: GPU frames handed to the host as dma-bufs | `scoot/src/compositor/nested.rs:713` | `scoot/nested.blood` | nobody | M | after C4 |
| C19 | `RUST_LOG` picks how much is logged; Blood has no levels | `scoot/src/compositor/mod.rs:827` | `scoot/main.blood` | nobody | S | |

Not gaps, though older notes say so: moving windows by their own frame (`scoot/window.blood:201`),
`--private-look`, 64 control connections and lines of 1 MiB (`scoot/desk.blood:36`). Neither
version has touch, plans from `wlr-output-management`, or captures of one window.

## The bar (`scootbar`)

| # | What is missing | Rust | Blood place | Where | Size | What waits for it |
|---|---|---|---|---|---|---|
| B1 | **Popups**: volume, microphone, network with its password line, power | `scootbar/src/daemon/popup/mod.rs:113` | `scootbar/bar.blood` | `popups` | L | B2, B3, B4, B7 |
| B2 | **Tray menus** | `scootbar/src/modules/tray/mod.rs:665` | `scootbar/tray_menus.blood` | `popups` | in B1 | |
| B3 | **Tooltips**; `tooltip-delay` is read and dropped | `scootbar/src/daemon/popup/tooltip.rs:61` | `scootbar/style.blood:112` | `popups` | in B1 | |
| B4 | **Toasts**: `msg toast` says yes and draws nothing | `scootbar/src/daemon/popup/toast.rs:45` | `scootbar/answers.blood` | `popups` | in B1 | the volume keys' display |
| B5 | **Looks**: the `[look]` layer, fades between two | `scootbar/src/look.rs:57`, `scootbar/src/daemon/fade.rs:56` | `scootbar/style.blood` | `wear` | L | B7 |
| B6 | The `looks` module; naming it refuses the file here | `scootbar/src/modules/looks/mod.rs:62` | `scootbar/module.blood:27` | `wear` | M | B7 |
| B7 | **The picker of the `looks` module** (from notes) | `scootbar/src/modules/looks/mod.rs:377` | `scootbar/sheets.blood` in `popups` | nobody | S | both merged |
| B8 | `bar.font-weight`, `bar.fallback-fonts` | `scootbar/src/config.rs:76`, `scootbar/src/config.rs:104` | `scootbar/style.blood` | `wear` | M | icon fonts |
| B9 | **Settings on the command line**: 15 flags of `daemon` (`--left`, `--center`, `--right`, `--outputs`, `--layer`, `--edge`, `--exclusive`, `--height`, `--margin`, colors, `--font-size`, `--padding`, `--spacing`, `--clock-format`) | `scootbar/src/cli.rs:977` | `scootbar/main.blood:66` | nobody | S | shape 4 |
| B10 | `help daemon`, `help msg`, `--help --json` | `scootbar/src/help.rs:19` | `scootbar/main.blood:40` | nobody | S | with B9 |
| B11 | `bar.motion`, `motion-bounce`, `motion-duration-ms`: read by `wear` and by `popups`, each its own way, so the merge must choose | `scootbar/src/config.rs:30` | `scootbar/style.blood` | nobody has both | S | B1 with B5 |

## The other programs

| # | What is missing | Rust | Blood place | Where | Size | What waits for it |
|---|---|---|---|---|---|---|
| A1 | **`scootlaunch --looks`**, the gallery, and `--looks-msg` | `scootlaunch/src/looks.rs:23` | `scootlaunch/main.blood:24` | `wear` | L | Super+Shift+P opens it |
| A2 | A look's shadow and motion on the launcher | `scootlaunch/src/motion.rs:30` | `scootlaunch/look.blood` | `wear` | M | |
| A3 | `scoot look watch`, `install`, `target add` | `scootctl/src/look/watch.rs:41`, `scootctl/src/look/install.rs:79`, `scootctl/src/look/target_add.rs:70` | `scootctl/main.blood:50` | `wear` | M | looks with a picture from the web |
| A4 | `scoot look preview --capture` | `scootctl/src/look/preview.rs:1` | `scootctl/looks/pick.blood:125` | `wear` | S | |
| A5 | **Frosted notifications and center**: a plain fill instead | `scootui/src/frost.rs:157` | `scootnotify/look.blood:59` | nobody | M | A6; needs scootbg's picture |
| A6 | Notifications do not follow "reduce transparency". The compositor tells of it; no program listens | `scootnotify/src/daemon.rs:653` | `scootnotify/screen.blood` | nobody | S | after A5 |
| A7 | **The lock finds no font by its family name**: only a file, else DejaVu. The greeter can (`scootui.draw.family`) | `scootlock/src/lock/mod.rs:339` | `scootlock/lock.blood:144` | nobody | S | looks without a font file |
| A8 | A look's own font for the big clock (`fonts.display`) on lock and login: the name is read, never used | `scootui/src/auth_screen/look.rs:276` | `scootui/draw/look.blood:176` | nobody | S | |
| A9 | `scootbg` ends cleanly on TERM, INT and HUP; Blood's catches none of them (by search) | `scootbg-mem/src/stop.rs:73` | `scootbg/daemon.blood` | nobody | S | |

Never tried with the real thing (from notes): PAM, greetd, logind, Orca, xdg-desktop-portal, any
real GPU driver. Rust's debugging variables (`SCOOTBG_DEBUG_*` and the like) are left out on purpose.

## Packaging and checks

No file outside `blood/` builds or installs a Blood program: `nix/blood.nix` holds only the
compiler. Rust itself has no shell completions and no man pages.

| # | What is missing | Rust | Blood place | Size | What waits for it |
|---|---|---|---|---|---|
| P1 | **Nix packages** of the nine programs, for the flake, its overlay and its apps | `flake.nix:305`, `nix/scootbar.nix:56`, `nix/scootlock.nix:35`, `nix/scootgreet.nix:30`, `nix/scootlaunch.nix:53`, `nix/scootnotify.nix:54`, `nix/scoot-globalshortcuts-portal.nix:46` | a new `nix/blood-apps.nix` | M | P3, P4 |
| P2 | A true version: all say `0.0.0` or `0.0.0-blood` | `crates/scoot-version/build_label.rs:58` | `scootkit/version.blood:5`, `scoot/obey.blood:46`, `scootbar/main.blood:3` | S | bug reports |
| P3 | NixOS and home-manager modules with a switch to the Blood packages. They take a package already, so little changes | `nix/modules/nixos.nix:258`, `nix/modules/home.nix` | `nix/modules/` | S | P1 |
| P4 | Units, D-Bus and session files (`resources/scoot-session`, `resources/systemd/user/scoot.service`, `packaging/arch/scootbar/scootbar.service` and so on) fit as they are if the names stay; to be tried, with PAM's service file for the lock and the login | `resources/`, `nix/modules/nixos.nix` | none | S | P1 |
| P5 | Debian, Fedora and Arch packages | `packaging/deb/build-deb.sh`, `packaging/rpm/scoot.spec`, `packaging/arch/` | same | M | P1, a build on glibc |
| P6 | CI: no job checks or tests `blood/`, and `ci.yml` has no path filter for it | `.github/workflows/ci.yml` | same | S | every merge |

## Crates

| Crate | In Blood |
|---|---|
| `scoot` | partly: the C rows |
| `scoot-core` | ported (`scoot-core`) |
| `scoot-ipc` | ported (`scoot-ipc`) |
| `scootctl` | partly here (A3, A4), whole in `wear` |
| `scoot-look` | ported (`scoot-look`) |
| `scoot-dbus` | ported (`scoot-dbus`) |
| `scoot-globalshortcuts-portal` | ported (`scoot-portal`) |
| `scoot-rt` | ported as far as used: `scootkit.ease`, `scoot-zone` |
| `scoot-xdg` | ported, twice (shape 5) |
| `scootbar` | partly: the B rows |
| `scootbg` | ported but for A9 |
| `scootbg-mem` | not needed as a package; A9 is the one part of it that shows |
| `scootlaunch` | partly here (A1, A2), whole in `wear` |
| `scootlock` | ported but for A7 and A8 |
| `scootnotify` | ported but for A5 and A6 |
| `scootgreet` | ported but for A8 |
| `scootui` | partly: popups in `popups`, frost nowhere |
| `scoot-version` | not at all (P2) |

## Still shaped like Rust

Against the guide of Blood 0.0.22. By what it would save, most first.

| # | Place | What | Better |
|---|---|---|---|
| 1 | `scoot/options.blood:101`, `scoot/options.blood:172`, `scoot/style.blood:7`, `scoot/reload.blood:86` | A setting is written in up to five places: its kind and default, the reader, the setter, the comparison at a reload, the struct. One forgotten goes unnoticed, and "no effect yet" is a string that is cut apart again | One `const` table of key, kind, default and "at start only", and an enum of keys that `match` must cover. C13 and `help config` come out of it |
| 2 | `scoot-ipc/request_json.blood:47`, `scoot-ipc/request_json.blood:128`, `scoot-ipc/response_json.blood:49`, `scoot-ipc/event_json.blood:5`, `scoot-ipc/action_json.blood:58` | Every message is written by hand twice, out and in: 1,581 lines, one reader of 216. Which fields must be there is a string of marks (`"!!~"`) beside the names | One table of fields for each message that both ways walk. Try `@derive(std.Json)` on the plain records first; whether it can give Rust's tags and refusals was not tried |
| 3 | `scoot/request.blood:25` | One function of 352 lines sends every request on, and 318 places in 43 files take the whole `World` to change | A function for each protocol, and parts that own their state, as `guard` and `motion` do. Then a model needs only its part |
| 4 | `scoot/args.blood:26`, `scootbar/main.blood:52`, `scootlock/cli.blood:55`, `scootnotify/words.blood:22`, `scoot-greet/cli.blood:109`, `scootbg/cli.blood:39` | Each program reads its flags by hand and holds its help as text beside that. `cli.Command` is used nowhere | `@derive(cli.Command)` where wording is free, else one shared table like `scootlaunch/args.blood:36`. Gives B9, B10, C14 and C15 |
| 5 | `scootkit/desktop.blood:4`, `scootkit/entry.blood:5` | Two readers of desktop files with the same limits, 514 lines: the launcher uses one, lock and login the other | Keep `entry`, whose refusals are an enum |
| 6 | `scootkit/font.blood:80`, `scootui/draw/font.blood:127` | Two font engines. Only the bar draws with the first, and lacks weights and fallbacks for it | `wear` has the bar on `scootui.draw` already. After its merge, take the last users off the old one (`scootkit/art.blood`, `scootkit/metrics.blood`, `scootlock/lock.blood`) and delete it |
| 7 | `scootctl/look.blood:11`, `scootctl/looks/ask.blood:16` | `scoot look`'s words are checked in one place and read again in another, with a second list of flags that take a value | Reading returns an enum with what each command needs, as `scootctl/request.blood` does |
| 8 | `scootctl/request_docs.blood:6`, `scootctl/action_docs.blood:6`, `scootctl/grammar_text.blood:1` | The 25 requests and 37 actions are listed again for help, and a third time as grammar; tests hold them together | Let the table of 2 carry the help line and the example |
| 9 | `scootkit/control.blood:46`, `scootlaunch/toggle.blood:28` | Every daemon's socket, and the launcher's "is one open already", depend on who comes first; neither package has a `pkg/verify` model | A model of claim, takeover and leaving, with `conform` against the real code |
| 10 | `scoot/change.blood:7` | A change of look is a child, a caller who waits, a way back and a reload. C1 adds a second child. No model | A core without I/O, walked by `explore`, before C1 is built on it |
| 11 | `scootbar/pulse.blood:43` | `want_level`, `send_level`, `level_of` and the same three for mute: wishes that contradict each other can be written down. The Rust bar has a known bug at this very place | `enum Wish { None, Waiting { device, value }, Sent { device, value } }`, one for each |
| 12 | `scoot/window.blood:4` | `mode` is 0, 1 or 2 by a comment; `fullscreen`, `maximized` and `floating` stand side by side with `visible`, `decided` and `owed` | An enum for who draws the frame; ask the layout for the rest, which has it |
| 13 | `scootnotify/screen.blood`, `scootnotify/pane.blood`, `scootnotify/daemon.blood`; 16 files of `scootctl` | 44 of 120 `needs` in the notifications and 50 of 219 in `scootctl` name the whole `Host` | The two or three services in use. Then `MemFs`, `Clock.Test` and `Env.Test` can stand in |
| 14 | `bench/compositor-plant.sh` and the lists beside it | Planted bugs are patches in text files, 1,366 lines of them in six, tried by hand with a rebuild each. `verify.breaks` is used nowhere | For the cores with a model, mutants inside the tests, with `assert_caught()`. Keep patches for the rest |
| 15 | `scootbar/module.blood:27`, `scootbar/module.blood:89` | A new module is named in five lists here, and the number 45 is written out six times | One `const` table of name, actions and row, and `COUNT` from it |

`fixed_gamma` (`scoot/state.blood:266`), a flag from the rim to the core, is gone in `seat`
already, and `wear` has one reader of looks where there are three here.
