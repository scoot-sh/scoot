# The bar's tray, media and bluetooth in Blood

The three modules of the bar that live on D-Bus, on top of `scoot-dbus` (see
`DBUS.md`). The Rust modules are untouched.

## Parts

| File in `scootbar/` | What it does |
|---|---|
| `asking` | when to ask a program for its state again; shared by all three |
| `gate` | draws at once or ten times a second |
| `media`, `bluetooth`, `tray` | the cores: bus messages in; a view, actions and calls out |
| `tray_serve`, `tray_menu`, `tray_menus` | being the watcher; menus and their rows |
| `tray_icon`, `tray_theme` | pixmaps, scaling, mixing; PNG files of icon themes |
| `bus_config` | the three config tables |
| `buses` | the only file with sockets and timers: one session bus for media and tray, one system bus for bluetooth, opened only if a module needs it |

Popups do not exist in the Blood bar yet. Their data and actions are in the
cores and tested (`Bluetooth.list`, `Media.value`, `Tray.menu.lines`,
`menu-select`, `menu-drill`, `menu-back`); the `popup` action is refused, and a
tray menu says "tray menus need the popup feature".

SVG icons are not drawn, and neither does the Rust bar. PNG comes from Blood's
own `image` package.

## Checks

Inside the VM, from `blood/`, with `blood` on PATH:

    cd scootbar && blood test . --timeout 60
    python3 bench/bus-modules.py OUT RUST_BAR BLOOD_BAR SCOOT [SCENE...]
    python3 bench/bus-plants.py COPY_OF_BLOOD

`bus-modules.py` starts its own buses, players, BlueZ and tray items, and runs
the Rust bar, the Blood bar and the Rust bar again through 12 scenes. It
compares screenshots, `msg query`, events and every call the programs get.
`bus-plants.py` breaks a copy one line at a time.

- **86 tests** in nine files. Three throw random orders of appearing, changing,
  crashing and answering at a core until all is quiet, then compare it with the
  truth. `asking` is walked through every order of its events.
- **Damage**: players', BlueZ's, items' and menus' messages and PNG files,
  spoiled at random.
- **No allocation** when drawing, showing or taking in a repeated message:
  `@budget(max_heap_allocs: 0)`.
- **Planted bugs**: 74, one at a time; 73 are seen by a test. The last (not checking that
  an icon is a regular file) changes nothing: a directory cannot be read and a
  FIFO has no size. The first round missed 13; tests were added for them.
- **Side by side**, scale 1 and 1.5: 286 screenshots. The Rust bar against itself:
  0 differ. Blood: 21 differ. 15 are 4 pixels at the bar's round corner, one of
  255 off (known, see `PORT.md`); 6 are the Rust bugs 1, 2 and 3 below.
- **Settings**: 65 lines of config, each taken or refused alike.

Not tested: a real player, BlueZ, tray icon or systemd; the Blood bar on the
user's own session. `buses` has no unit tests and no planted bugs: only the
scenes run it.

## Measured

On the shared VM (aarch64, 6 cores) while others compiled: load 16 to 40, one run
each. So read the processor seconds; wall times are in brackets. Both bars have the
same fifteen modules, all with `RUSTC_WRAPPER` off.

| | Rust `release` | Rust `fast-release` | Blood |
|---|---|---|---|
| release build from nothing | 365 s (491) | 429 s (278) | 82 s (129) |
| after an edit of media | 134 s (208) | 3.3 s (8.0) | 5.9 s (9.5) |

| | Rust | Blood |
|---|---|---|
| tests built from nothing | 213 s (274) | with the run: 55 s (76), all 175 |
| tests after an edit of media | build 8.4 s, run 4.3 s (26) | both: 6.4 s (9.1), media only |
| tests of the three modules | 164 | 86 |
| idle, 20 s: wakeups, processor time | 0, 0 ms | 0, 0 ms |
| memory of its own, idle | 660 KB | 348 KB |
| sockets the three modules add | 3 | 2 |
| 9000 signals at once: processor time | 80 to 100 ms | 60 ms |
| memory of its own after them | 628 to 652 KB | 340 to 368 KB |
| binary | 2.89 MB | 1.84 MB |

**Where Blood does not win:** after an edit, Rust with the `fast-release` profile
rebuilds in about half the processor time. The test rows are not quite alike: the
Rust test build holds all 1179 tests of the bar, and its run takes the three
modules' tests, some of which start daemons and wait. Rust's edit adds a function,
Blood's changes a number in use.

## Differences from Rust

- A tray item in `NeedsAttention` with an empty `AttentionIconName` keeps its
  icon.
- A signal from one of several items of a program reads that item again.
- `StatusNotifierItemUnregistered` names each item as it was registered.
- When another watcher takes over, the bar registers as a host with it.
- BlueZ's manager signals are taken from `/` too, where its manager is asked.
- More than 8 adapters no longer hide the devices listed after them.
- A bus that refuses a call at first is tried again.
- At most 1024 rows in a menu and 64 hosts.
- `icon-viewbox` and `icon-image` are not there yet, as in the other modules.
- Wording of log lines and config errors. One more event when an item appears.

## What Blood made better

- **One rule for asking again.** The Rust modules each keep `asked`, `stale` and
  timer fields. Here it is one enum of five states, and all 8 kinds of event are
  tried in every order. Bluetooth's four flags for its full reading became one enum.
- **The tray finds its own timers.** No core stores a timer: `due` works it out from
  the state, so none can be forgotten or left over.
- **The bus is part of the unit tests.** A fake bus writes real message bytes, so the
  parsers, the client and the module are tested together without a daemon.- **One connection** for media and tray, where Rust opens two.
- **Drawing and showing are shown not to allocate**, by the compiler's own count.

## Still shaped like Rust

- `Tray` has the flags `keeping`, `keeper` and `listing`: one enum (keeper, guest of
  someone, neither) would be better.
- `Menu.open` is a flag beside the menu's data; it should be an `Option<Menu>`.
- Actions are matched by name in each module; the config already has them in a
  table, and one enum could serve both.
- The property names of the watcher are a chain of `if`s, not a table.

## Found in the Rust bar

Reproduced by the scenes:

1. `modules/tray/item.rs`: an item in `NeedsAttention` with an empty
   `AttentionIconName` vanishes (`themed`, step 28).
2. `modules/bluetooth/session.rs`: `InterfacesAdded` and `InterfacesRemoved` are
   taken only from `/org/bluez`. The fake BlueZ sends them from `/`, where the
   module itself asks the manager for its objects: a new device is not seen
   (`manager`, step 2). Not tried with the real BlueZ.
3. The same file: a 9th adapter ends the reading, and devices after it are lost
   (`manager`, step 4).
4. `modules/tray/watcher.rs`: a signal from a program's second item reads the first
   one again; the second keeps its old title (`together`).
5. The same file: `StatusNotifierItemUnregistered` is sent once, with the bus name,
   not for each item (`together`, `limits`).
6. The same file: a new watcher that takes the name is not told of our host (`host`).
7. `scoot-dbus/src/link.rs`: refused by a socket that is bound and not yet
   listening, a module waits on (seen for 40 s; also in `DBUS.md`).

Read in the code only:

8. `bluetooth/session.rs`: a device and its battery share one `asked` and `stale`,
   so one's answer can stand in for the other's.
9. `tray/theme.rs` refuses icon files that are symbolic links. NixOS profiles are
   made of links, so their icons would not be found. The Blood bar follows links that stay in the
   icon's directory or end in the Nix store, and no others.
