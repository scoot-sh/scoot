# scoot in Blood: where the port is

The goal (user, 2026-12-23): all of scoot and its apps in Blood, fast, each
proven to work. Until a Blood piece matches its Rust one, the Rust one stays.

## What "proven" means here

1. Side by side with the Rust program: same input, same pixels, same replies,
   same requests to other programs.
2. Cores that react to events (protocols, layout, focus) do no I/O of their
   own, so `pkg/verify` can walk every order of a small world, or throw
   thousands of random ones at them.
3. Parsers take random damage without crashing; warm redraws allocate nothing.
4. A test counts once breaking the code makes it fail.

## Not a transliteration

The user's bet (2026-12-23): Blood beats Rust, if it is used as Blood. What can
be seen from outside stays the same. Inside, nothing is kept because Rust had it.

- Rules are pure cores: events in, decisions out. One model walks their orders.
- What must not be cannot be written: enums with data, not flags side by side.
- Warm paths have a budget of no allocation, in a test.
- `needs` stays narrow, so what can touch the machine is plain to see.
- All apps share one event loop, one way of drawing and one set of widgets.
- A part is done when it also beats Rust on build time, memory and CPU.

The bar's loop is redone that way: `scootkit.turn` gives each source and alarm a
name, and `match` must cover them. Its modules are an enum now, and
`bar.blood` is split (`BAR.md`). Still shaped by haste: the lock and the notification
daemon have loops of their own.

## Order

Lines are Rust without tests, comments included (2026-12-23).

| Step | What | Lines |
|---|---|---|
| 1 | scootbar's remaining modules (17 of 18 done) | 49,800 |
| 2 | shared packages: `scootkit` (Wayland wire, drawing, text, commands, control socket) and `scoot-dbus` exist, and so do `scoot-ipc` and the first of `scootui` (surfaces, keyboard, text line, list); rows, fields, icons and font lookup; buttons, menus and looks to do | 71,400 |
| 3 | scoot-core, the layout: done, byte for byte the Rust one's state (`CORE.md`); the compositor runs on it | 6,600 |
| 4 | scootlock (done, `UI.md`), scootnotify (done but for frost, `NOTIFY-UI.md`), scootlaunch (all but `--looks`, `LAUNCH.md`), scootgreet (done but for touch and a real greetd, `SMALL.md`, `GREET-UI.md`), scootbg and scoot-look (done, `BG.md`), scootctl (`msg` done, `look` but for four commands, `LOOKS.md`), portal (done, `SMALL.md`) | 127,100 |
| 5 | scoot, the compositor: headless runs foot and both bars, pixel for pixel the Rust one (`COMPOSITOR.md`) | 118,900 |

Step 5 has no Smithay to stand on. A small nested compositor
(`spike-compositor/`, `COMPOSITOR.md`) ran foot, with typing, on the CPU
alone, so it can be done, in this order: generated protocol code, a headless
scoot (pointer, popups, layer shell, IPC, screenshots), scoot-core's layout,
`--nested`, `--tty` with dumb buffers, the other protocols, XWayland, the GPU. Done
up to `--tty`, which has only met a pretended machine (`SEAT.md`), and the GPU was only
tried in software and on a pretended card (`SCREENS.md`, `GPU.md`). Settings, bindings, the clipboard, input methods,
capture, several outputs and the lock run headless (`SESSION.md`), and so do motion,
looks and ten smaller protocols (`MOTION.md`), and X11 programs (`XWAYLAND.md`).

Step 4 so far: scootnotify is done, cards and center included
(`NOTIFY.md`, `NOTIFY-UI.md`), but for frosted looks. The lock
is done but for the screen reader and font lookup (`UI.md`), and its password
helper has never met real PAM. scootlaunch is done but for `--looks`, shadows and
motion (`LAUNCH.md`; `UI-TRIAL.md` says how apps are drawn).
`scootctl` is done but for four `look` commands (`CTL.md`, `LOOKS.md`). Apps follow
a look with `scoot_look.Follower` (`LOOKS.md`), which none does yet.

## scootbar's modules

| Module | State |
|---|---|
| workspaces | done |
| clock | done |
| volume, microphone | done |
| battery | done, tested on fake files only |
| window-title | done |
| minimap | done |
| brightness | done, tested on made-up files only |
| network | done; WiFi tested on made-up kernel messages only |
| exec, push, button | done |
| bell | done |
| power | done, against a pretended logind only |
| looks | its data is there (`scoot_look.Picker`, `LOOKS.md`); the module is to do |
| tray, media, bluetooth | done, against pretended programs only (`BAR-DBUS.md`); no SVG icon |

Popups, tooltips, tray menus and toasts are done (`POPUPS.md`), but for the looks popup.
Also to do: color fades, look layers, font fallback and
weight, the `daemon` flags, flake wiring, CI path filter, docs. The bar's shape, what
is proven of it and what it costs: `BAR.md`.

## Found in the Rust bar on the way

Read in the code, not reproduced. Not to be fixed for now (user, 2026-12-23).

1. **A volume change can go to the wrong device.**
   `crates/scootbar/src/modules/volume/mod.rs`: `Queued::SetVolume(target)` and
   `Queued::SetMute(target)` hold no device; `set_volume` and `set_mute` read
   `device.name` when the queued change is sent. If the default sink changes
   while it waits, the level worked out for the old device goes to the new one.
2. **A mute can replace a waiting volume change, or the reverse.** Same file:
   `queued` is one slot, so with a request on its way only the last of the two
   is sent.

The Blood client had the first of these two as well. The model in
`scootbar/pulse_tests.blood` found it and now covers both.

Reproduced on real kernel links (`bench/network.sh`), in the network module:

3. **With two default routes it shows the one listed last**, not the one the
   traffic takes.
4. **When another default route goes away** (a VPN's, a worse one) it says
   "offline" while online.
5. **When one of two addresses is removed** it says "offline".

In `scoot-dbus`:

6. **`Link` never tries again** if the bus's socket exists before anyone listens
   on it (reproduced).
   The power menu shows it: after a bus restart at the wrong moment, the Rust
   bar asks logind nothing more until it is restarted (`bench/power.sh`).
7. **`reply_return` drops an answer over 1 MiB** without a word (read in the
   code).

Found with the tray, media and bluetooth modules: nine more, in `BAR-DBUS.md`.

## Known differences from the Rust bar

- One glyph pixel, and the bar's corner after a partial redraw, can be off by 1
  of 255 (3 of 37 screenshots in `bench/windows.sh`; the Rust bar against
  itself shows none).
- Wording: config errors, start-up notes, JSON errors.
- An `exec` whose icon alone changed keeps its command through a reload; the Rust
  bar starts it again.
- Scrolls act at once; the Rust bar gathers them for 16 ms.

## Checks

- `bench/windows.sh`: minimap, title and brightness over real windows, with the
  Rust bar against itself as the control. `bench/eight.sh`: eight modules' times.

- `bench/custom.sh`: bindings, hover, buttons, pushes and commands, and 84
  configs that both bars must take or refuse alike.
- `bench/bell.sh`: the bell in three configs at two scales, 180 screenshots.
- `bench/power.sh`: the power menu against a pretended logind on a private bus,
  96 screenshots. The real bus is hidden first.
- `bench/bus-modules.py`: tray, media and bluetooth through 12 scenes on private
  buses, 286 screenshots.
- `bench/profiles.sh`: release builds: Rust as it ships, a `fast-release` profile
  (asked for by the user), and Blood. Needs an idle machine.
- `bench/parity.sh`, `bench/sound.sh`: both bars side by side.
- `bench/five.sh`: compile and test times with the same five modules.
- `bench/network.sh`: the network module on links of a private namespace.
- `bench/calls.sh`: system calls a workspace switch costs each bar.
- `bench/core-replay/`: replays one script in both layouts; `bench/dbus*.sh`:
  the D-Bus client on a real bus; `bench/compositor/`: foot in the trial.

## Measured (2026-12-23, 6-core aarch64 VM, twelve modules, medians)

| | Rust `fast-release` | Blood |
|---|---|---|
| Release build from nothing | 64 s | 12 s |
| After an edit to a module | 2.6 s | 2.3 s |
| After an edit to the config | 2.9 s | 3.8 s |
| After an edit to shared code | 12.7 s | 3.9 s |

| | Rust, as shipped | Blood |
|---|---|---|
| CPU for a workspace switch | 106 µs | 65 µs |
| Memory (PSS) | 3.3 MB | 1.7 MB |

Not measured again with twelve modules: Rust's shipped `release` profile (132 s
from nothing and 80 to 89 s after an edit, with eleven).
