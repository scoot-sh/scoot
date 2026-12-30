# bench: Blood against Rust, planted bugs, and time

The first lines of every script say what it does and how to call it. Most take a Rust program and a Blood one; `rust-now.sh` builds
the last Rust ones, those of the tag `rust-final` (`../docs/README.md`). All play in a headless compositor with folders, buses and passwords of their own: none
touches your session, or asks this machine's PAM.

| You changed | Look in | Begin with |
|---|---|---|
| the compositor | `compositor/` | `compositor-compare.sh` (pictures, answers), `compositor-talk.py` (what clients are told), `compositor-words.pl` (the control socket), `xwayland-compare.sh`, `first-shown.py` (until something new is on the screen, filmed), `blank-cost.py` (what clients cost that commit nothing new) |
| screens, seat, GPU | `card/` | `seat.py` and `seat-soak.py` with `standin/`, a machine that is pretended; `vkms-screens.py`, a card that only the kernel pretends; `gpu-outputs.py` |
| the bar | `bar/` | `parity.sh` (pictures), `bar-words.pl` (command lines), `bus-modules.py`, `popups.py` |
| notifications | `notify/` | `notify.sh`, `notify-center.sh`, `notify-look.sh` |
| the launcher, icons | `launch/` | `launch.py` (what it finds), `launch-panel.py` (pictures), `launch-ends.py`, `svg-icons.py` |
| the lock, the login screen | `lock/` | `lock-parity.sh`, `lock-faults.sh`, `lock-nested.sh` (in a compositor that is a window), `greet-parity.sh`, `greet-session.sh` |
| the wallpaper | `wallpaper/` | `bg-daemon.sh` with a `.steps` file, `bg-cli.pl`, `bg-pictures.sh`, `bg-kinds.py` (each kind of picture there is, timed beside Rust), `bg-copies.sh` (what both keep on the disk), `bg-cut.py` (a file cut short while it is read), `bg-ways.sh` |
| looks | `look/` | `look-ctl.pl`, `look.sh`, `wear-live.sh`, `terminals.py` (the signals for helix and btop) |
| `scoot msg`, `scoot-ipc` | `ctl/` | `cli.pl`, `live.pl` (with `--at`, from a Mac), `stuck.py` (a compositor that hangs or goes), `codec.sh` |
| packages, versions, the order of functions | `package/` | `package.sh`, `version.sh`, `distro.sh`, `order.py`, on a Mac `order-mac.py` |
| D-Bus, the portal, or anything's speed | `speed/` | `all-speed.py` (the table of `../docs/SPEED.md`), `github.py` (the same on GitHub's machines, by `.github/workflows/blood-speed.yml`; what a release had is in `speed/marks/`, and a newer Blood is played against its program), `speed.py` (time, memory and size of every program), `app-cost.py`, `blend.py` (a frame), `shots.py` (200 screenshots in a row), `build-times.py` (building and testing, against Rust), `dbus.sh`, `portal.sh`, `ends.sh` (signals), `parity.py` (names of everything), `last-lines.py` (rows of `../docs/PARITY.md` that no test holds) |
| what the site says | `pages/` | `pages.py RUST BLOOD [PART...]` reads the tables and examples of `site/` and does them with both programs: settings, keys, commands, requests, protocols, limits; `wrong-pages.txt` |
| what files, clients and buses can do to a program | `hostile/` | `run.sh BIN`, `soak.py` (does a desktop that is used for hours grow), `door.py` (a program with no descriptor left), `stuck-disk.py` (a disk that does not answer), `stuck-files.py` (a client's files that never close), `wrong-start.py` and `wrong-settings.py` (a wrong line in a settings file) |

`probes/` has small programs, in Blood and Rust, that the scripts run where no whole program would do.

At the top are what several use, and what is about the tests: `plants` puts the bugs of `planted/` into the code one at a time and
says which test notices, `mutants` makes new ones, `walks.sh` holds our prover against Blood's, `cache-order.sh`, `cache-edits.py` and
`cache-own.py` look for old code that Blood takes for new, `sorts.sh` times sorting, `by-night.sh` runs the tests as large as they are too slow to be by day, `beside.txt` lists what tests read beside `src/`, for all that copy it, `order-storms.sh` plays random orders of events,
`pretended.sh` refuses a locker that would ask the real PAM, `shipped.py` refuses to time programs that are not the package's (`SHIPPED`, a list that it writes) and lets the shipped lockers be timed with a stand-in for libpam (`STAND_IN`, by `lock/no-pam.sh`), `soft-gl.sh` draws with the processor, `outside-numbers.py` finds arithmetic that a number from outside could make trap, `mac-symbols.py` says whether scoot would still link on a Mac, `names.py` whether a script or page is named that is not there, or by its place before December 2026.
`red-test.sh` shows that each script with a verdict can end badly; `red.txt` says how each is run, and a new script needs its line there. With `--good` it holds Blood's programs (`good-programs.sh`) against Rust's (`rust-now.sh`)
with all of them in one go; `wanted.txt` lists what differs on purpose.
`verdict.sh`, `verdict.py`, `growth.py` and `stopped.py` hold what they share: whether a program is there, how a comparison is told,
whether a count rises over hours (`growth-test.py` tries it on runs with and without a leak), and that nothing goes on when a script is ended. Run what draws with a GPU
through `no-card.sh` on a machine that somebody uses.
