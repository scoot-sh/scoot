# Is all of the Rust scoot in Blood?

Taken from the Rust source of eb2856898 and the pages of `site/` at 08f1caf65, not from the notes beside
this file. Three ways, each with its own weakness:

1. `bench/parity.py` asks both programs, name by name: every command and help page, every key of every
   settings file with a wrong value, every Wayland global with its version, a list of keyboard requests on
   three layouts. A key that is known may still do something else.
2. Every section of the 374 on the pages about the programs was read beside the Rust and the Blood
   code. The tables at the end say where each is and what would fail without it. That a test is named says
   that it exists, not that it covers the whole section; those lines were read, not run.
3. What differed is listed first. **All of it was found by reading**, unless a row says "seen live". No
   test would have caught any of them.

## Missing or otherwise

**A** is felt by the person at the screen or can stop a session, **B** by few or by programs, **C** hardly.
S is up to a hundred lines, M more. The places are under `crates/` and `blood/`.

### A

| # | What | Rust | Blood | Size |
|---|---|---|---|---|
| M1 | `scoot msg type` knows only what a key gives alone and with Shift on the first layout: no AltGr, no dead keys, not the layout in use. On a German keyboard `@`, `€`, `{` and `é` are refused. **Seen live** (`parity.py`) | `scoot/src/compositor/input.rs:778` | `scoot/keys.blood:145` | M |
| M2 | `scoot msg key` presses keys and modifiers of the first layout, not of the one in use; its words for a sign on another level differ. The words were seen live | `scoot/src/compositor/input.rs:706` | `scoot/keys.blood:97` | with 1 |
| M3 | `keyboard_changed` is never sent, and `keyboard` always names the first layout | `scoot/src/compositor/ipc/events.rs:239` | `scoot/keys.blood:67, obey.blood:49` | S |
| M4 | `--tty --renderer gpu` on a card that cannot: Rust warns and draws with the CPU. Blood tries a GPU off screen, and if that fails too, does not start | `scoot/src/compositor/tty/mod.rs:1108` | `scoot/main.blood gpu` | S |
| M5 | The GPU is tried in the compositor itself: a driver that never answers holds the start up for ever. Rust asks a helper, for 2 s | `scoot/src/compositor/render/loader.rs:66` | `scoot-gl/calls.blood:173` | M |
| M6 | With several screens `locked` is sent after 1 s though a locker's surface has not drawn. The windows are hidden all the same. `guard_tests` asserts it, so one of the two has to change | `scoot/src/compositor/session_lock.rs:597` | `scoot/guard.blood:97` | S |
| M7 | **Chosen**, by the owner: no input method on the password fields of the lock and the login. What is typed would pass through another program, and one that hangs would keep people out (KDE's bug 306932). Text is composed with layouts, dead keys and Compose. The lock and the login name a sole layout without Latin letters | `scoot/src/compositor/session_lock/tests/ime_popup.rs:61` | `scoot/ime.blood enter_inputs` | done |
| M8 | An IPC client that stops reading is not dropped after 10 to 20 s, so 64 of them hold every place | `scoot/src/compositor/ipc/connection.rs:77` | `scootkit/control.blood` | S |
| M9 | The notification daemon reads icon themes on its only thread: the first card with such an icon, and every card meanwhile, waits for the disk (175 to 350 ms on virtiofs, says Rust) | `scootnotify/src/popup/art/reader.rs:60` | `scootnotify/screen.blood:365` | M |
| M10 | A font file written over in place: letters not drawn yet come out wrong, and a reload does not read the font again unless its name changed | `scootui/src/font.rs:20, scootbar/src/daemon/respond.rs:422` | `scootui/draw/strip.blood:55, scootbar/reload.blood:74` | S |
| M11 | A binding that moves the focus takes the keyboard from a panel that has it by `on_demand` | `scoot/src/compositor/ipc.rs:491` | `scoot/act.blood:6` | S |
| M12 | A press outside does not close the `scootlaunch` panel | `scoot/src/compositor/layer_shell.rs:817` | `scoot/request.blood:107` | S |
| M13 | Menus: one stays open under an exclusive panel that opens; an input method's grab neither closes nor refuses one; an exclusive launcher's own menu is refused | `scoot/src/compositor/popup.rs:338, shell.rs:578` | `scoot/popup.blood:314` | S |
| M14 | A fullscreen window that unmaps comes back fullscreen, not tiled | `scoot/src/compositor/fullscreen.rs:449` | `scoot/window.blood:294` | S |
| M15 | `reactive` popups are not placed again when their window scrolls or the screen changes | `scoot/src/compositor/popup_reconstrain.rs:83` | `scoot/popup.blood:153` | S |
| M16 | A touchpad scroll that began as a binding goes on into the window when the modifier is let go | `scoot/src/compositor/scroll_binds.rs:325` | `scoot/hands.blood bound_scroll` | S |

### B

| # | What | Rust | Blood | Size |
|---|---|---|---|---|
| M17 | `scoot msg binds` lacks the terminal switches of `--tty`, and nothing warns of a binding on the same keys | `scoot/src/compositor/binds.rs:40` | `scoot/bind.blood:212` | S |
| M18 | `scootbar --check` starts no modules, so it never says "unavailable" | `scootbar/src/daemon/mod.rs:154` | `scootbar/reload.blood:41` | S |
| M19 | A bar that the compositor closes is made anew up to seven times without a word; Rust once, and says so | `scootui/src/outputs.rs:499` | `scootbar/wayland.blood:93` | S |
| M20 | The bar says nothing at its start about protocols that are not there | `scootbar/src/daemon/mod.rs:227` | `scootbar/wayland.blood:144` | S |
| M21 | A bar without modules needs a font, and ends if there is none | `scootbar/src/daemon/mod.rs:168` | `scootbar/reload.blood:24` | S |
| M22 | Hide, show and toggle at once are done one by one, not as one change | `scootbar/src/daemon/respond.rs:223` | `scootbar/answers.blood:43` | S |
| M23 | `subscribe` never gets the line `dropped`, in the bar and the notification daemon, and the clients do not know it | `scootbar/src/control/client.rs:272` | `scootbar/msg.blood:200` | S |
| M24 | `scootnotify`: 12 connections, not 16, and no end after 30 s for who stops reading | `scootui/src/control/mod.rs:86` | `scootkit/control.blood:11` | S |
| M25 | `scootlaunch --looks-msg state` says `keyboard: true` before the panel has the keyboard: an agent may type too early | `scootlaunch/src/looks/view.rs:66` | `scootui/asks.blood:220` | S |
| M26 | No limit of 65,536 pixels a side when a wallpaper is scaled; too little memory is told as "drawing it ended early", and `draw_failed` stays false | `scootbg/src/image/scale.rs:48` | `scootbg/scale.blood:55` | S |
| M27 | Few free descriptors: no refusal of IPC below 16 and of clients below 128. Descriptors nobody claims: 28 a client, not 1,024, in other words | `scoot/src/compositor/fd_pressure.rs:321, input/keymap_fd.rs:437` | `scoot/server.blood:123, :395` | S |
| M28 | Popups and subsurfaces nest 32 deep, not 64; a popup closed out of order is let through; `bad_surface` for `bad_parent`; the ninth list or manager of a client ends it, where Rust sends `finished` | `scoot/src/compositor/popup_parent.rs:123, bind_budget.rs:177` | `scoot/state.blood:368, popup.blood:302, lists.blood:60` | S |
| M29 | Log lines that the pages quote: `scoot is up`, `drm: driving this device`, `drm: device unusable`, `seat takes one client at a time`, the HDR line, `the GLES renderer is up`, the two about the host compositor, the format advert, `Xwayland disconnected`, the runaway X11 client; `source=` and `no-egl` in `renderer chosen`; the PATH searched for Xwayland; a switcher program that keeps ending; the minimap's reason | `scoot/src/compositor/mod.rs:639, tty/gpu.rs:359, render/policy.rs:133` | `scoot/main.blood, tty.blood, xserver.blood:88` | S |
| M30 | Per-surface dma-buf feedback has no scanout tranche: every surface is told the same | `scoot/src/compositor/dmabuf/scanout.rs:192` | `scoot/dmabuf.blood:140` | M |
| M31 | Presentation feedback: no `zero_copy`, `seq` is 0 under `--tty`, `refresh` is the screen's own and not 60 Hz; headless captures are not timed on the 1/60 s grid | `scoot/src/compositor/presentation_time.rs:161, frame_grid.rs:143` | `scoot/present.blood:38, capture.blood:352` | S |

### C

| # | What | Rust | Blood | Size |
|---|---|---|---|---|
| M32 | `--config` with a path that is no UTF-8 starts on the defaults with a warning; Rust refuses | `scoot/src/compositor/config.rs:2895` | `scoot/reload.blood:53` | S |
| M33 | An icon path of more than 1,024 commands is taken; the switcher's `ring` leaves out the app tint; the "output is gone" warning comes with every new stack | `scootui/src/icon/path.rs:397, scoot/src/compositor/switcher/wire.rs:49, scootnotify/src/popup.rs:662` | `scootkit/art.blood:63, scoot/report.blood:96, scootnotify/screen.blood:467` | S |
| M34 | No index cache of the launcher, on purpose: a full read costs less than asking whether a cache is right. Only the page is untrue | `scootlaunch/src/index/cache.rs:45` | `scootlaunch/files.blood:1` | to decide |
| M35 | Words only: `scoot-look` ends some errors without "(os error 2)"; a wrong type in `[targets.*]` and in the state ladder names neither the type found nor the line; `scootlock` without a compositor. **Seen live** (the first and the last) | `scoot-look/src/targets.rs:416` | `scoot-look/read.blood:85, :126` | S |

Packages for Debian, Fedora and Arch and a run on x86-64: `GAPS.md`, P5 and P7.

**Pages that are wrong for both**: a click opens the bar's looks popup only with a binding
(`modules.md`); `scootbar msg set` checks the length of a bare text only; `scootnotify` draws no links in the
accent color.

**Rust's own fault, not in Blood**: `scoot-dbus/src/atspi/bridge.rs`, `Serve::work`. A screen reader that
registers and asks in one turn is answered from the table of before.

## Asked of both programs

`bench/parity.py RUST_TREE RUST_PROGRAMS BLOOD_PROGRAMS`, with `-v` for the proof found for each name.

| What | Asked | Otherwise |
|---|---|---|
| Commands, help pages, wrong flags, with their exit codes | 468 | 9 (M35) |
| Settings of `bar.toml` | 431 | 0 |
| Settings of `notify.toml` | 53 | 0 |
| Settings of `launch.toml` | 7 | 0 |
| Settings of `config.toml` | 97 | 1: Rust takes a list of a table for `scroll`, Blood refuses it |
| Settings of `look.toml` | 111 | 0 |
| Wayland globals and their versions | 40 | 0 |
| The same with `virtual_input` and `client_gestures` | 43 | 0 |
| `type`, `key` and `keyboard` on us, de and both | 51 | 8 (M1, M2) |

By name only, in the source: 29 IPC requests, 36 actions, 10 events, 31 answers, 40 environment
variables, 43 D-Bus and app names. All are there.

## Rust's fixes since

| Fix | In Blood | Proof |
|---|---|---|
| #1421 the feed finds a bar that starts again | the same fault, fixed | `scootnotify/feed_tests.blood` |
| #1423 locks are undone before they are closed | cannot happen: `posix_spawn` holds the starter up until the new program runs, and by then the copy of the lock is closed | read |
| #1424 the bar's socket through a swap and a folder made anew | the same fault, fixed | `bench/notify-swap.py` |
| #1425 the state lock through the whole end of a timed preview | the same fault, fixed | `scootctl/looks/swap_tests.blood` "nobody gets a word in between the look at a trial and its end" |
| #1426 the same as #1423 for the Wayland socket | cannot happen, as #1423 | read |

## The compositor

| Page: section | Where in Blood | Proof |
|---|---|---|
| appearance: Appearance (intro and table) | scoot/settings_table.blood (rows), look.blood Look.fit, wash.blood World.wear, trim.blood, scoot-cursor | options_tests "settings are read, and brought into range with a note"; settings_tests "the printed file is the defaults, and with every line of it taken up still is"; trim_tests "only the window in focus glows, and a fullscreen one has nothing around it"; trim_tests "a window without focus has a frame of its own width, or else the same"; idle_tests "the pointer hides on a window that covers the output" |
| appearance: Smooth corners | scoot/corner.blood Mask, Round | corner_tests "the masks are the Rust compositor's, pixel by pixel"; corner_tests "a shape too small for its corners has rounder ones, and one with none is whole"; bench/corner-curves.sh; bench/compositor-compare.sh |
| appearance: Client frames outside the window | scoot/trim.blood, decide in look.blood | trim_tests "a window that draws its own frame casts a shadow only where its corners are cut"; trim_tests "who draws the frame is the client's choice when the settings say so" |
| appearance: The look layer | scoot/worn.blood sheet, lay_under; dress.blood first_look, reload_look | worn_tests "what the user sets wins over the look, and is named"; worn_tests "a layer holds appearance and wallpaper, each key checked"; dress_tests "a look is under the config at a reload, and a broken one changes nothing"; bench/compositor-looks.py |
| appearance: The built-in cursors | scoot-cursor draw.blood, theme.blood; scoot/reload.blood take_pointer | draw_tests "the pictures are the Rust compositor's"; theme_tests "themes are looked for where other programs do"; theme_tests "a theme's own names, its parents, and Mocu for the rest"; bench/cursor-shapes.sh |
| backends: The three backends | scoot/main.blood run, window; args.blood; tty.blood; nested.blood | server_tests "scoot in scoot: pixels go out, keys and the pointer come in, and it can end"; args_tests "every option finds its place, and what follows -- is the command"; bench/nested-compare.sh; bench/seat.py. Log line `scoot is up`: absent, none |
| backends: Recording a headless session | scoot/record/run.blood, camera.blood, slots.blood | record_tests "a session, picture by picture, and each of its ends"; record_tests "a stop lets a picture end within its time and no longer"; record_tests "without what it needs it says what is missing"; bench/record.pl |
| backends: Gestures in a nested session | scoot/nested_fingers.blood, nested.blood | nested_fingers.blood "a gesture has a beginning, and an end even when the host forgets it"; bench/nested-host.py |
| backends: Private look state | scoot/dress.blood settle_state, copy_state, leave_state | dress_tests "a session's own state is a copy that goes with it" |
| backends: Which renderer draws the frames | scoot/renderer.blood resolve, choose, judge; main.blood asked, gpu, chosen; route.blood | renderer_tests "the flag beats the variable, and a bad variable stops nobody"; renderer_tests "without being asked, only a real GPU behind a real screen draws"; route_tests "whatever a screen refuses, there is another way, down to memory". M4, M5: none |
| backends: Which DRM device `--tty` drives | scoot/tty.blood cards, Tty.open | bench/seat.py (nobody_there: no screen ends the start). args_tests "every option finds its place, and what follows -- is the command" and renderer_tests (an empty `gpu`); the warning about a rejected card: none (M29) |
| backends: HDR readiness in the `--tty` startup log | no line in the log | none (M29) |
| backends: Hotplug, VT switching, captures | scoot/tty.blood Tty.next, arrange, give_up; connectors.blood replan; stage.blood match_screens, leaves; seatd.blood; report.blood outputs | connectors_tests "whatever is plugged and pulled, each screen has one head and there is always a head"; monitor_tests "a terminal is asked for only when that can work"; bench/seat.py (plugs, pulled_out, away_and_back, race_lost, seat_gone). report_tests "answers are whole whatever windows are called" (`live`); the exit code of 1 at the loss of the seat: none |
| backends: Captures and the pointer | scoot/capture.blood | capture_tests "pictures come out as the frame is, with and without the pointer"; capture_tests "with the pointer on it, the pointer is news too" |
| configure: The config file | scoot/reload.blood config_path, first_options; settings_text.blood; front.blood place_default | settings_tests "the printed file is the defaults, and with every line of it taken up still is"; options_tests "an empty file is the defaults"; bench/scoot-texts.sh |
| configure: Failure semantics | scoot/reload.blood read_options, first_options; options.blood parse_over | options_tests "what is wrong refuses the file and says where"; options_tests "no damage to a file does more than refuse it"; reload_tests "a word that nobody knows leaves the setting as it was"; bench/compositor-config.pl |
| configure: Reloading the config | scoot/reload.blood take_options, Report | reload_tests "a reload changes what is on the screen, and a bad file nothing"; settings_tests "every key is read, and a reload names it and no other"; signal_tests "a hangup reads the settings again, and a broken file keeps the old ones"; bench/compositor-config.pl; bench/hangup.sh |
| configure: Autostart | scoot/reload.blood take_autostart, begin | reload_tests "only commands that are new to the file are run" |
| configure: Lock | scoot/locker.blood, lock.blood, guard.blood, idle.blood | lock_tests "the session locks itself once nobody was there for long enough"; locker_tests "behind a lock only what may be done is done"; lock_tests "a locker that dies leaves the session shut, red, and to the next"; bench/lock-auto.sh |
| configure: Screens off | scoot/power.blood, locker.blood | locker_tests "the last light goes out once the session is locked, or its locker is gone"; bench/lock-auto.sh |
| configure: Animation | scoot/motion.blood | motion_tests "the curves give the Rust compositor's positions"; motion_tests "a new window fades in once, and none without being new"; options_tests "motion is off until it is asked for, and as asked"; bench/motion-curves.sh |
| configure: Accessibility | scoot/reload.blood take_options (accessibility, published as an event) | settings_tests "every key is read, and a reload names it and no other" (the key only; the event: none) |
| configure: Toasts | scoot/toast.blood; reload.blood announce | toast_tests "words become one line of a glance's length"; toast_tests "a source can be turned off, and a bar without a length has no value"; options_tests "each source of toasts has its own switch" |
| configure: Scroll | scoot/steps.blood; hands.blood bound_scroll | steps_tests "clicks and small turns come to the same number of steps"; steps_tests "a pause, a turn back or another device starts over" |
| configure: Gestures | scoot/gesture.blood, touchpad.blood | gesture_tests "the columns go against the fingers, faster or not at all if the config says so"; gesture_tests "a flick goes on to the next column, unless the fingers rested"; tablet_tests "gestures are offered only when the config says so"; bench/seat-talk.py |
| configure: Example config.toml | scoot/settings_text.blood default_file | settings_tests "the printed file is the defaults, and with every line of it taken up still is"; bench/scoot-texts.sh |
| index: How scrolling columns work | scoot-core layout.blood, world.blood | replay_tests "every recorded script leaves the state the Rust crate left"; scoot-core/world_tests "windows open to the right, take the focus and scroll into view"; layout_tests "scrolling moves the least needed, and never past the strip" |
| index: Launch it three ways | scoot/args.blood; main.blood run | args_tests "every option finds its place, and what follows -- is the command"; args_tests "the words for a mistake are Rust's"; bench/scoot-texts.sh |
| index: Starting a session | scoot/reload.blood begin (autostart first, then `--`); session.blood. The launcher is the shell script resources/scoot-session, shared, not Blood | session.blood "what the login said stays"; bench/session-live.sh |
| index: More than one output | scoot/outputs.blood; main.blood run (--outputs) | outputs_tests "outputs lie where the user wants them, the others to the right"; bench/gpu-outputs.py |
| keybindings: Cheat sheet | scoot/bind.blood BUILT_IN | bench/compositor-words.pl with compositor-keys.txt; bind_tests "every action can be written, read back and is the same" |
| keybindings: Move around | scoot/bind.blood BUILT_IN; scoot-core | replay_tests "every recorded script leaves the state the Rust crate left"; hands_tests "a binding that may repeat does so until its key is let go" |
| keybindings: Switch windows | scoot/switcher.blood Cycle; hands.blood turn_cycle, commit | switcher_tests "letting go of the keys that opened it ends it, and only that"; hands_tests "the switcher takes its keys while it is open, and gives all others back" |
| keybindings: Move windows | scoot-core | replay_tests "every recorded script leaves the state the Rust crate left"; scoot-core/world_tests "a window joins the column beside it, and leaves it again" |
| keybindings: Shape windows | scoot-core | replay_tests "every recorded script leaves the state the Rust crate left"; invariants_tests "leaving fullscreen or maximized puts every window back where it was" |
| keybindings: Launch and leave | scoot/obey.blood; hands.blood guide | bench/compositor-words.pl with compositor-keys.txt (the bindings; what the terminal shows: none) |
| keybindings: Looks | scoot/change.blood; dress.blood | change_tests "what the program says decides what follows"; change_tests "a look for a while comes back"; bench/compositor-looks.py |
| keybindings: Show the keymap | scoot/bind.blood Table.list; hands.blood guide; scootctl text | scootctl/text_tests "binds are grouped, sorted and lined up"; bench/compositor-words.pl. Rows for the VT switches of --tty: none (they are not listed) |
| keybindings: Change one binding | scoot/bind.blood Table.apply | bind_tests "the config's bindings go over the built-in ones"; bench/compositor-config.pl |
| keybindings: The bind grammar | scoot/bind.blood; keys.blood | bind_tests "two names for one key bind nothing, and say so"; bind_tests "flags count only where they mean something"; keys_tests "chords are read as people write them" |
| keybindings: Scroll binds | scoot/hands.blood bound_scroll, spin; steps.blood | hands_tests "a wheel does what is bound to it, and rolls the client else"; steps_tests "a pause, a turn back or another device starts over". A touchpad scroll taken or left whole: none (M16) |
| keybindings: Touchpad gestures | scoot/gesture.blood, touchpad.blood | gesture_tests "nothing moves before it is known where to, and then all that was swiped counts"; gesture_tests "up and down take a hundred pixels"; swipe_tests "columns let go of go on from where the fingers left them to where they come to rest" |
| keybindings: Global shortcuts | scoot/shortcut.blood; reload.blood grab_of | shortcut_tests "whatever is registered, bound and left, a key sets off the one that took it last"; shortcut_tests "no one can fill the book"; reload_tests "a shortcut has the key the file gives it, and loses to a binding" |
| keybindings: Portal backend | scoot-portal (outside this group) | bench/portal.sh |
| layout: Layout (fields) | scoot-core layout.blood; scoot/options.blood | layout_tests "an unusable config is repaired, a usable one kept"; layout_tests "columns whose shares add up to one fill the output" |
| layout: One gap | scoot/report.blood outputs (gap); scoot-core | bench/compositor-words.pl; layout_tests "columns whose shares add up to one fill the output" |
| outputs: Outputs (intro and table) | scoot/screens.blood take_outputs, scale_of, modes_of; outputs.blood set_scale | screens_tests "the config places outputs, scales them and gives them a size"; reload_tests "a scale from the socket lasts until the file is read again"; monitor_tests "the size asked for, else the preferred one, else the first" |
| outputs: Moving across outputs | scoot-core world.blood | scoot-core/world_tests "going right walks the outputs by corner, left first and then top, and round again"; model_tests "a monitor unplugged and put back, whatever its windows did meanwhile" |
| outputs: Arranging monitors | scoot/outputs.blood pack, restore | outputs_tests "outputs lie where the user wants them, the others to the right"; outputs_tests "an output that goes gives its windows to the next, and has them again when it is back" |
| remote-desktop: whole page (no sections) | scoot/remote.blood, far.blood, grip.blood | remote_tests "a binding pressed from afar is done once and never goes on"; remote_tests "a lock is not shut on a key, and none gets behind it"; far_tests "nobody finds them where they are not offered"; far_tests "behind a lock nothing is done but to take a keymap and to leave"; bench/far-tools.sh |
| troubleshooting: No picture | scoot/tty.blood Tty.open; seatd.blood; report.blood outputs | bench/seat.py (nobody_there). "seat takes one client at a time": none (M29) |
| troubleshooting: Keys | scoot/bind.blood; hands.blood | bind_tests "two names for one key bind nothing, and say so"; hands_tests "a client sees neither end of a bound key, and both ends of any other" |
| troubleshooting: Config | scoot/reload.blood | reload_tests "a reload changes what is on the screen, and a bad file nothing"; bench/compositor-config.pl |
| troubleshooting: Windows and outputs | scoot/rules.blood; outputs.blood; remote.blood | rules_tests "later rules win, each for what it says"; outputs_tests "an output that goes gives its windows to the next, and has them again when it is back" |
| windows: Windows (intro, floating) | scoot/haul.blood; scoot-core | haul_tests "with the modifier held any place of a floating window moves it"; scoot-core/world_tests "a dialog floats over the middle of its parent and gives the focus back" |
| windows: Window switcher | scoot/switcher.blood; hands.blood turn_cycle, commit, let_go; remote.blood released; locker.blood | switcher_tests "whatever is opened, stepped and closed, the choice is a window that is there"; remote_tests "the switcher is chosen from by who may, and by nobody who is gone". server.blood "the switcher takes its keys while it is open, and gives all others back" (closing without a switch) |
| windows: Configure the switcher | scoot/switcher.blood Artist; hands.blood call_artist | switcher_tests "a program that cannot stay up is not started for ever" (the warning: none, it is absent) |
| windows: Window rules | scoot/rules.blood | rules_tests "a pattern matches what the obvious way says"; rules_tests "later rules win, each for what it says" |
| xwayland: whole page | scoot/xserver.blood, xlife.blood, xwindow.blood, xscale.blood; scoot-xwm wm.blood, pick.blood, dnd.blood | xserver_tests "without the program there is no display, and with it one that costs two sockets"; xlife_tests "one that lasted is started again however often it dies"; xwindow_tests "a scale that changes keeps every X window as large as it was"; pick_tests "a copy out of X is whole, however it is sent"; bench/xwayland-compare.sh; bench/xwayland-faults.sh. The searched PATH in the message: none (it is absent) |

## Protocols, `scoot msg` and agents

| Page: section | Where in Blood | Proof |
|---|---|---|
| protocols: What is implemented | scoot/globals.blood; scoot/request.blood | scoot/protocol_tests.blood "every request is read when it is right, and only then"; bench/compositor-talk.py |
| protocols: Per-client limits on what scoot keeps | scoot/state.blood (MAX_* constants, World.fail); scoot/dmabuf.blood; scoot/server.blood (Server.open: most_pools) | scoot/world_tests.blood "subsurfaces, popups and listeners have their limits"; scoot/world_tests.blood "a thousand surfaces are fine, four thousand and more are not"; scoot/dmabuf_tests.blood "no client can hoard descriptors"; scoot/server_tests.blood "a client that wants every pool there is leaves some for others" (depth 32 instead of 64; unclaimed descriptors bounded at 28; ninth bind disconnects) |
| protocols: Tiled windows | scoot/window.blood (to_tell); scoot-core | scoot-core/world_tests.blood "windows open to the right, take the focus and scroll into view"; scoot-core/world_tests.blood "a window that will not shrink widens its column, once"; bench/compositor-compare.sh |
| protocols: Floating windows | scoot/haul.blood; scoot-core | scoot/haul_tests.blood "a client moves its window by its own press and by nobody else's"; scoot-core/world_tests.blood "a dialog floats over the middle of its parent and gives the focus back"; bench/compositor_motion_scenes.py scene `hauling` |
| protocols: Fullscreen | scoot/window.blood (World.cover, window_commit); scoot-core/events.blood (set_cover) | scoot-core/invariants_tests.blood "leaving fullscreen or maximized puts every window back where it was"; scoot/world_tests.blood "a fullscreen window covers the bar, which loses the keyboard" ("a window that unmaps comes back tiled" is missing, no proof) |
| protocols: Maximized | scoot/window.blood (World.cover); scoot-core/events.blood (set_cover) | scoot-core/invariants_tests.blood "leaving fullscreen or maximized puts every window back where it was" |
| protocols: XWayland (opt-in) | scoot/xserver.blood; scoot/xlife.blood; scoot-xwm/wm.blood; scoot/xscale.blood | scoot/xserver_tests.blood "without the program there is no display, and with it one that costs two sockets"; scoot/xlife_tests.blood "whatever happens to the X server, there is one at most and none is waited for without end"; bench/xwayland-compare.sh |
| protocols: X windows in the layout | scoot/xwindow.blood; scoot-xwm/wm.blood | scoot/xwindow_tests.blood "a floating X window may resize itself, a tiled one is told what it has"; scoot/xwindow_tests.blood "a scale that changes keeps every X window as large as it was"; bench/xwayland-scenes.sh |
| protocols: Focus: X windows ask, scoot decides | scoot/xwindow.blood; scoot/token.blood | scoot/xwindow_tests.blood "an X window takes the focus only of nothing, of its own program, or for a token"; scoot/xwindow_tests.blood "a stranger's wish to come to the front is not heard, and nobody's is under the lock" |
| protocols: Clipboard, drag-and-drop and input methods | scoot/xpick.blood; scoot-xwm/pick.blood; scoot-xwm/dnd.blood | scoot/xwindow_tests.blood "a copy goes from X to a Wayland client, and back"; scoot/xwindow_tests.blood "what an X client drags is offered to a Wayland window, and only with the button down on its own"; bench/xwayland-picks.sh |
| protocols: Layer shell (bars, wallpapers, launchers) | scoot/layer.blood | scoot/world_tests.blood "a bar keeps its room from windows, and gives it back"; scoot/world_tests.blood "layer surfaces go where they are anchored" |
| protocols: More than one output | scoot/layer.blood; scoot/outputs.blood | scoot/outputs_tests.blood "a bar is closed with its output, a capture of it ends, and others do not notice"; bench/compositor_scenes.py scene `outputs_layers` |
| protocols: Keyboard focus | scoot/seat.blood (keyboard_owner, click); scoot/act.blood (World.act) | scoot/world_tests.blood "a launcher takes the keyboard, a bar only when clicked" (`scootlaunch` outside press missing; keybindings take the keyboard from `on_demand`; no proof for either) |
| protocols: Popup menus (`xdg_popup`) | scoot/popup.blood (World.popup_request, World.dismiss_menus) | scoot/world_tests.blood "popups flip, slide and shrink as far as they are allowed"; scoot/world_tests.blood "a menu that answers a click has the keyboard until a click elsewhere"; scoot/world_tests.blood "a menu nobody asked for, or over another's, is over at once"; scoot/world_tests.blood "a menu goes when its window does, and can be moved" (reactive popups, closing order, dismissal by an exclusive surface or input method: missing, no proof) |
| protocols: Subsurfaces (`wl_subsurface`) | scoot/surface.blood (get_subsurface) | scoot/world_tests.blood "a synchronized subsurface waits for its parent, a free one does not"; scoot/world_tests.blood "subsurfaces, popups and listeners have their limits" (the test follows MAX_DEPTH, so it does not prove 64) |
| protocols: Workspaces (`ext-workspace-v1`) | scoot/lists.blood (World.open_board, tell_board) | scoot/world_tests.blood "a bar changes the workspace when it commits, and sees it change"; bench/compositor_scenes.py scene `hotplug` |
| protocols: Window lists (two protocols) | scoot/lists.blood (World.open_watch, tell_watch) | scoot/world_tests.blood "a dock sees titles, and can focus, cover and close windows" |
| protocols: `ext-foreign-toplevel-list-v1` | scoot/lists.blood | scoot/world_tests.blood "a title is text and has an end"; bench/compositor_scenes.py scene `outputs` |
| protocols: `wlr-foreign-toplevel-management-unstable-v1` | scoot/lists.blood | scoot/world_tests.blood "a dock sees titles, and can focus, cover and close windows" |
| protocols: Display information | scoot/heads.blood (World.open_chief) | scoot/wishes_tests.blood "who watches the outputs has a new number for each change, and one answer to a plan"; bench/compositor_motion_scenes.py scene `heads` |
| protocols: Screen capture | scoot/capture.blood | scoot/capture_tests.blood "a second picture waits until there is something new"; scoot/capture_tests.blood "a buffer that does not fit gets no picture"; scoot/capture_tests.blood "sessions and frames have an end"; bench/compositor_scenes.py scene `capture_many` (exact 60 Hz grid of `presentation_time`: missing, no proof) |
| protocols: GPU-rendering clients | scoot/dmabuf.blood | scoot/dmabuf_tests.blood "a GPU's table: the two known to all first, then its own order"; scoot/dmabuf_tests.blood "without formats the protocol is not there"; bench/compositor_dmabuf_scenes.py scene `offers` |
| protocols: Per-surface feedback: the scanout tranche | scoot/dmabuf.blood (World.send_feedback): one tranche for all | none (missing) |
| protocols: Explicit sync | scoot/fences.blood; scoot/sync.blood; scoot/timeline.blood | scoot/fences_tests.blood "a client's timeline is waited for without a pause, and told when we are done"; scoot/sync_tests.blood "so many timelines, and so many commits that wait"; scoot/sync_tests.blood "points that do not go together end their client" |
| protocols: Screen locking | scoot/lock.blood; scoot/guard.blood; scoot/locker.blood | scoot/lock_tests.blood "a lock hides all, tells its owner once, and only its owner opens it"; scoot/lock_tests.blood "a locker that dies leaves the session shut, red, and to the next"; scoot/lock_tests.blood "the keyboard is where there is light" ("locked never comes" differs; guard_tests asserts the opposite) |
| protocols: Idle detection | scoot/idle.blood | scoot/idle_tests.blood "who waits hears once that nobody is there, and once that somebody is"; scoot/idle_tests.blood "a client that goes takes its inhibitors along" |
| protocols: Screen power | scoot/power.blood; scoot/outputs.blood (power_output) | scoot/outputs_tests.blood "a power control outlives its output, and does nothing"; scoot/locker_tests.blood "the last light goes out once the session is locked, or its locker is gone"; bench/compositor_scenes.py scene `power` |
| protocols: Clipboard and primary selection | scoot/clip.blood; scoot/drag.blood | scoot/clip_tests.blood "what one client copies the next one pastes"; scoot/clip_tests.blood "a clipboard manager sees and sets both selections from the back"; scoot/clip_tests.blood "something is dragged from one window and dropped on the other" |
| protocols: Night light | scoot/gamma.blood | scoot/wishes_tests.blood "a gamma table is measured by its output, and goes with who set it"; scoot/wishes_tests.blood "a gamma table is as long as it says, neither shorter nor longer"; bench/compositor_motion_scenes.py scene `gamma` |
| protocols: Cursor shapes | scoot/idle.blood; scoot/reload.blood (take_pointer) | scoot/idle_tests.blood "the pointer's shape is asked for by name"; bench/compositor_scenes.py scene `shapes` |
| protocols: Focus handoff | scoot/token.blood | scoot/wishes_tests.blood "a token of who was just used brings a window forward, for a while"; scoot/wishes_tests.blood "tokens do not pile up, and no two are alike"; bench/compositor_motion_scenes.py scene `activation` |
| protocols: Window icons | scoot/icon.blood; scoot/window.blood (window_commit) | scoot/world_tests.blood "a window has the icon it was given, from its next commit"; scoot/world_tests.blood "an icon is square, keeps its pictures, and does not change once given" |
| protocols: Input methods | scoot/ime.blood | scoot/ime_tests.blood "text goes from the input method to the text input that is on"; scoot/ime_tests.blood "a grab takes the keys, and each goes up where it went down"; scoot/ime_tests.blood "its popup lies under the line, or over it, and always on the output" (on the lock screen: refused on purpose) |
| protocols: Output scaling | scoot/outputs.blood (tell_scale, describe) | scoot/world_tests.blood "a fractional scale is told in 120ths, and rounded up for the rest"; scoot/world_tests.blood "a surface hears the scale when it is made and when the whole number changes"; scoot/reload_tests.blood "a scale from the socket lasts until the file is read again" |
| protocols: Single-pixel buffers | scoot/buffer.blood | scoot/wishes_tests.blood "one color comes to the same in every depth"; bench/compositor_motion_scenes.py scene `one_color` |
| protocols: Pointer scrolling | scoot/wheel.blood (roll); scoot/steps.blood | scoot/world_tests.blood "a wheel's frame reaches each pointer in the words of its version"; scoot/steps_tests.blood "clicks and small turns come to the same number of steps" |
| protocols: Relative pointer and pointer constraints | scoot/tether.blood | scoot/wishes_tests.blood "a held pointer stands where it is and still says where the hand went"; scoot/wishes_tests.blood "a hold for once ends when the pointer goes, one for good comes back with it"; bench/compositor_motion_scenes.py scene `tethers` |
| protocols: Drawing tablets | scoot/tablet.blood | scoot/tablet_tests.blood "a pen comes, writes, is lifted and goes"; scoot/tablet_tests.blood "a pen that is on a window says how the pointer looks, with the right serial"; bench/seat-talk.py scene `pens` |
| protocols: Presentation-time feedback | scoot/present.blood | scoot/wishes_tests.blood "a frame that was seen is told of with its time, and by whom"; bench/compositor_motion_scenes.py scene `presentation` (`zero_copy` and `seq` under --tty: missing, no proof) |
| protocols: Rendering hints | scoot/surface.blood; scoot/request.blood | bench/compositor_motion_scenes.py scene `partly`; bench/compositor_motion_scenes.py scene `content` |
| msg/actions: Actions | scoot/act.blood; scoot/obey.blood; scoot/translate.blood; scootctl/request.blood | scootctl/request_tests.blood "every request and action says what Rust says"; bench/compositor-compare.sh; bench/ctl/live.pl |
| msg/events: Events | scoot/desk.blood (Desk.tell, Desk.publish); scoot/report.blood | scoot/shortcut_tests.blood "whatever is registered, bound and left, a key sets off the one that took it last"; scoot/toast_tests.blood "a note says what its source did when it brings no words"; bench/ctl/live.pl (`keyboard_changed` is never sent, no proof (golden_tests only read the message)) |
| msg/events: Protocol versions | scoot-ipc (PROTOCOL_VERSION); scoot/obey.blood (.Version) | bench/ctl/live.pl |
| msg/index: The socket | scootkit/control.blood; scoot/desk.blood (Desk.open) | scoot/server_tests.blood "the control socket answers, and refuses in words"; scoot-ipc/parts_tests.blood "the socket is the one named, or the usual one, and an empty name is none" |
| msg/index: Rules an agent needs | scoot/report.blood; scoot/obey.blood; scoot/seat.blood | scoot/report_tests.blood "answers are whole whatever windows are called"; scoot/locker_tests.blood "behind a lock only what may be done is done" |
| msg/requests: Requests | scoot/obey.blood; scoot/desk.blood (Desk.takes) | scootctl/request_tests.blood "every request and action says what Rust says"; scoot/server_tests.blood "who waits for a still screen is answered in order, and not too soon"; bench/ctl/live.pl  |
| msg/requests: `type` vs `key` | scoot/keys.blood (Keyboard.open, Keyboard.chord, Keyboard.typing) | scoot/keys_tests.blood "chords are read as people write them"; scoot/keys_tests.blood "text is typed with the keys that make it" (AltGr, dead keys, second layouts: missing, no proof) |
| msg/requests: What the replies carry | scoot/report.blood; scoot-ipc/response.blood | scoot-ipc/codec_tests.blood "every message comes back as Rust writes it"; bench/compositor-compare.sh |
| msg/screenshots: Take one | scoot/obey.blood (.Screenshot) | scoot/png_tests.blood "any picture reads back as it was"; bench/compositor-compare.sh |
| msg/screenshots: Pre-LUT | scoot/obey.blood (.Screenshot): picture of the frame, before gamma | none |
| msg/screenshots: Retry rules | scoot/obey.blood (.Screenshot): answered at once, never refused for pace | none |
| msg/screenshots: The pointer in a screenshot | scoot/shoot.blood; scoot/obey.blood (.Screenshot) | scoot/capture_tests.blood "pictures come out as the frame is, with and without the pointer" (the test is of the shared painter for clients' captures) |
| msg/troubleshooting: What the socket refuses | scoot/desk.blood (Desk.open limits); scootkit/control.blood; scoot/obey.blood | scoot/server_tests.blood "the control socket answers, and refuses in words" (stalled reader and descriptor pressure: missing, no proof) |
| msg/troubleshooting: Resource bounds | scoot/state.blood; scoot/server.blood (Server.open) | scoot/world_tests.blood "wrong uses of memory have their errors"; scoot/dmabuf_tests.blood "a client has so many buffers, and fewer when others need room"; scoot/capture_tests.blood "sessions and frames have an end"; scoot/wishes_tests.blood "tokens do not pile up, and no two are alike" |
| agents/index: The loop | scoot/obey.blood; scoot/desk.blood (Desk.finish) | scoot/server_tests.blood "who waits for a still screen is answered in order, and not too soon"; bench/ctl/live.pl |
| agents/index: Launch apps without screenshots | scoot/obey.blood; scoot/report.blood (windows) | bench/compositor-compare.sh |
| agents/index: Wait for a notification | scoot/toast.blood; scoot/desk.blood (Desk.publish) | scoot/toast_tests.blood "a note says what its source did when it brings no words" (words of the note only, not the delivery) |
| agents/index: Machine-readable docs | the site, not the compositor; `scootctl` help as JSON | scootctl/text_tests.blood "the help for programs is JSON" |

## The bar

| Page: section | Where in Blood | Proof |
|---|---|---|
| cli: Commands | cli.blood `read`, main.blood `main` | scootbar/cli_tests.blood "every word is taken or refused as the Rust bar does"; scootbar/cli_tests.blood "help is asked for in every way"; bench/bar-words.pl |
| cli: `daemon` flags | flags.blood `read`, config_flags.blood `over` | scootbar/flags_tests.blood "every flag is the setting its row names"; scootbar/flags_tests.blood "without a file any list given is the whole bar, with one it is that list"; bench/bar-flags.pl |
| cli: The config file | config_parse.blood `parse`, `tree`; config_modules.blood `Config.set` | scootbar/config_tests.blood "every key lands where it should"; scootbar/config_tests.blood "a bad file names its key"; bench/parity.py |
| cli: `--check`: validate without running | reload.blood `check`, `beginning` | bench/bar-words.pl (config, flags and exit status only; nothing for the modules that should be started (missing, above) |
| cli: `scootbar msg` | msg.blood `request`, `talk`; request.blood `read`; answers.blood `Bar.answer` | scootbar/msg.blood "the words become the protocol's line"; scootbar/request_tests.blood "each request is read for what it is"; bench/bar-words.pl |
| cli: The agent interface | report.blood `Bar.query`, `Bar.write_layout`, `Bar.tell`; answers.blood `Bar.invoke`, `Bar.subscribe` | bench/parity.sh; bench/windows.sh; bench/bus-modules.py; none for the exit on a `dropped` line (missing, above) |
| cli: Edge cases | bar.blood `run`, `connect`; surfaces.blood `Bar.size`; scootkit/control.blood, scootkit/claim.blood | scootkit/control.blood "a claimed socket answers, refuses a second daemon, and is gone after"; scootkit/claim_tests.blood "three programs in any order: never two, never one out of reach, nobody's socket taken"; bench/ends.sh; none for margins wider than the output |
| cli: Exit status | main.blood `main`, `ended` | bench/bar-words.pl; bench/ends.sh; none for "no usable font (with a module placed)" (missing, above) |
| configure: The built-in default | default.blood `built_in` | scootbar/config_tests.blood "an empty file is the plain bar, not the built-in one"; scootbar/worn_tests.blood "the built-in bar is a file like any other" |
| configure: Layout | layout.blood `arrange`, `together`; letters.blood `Letters.cut`, `Letters.measure` | scootbar/layout_tests.blood "sections sit at the ends and in the middle"; scootbar/layout_tests.blood "a crowded bar cuts the right, never overlaps"; scootbar/layout_tests.blood "a left section past the middle pushes the center along" |
| configure: Fonts | letters.blood `open`; scootui/fonts.blood `open`, `choose`; reload.blood `open_font`, `Bar.adopt` | scootbar/reload_tests.blood "a font that was named is used or refused by name, and a pipe holds nobody up"; scootui/fonts_tests.blood "the one given, the look's file, its family, a usual one: and why not"; none for a bar without modules, nor for a reload with the same path or a font file overwritten in place (M10, M21) |
| configure: Font weight | scootui/fonts.blood `choose`, `family`; letters.blood `open` | scootui/fonts_tests.blood "a file's name says which face it is"; scootui/fonts_tests.blood "a family is taken whole from the first folder that has it" |
| configure: Fallback fonts and icons | scootui/fonts.blood `open`; letters.blood `open` | scootui/fonts_tests.blood "a font behind draws what the first lacks, and must load"; scootbar/reload_tests.blood "a font that was named is used or refused by name, and a pipe holds nobody up" |
| configure: Colors | style.blood `set_colors`, `color`, `Look.theme` | scootbar/config_tests.blood "every key lands where it should"; bench/bar-flags.pl |
| configure: Popup and tooltip states | style.blood `Look.theme`; sheet_paint.blood `Dress.of`; fade.blood `Way.shown` | scootbar/look_config_tests.blood "shapes, shadows and colors of states land where they should"; scootbar/fade_tests.blood "states fade between two looks that have them, else they are there at once"; bench/popups.py |
| configure: Look layer | worn.blood `start`, `again`, `relook`, `dressed`; reload.blood `Bar.reload_look`, `Bar.fade` | scootbar/worn_tests.blood "the user's setting stands, the look's fills what they left open"; scootbar/worn_tests.blood "over the built-in bar the look has the last word"; scootbar/reload_tests.blood "a look dresses what runs and starts nothing, with a module missing too"; scootbar/fade_tests.blood "a fade starts from what is seen, steps every frame and ends on time"; bench/wear-bar.sh |
| configure: What it does on the compositor | wayland.blood `Bar.start`, `Bar.layer_event`; surfaces.blood `Bar.surface`, `Bar.draw`; screen.blood `Screen.scale120` | scootbar/screen_tests.blood "the scale is the finest the compositor named, within bounds"; scootbar/region_tests.blood "a bar that shows anything through hides nothing"; none for a closed surface or the start-up note (M19, M20) |
| configure: Layers and the zone | surfaces.blood `Bar.dress`; style.blood `Stand.set` | scootbar/config_tests.blood "every key lands where it should"; bench/bar-flags.pl |
| configure: Outputs | outputs.blood `read`, `stand_on`, `places_on`, `Outputs.select`; screen.blood `Screen.settle` | scootbar/outputs_tests.blood "an output with a table stands as that says, others as the bar"; scootbar/outputs_tests.blood "any section of its own replaces all three"; scootbar/outputs_tests.blood "a bad output is refused by its key"; scootbar/screen_tests.blood "an output takes what its own table says, and only what could start"; bench/looks.sh |
| configure: Hiding the bar | answers.blood `Bar.set_shown`; surfaces.blood `Bar.show` | bench/parity.sh; bench/popup_scenes.py (a popup closes); none for a burst (missing, above) |
| configure: Not built: auto-hide | not built, as the page says | none (nothing to prove) |
| configure: Margins | style.blood `margin`; outputs.blood `follow_gap`, `set_gap`; scootkit/control.blood `layout_gap` | scootbar/outputs_tests.blood "the layout gap reaches those that follow it"; scootkit/control.blood "the gap is the first output's"; bench/bar-flags.pl |
| configure: Spacing | layout.blood `arrange`, `lines`; module.blood `Rooms.at` | scootbar/look_config_tests.blood "a mark stands between two modules of a section"; scootbar/layout_tests.blood "lines stand in the middle of the gaps that are marked"; bench/looks.sh |
| configure: Shape, opacity and depth | chrome.blood `Shadow.of`, `Room.of`; region.blood `clicks`, `solid`; painter.blood `Painter.ground` | scootbar/chrome_tests.blood "the shadow falls away from the edge the bar is at"; scootbar/chrome_tests.blood "a surface grows to the windows by all of the shadow, elsewhere by the margin"; scootbar/region_tests.blood "the bar takes clicks where it is drawn and nowhere else"; bench/looks.sh |
| configure: Effects over any look | style.blood `set_effects`, `behind`; worn.blood `dressed` | scootbar/look_config_tests.blood "shapes, shadows and colors of states land where they should"; bench/wear-bar.sh |
| configure: Islands and module chrome | layout.blood `arrange`; chrome.blood `Dress.spacing` | bench/looks.sh |
| configure: `shape`: one bar, a capsule per section, or one capsule | layout.blood `arrange`, `together`; region.blood `clicks` | scootbar/layout_tests.blood "each section is a capsule with room at its ends"; scootbar/layout_tests.blood "one island holds the sections in order, apart, in the middle"; scootbar/region_tests.blood "only the capsules take clicks"; bench/looks.sh |
| configure: `chrome`: what each module sits on | chrome.blood `chip`, `chip_inset`, `Dress.line`; painter.blood `Painter.chip`, `Painter.paint_line` | scootbar/chrome_tests.blood "modules stand apart enough for what is between them"; scootbar/chrome_tests.blood "a chip is as tall as its text at least"; bench/looks.sh |
| configure: Icons | config_icons.blood `Config.take_drawing`; drawings.blood `Drawings.add` | scootbar/config_icons_tests.blood "every module that has an icon takes any kind of it"; scootbar/config_icons_tests.blood "each module gets its own drawing"; bench/icons.sh |
| configure: Path icons | scootkit/art.blood; drawings.blood `Drawings.draw` | scootkit/art.blood "bad path data says what is wrong"; scootbar/drawings_tests.blood "paths take the bar's color, pictures keep theirs"; bench/icons.sh; none for the 1024 commands (missing, above) |
| configure: Image icons | png.blood `load`, `decode`; drawings.blood `Drawings.fitted` | scootbar/png_tests.blood "a picture is told by its size before it is unpacked"; scootbar/png_tests.blood "a missing file, a directory and an empty one say so"; scootbar/drawings_tests.blood "each size of each picture is fitted once, and not many are kept"; bench/icons.sh |
| index: Enable it | Nix modules, not Blood code; config path in config_parse.blood `default_path` | none in blood/scootbar |
| index: When the bar exits | bar.blood `run`, `Bar.turn`; main.blood `ended` | bench/ends.sh (signals); none found for the compositor going away |
| index: Drive it | msg.blood `run`; answers.blood `Bar.answer` | scootbar/msg.blood "the words become the protocol's line"; bench/parity.sh |
| modules: Modules | module.blood `Module.of`; modules.blood `Modules.open`, `Modules.leave_out` | scootbar/module_tests.blood "every module has a name, a row and its actions to itself"; scootbar/reload_tests.blood "a look dresses what runs and starts nothing, with a module missing too" |
| modules: The clock | clock.blood `Clock.read`, `Clock.write`; modules.blood `Modules.tick` | scootbar/clock_tests.blood "every specifier"; scootbar/clock_tests.blood "a zone is asked about now, and the alarm is for the next minute"; scootbar/clock_tests.blood "a format is checked when it is read"; bench/tick.sh |
| modules: Workspaces | spaces.blood `Spaces.done`, `Spaces.write`; screen.blood `Screen.space`; hands.blood `Bar.space_under` | scootbar/spaces.blood "nothing shows before done, then in the compositor's order"; scootbar/screen_tests.blood "a workspace is found by its number, its place or from the active one"; none for the start-up note (missing, above) |
| modules: The active workspace's pill | pill.blood `Row.pill`, `Row.underline`, `Row.dot`; painter.blood `Painter.paint_spaces` | scootbar/painter_tests.blood "a warm bar is placed and painted without memory, whatever its look"; bench/looks.sh |
| modules: Window title | windows.blood `Windows.show`, `Windows.focused`; painter.blood `Painter.paint_title` | scootbar/windows_tests.blood "the focused window's title is shown on its own output"; scootbar/windows_tests.blood "a long title is cut between characters, and windows are bounded"; scootbar/windows_tests.blood "any title is shown soon, focus at once, and titles at most ten times a second"; bench/windows.sh |
| modules: Column minimap | minimap.blood `Minimap.open`, `plan`, `Minimap.act`, `Minimap.mark` | scootbar/minimap_tests.blood "any strip fits its capsule: blocks in order, apart, the focused one among them"; scootbar/minimap_tests.blood "an action names the window to focus"; scootbar/minimap_tests.blood "a compositor that keeps hanging up is asked at most twice a second, and never given up"; bench/windows.sh; none for the reason in the log line (missing, above) |
| modules: Volume | volume.blood `Volume.act`, `Volume.show`; pulse.blood `Talk.handle` | scootbar/volume_tests.blood "the level shows, and changes elsewhere are followed"; scootbar/volume_tests.blood "changes are absolute, held to the limits, and one at a time"; scootbar/pulse_tests.blood "every order of clicks, unplugging and switching devices ends right"; bench/sound.sh |
| modules: Network | nets.blood `Nets.look`; network.blood `Network.show`, `Network.act`; network_join.blood `Network.join` | scootbar/nets_tests.blood "the best route decides, and the next one takes over"; scootbar/network.blood "WiFi is shown by name, strength and level"; scootbar/network_join_tests.blood "the network picked is the one that was shown, whatever came since"; bench/network.sh; bench/wifi.sh |
| modules: Brightness | light.blood `Light.open`, `Light.act`, `Light.show` | scootbar/light.blood "the first good backlight is shown, stepped and set"; bench/windows.sh |
| modules: Battery | battery.blood `Battery.refresh`, `Battery.show`; modules.blood `Modules.watch_charge` | scootbar/battery.blood "a battery shows its charge, state and class"; scootbar/battery.blood "only a power event reads the batteries again, once for a storm"; scootbar/modules_tests.blood "a battery that is low at the start did not get low"; none with a real battery |
| modules: Tray | tray.blood; tray_serve.blood `Tray.serve`; tray_menus.blood; tray_theme.blood `load` | scootbar/tray_tests.blood "it shows what has an icon and is not passive"; scootbar/tray_tests.blood "it takes over from a watcher that goes, and gives way to one that comes"; scootbar/tray_tests.blood "actions reach the item"; scootbar/tray_theme_tests.blood "an icon is looked for in order, and nowhere else"; scootbar/tray_menu_tests.blood "one goes into submenus and back"; bench/bus-modules.py; bench/popups.py |
| modules: Media | media.blood `Media.showing`, `Media.show`, `Media.act` | scootbar/media_tests.blood "what plays is shown before what played, and that before the rest"; scootbar/media_tests.blood "actions reach the player shown, within what it can"; bench/bus-modules.py |
| modules: Bluetooth | bluetooth.blood `Bluetooth.show`, `Bluetooth.toggle`; buses.blood `Buses.open_menu` | scootbar/bluetooth_tests.blood "it says off, on, or the first device connected with its charge"; scootbar/bluetooth_tests.blood "turning it on and off"; bench/bus-modules.py |
| modules: Power | power.blood `Power.press`, `Menu.press`, `Menu.sheet` | scootbar/power_tests.blood "all but the lock are asked for twice"; scootbar/power_tests.blood "a refusal shows until something is done"; scootbar/config_tests.blood "the power menu takes rows, a glyph and a command for each"; bench/power.sh |
| modules: Looks | looks.blood `Looks.rows`, `Looks.act`, `Looks.sheet` | scootbar/looks_tests.blood "the popup marks the look that is worn, closes on a choice and stays for a page"; scoot-look/picker_tests.blood "every look is on one page, in order, and no page is too long"; none for the bare click without a binding |
| modules: Pointer input | pointer.blood `Pointer.release`, `Pointer.scrolled`; hands.blood `Bar.fire`, `Bar.perform`, `quit_scoot` | scootbar/pointer_tests.blood "a click is a press and a release on one module"; scootbar/pointer_tests.blood "in any order, only a button alone clicks, and only where it went down"; scootbar/pointer_tests.blood "notches add up, a turn back starts afresh, and a wheel beats a touchpad"; scootkit/proc.blood "eight commands run at once, and a ninth is told of them"; bench/custom.sh |
| modules: Popups | popups.blood `Bar.open_popup`, `Bar.pop_key`, `Bar.settle_pops`; pops.blood; sheet_hand.blood; sheets.blood `Modules.sheet` | scootbar/pops_tests.blood "whatever is opened, drawn, changed and closed in whatever order, no compositor could object"; scootbar/sheet_tests.blood "each popup shows what its module knows"; scootbar/sheet_hand_tests.blood "the keys go through every row that can be pressed, and bring it into sight"; bench/popups.py |
| modules: Tooltips | tip.blood `Hover.look`, `wrap`; popups.blood `Bar.show_tip`, `Bar.untip` | scootbar/tip_tests.blood "a tooltip shows after a rest, once, and never beside a popup"; scootbar/tip_tests.blood "none shows when they are off"; scootbar/tip_tests.blood "a tooltip breaks at spaces, within words that are too long, and ends in dots"; bench/popups.py |
| modules: Button, push and exec modules | custom.blood `wrong_name`, `Custom.show`; config_parse.blood `Config.define` | scootbar/config_tests.blood "a file defines modules, places them and binds what they do"; scootbar/custom.blood "a name is a plain word"; bench/custom.sh |
| modules: `button` | custom.blood `Custom.show`; exec.blood `Exec.idle` | scootbar/config_tests.blood "a file defines modules, places them and binds what they do"; bench/custom.sh |
| modules: `push` | modules.blood `Modules.set`; answers.blood `Bar.answer` | scootbar/payload_tests.blood "an object says text, tooltip, class and icon"; bench/custom.sh |
| modules: The bell | bell.blood `Bell.hear`, `Bell.show`, `Bell.badge`; hands.blood `Bar.open_center` | scootbar/bell_tests.blood "the object says how many wait, and the text says what it leaves out"; scootbar/bell_tests.blood "a new one lights the badge in its color for two seconds"; scootbar/config_tests.blood "a bell takes a margin and bindings, and nothing it would show"; bench/bell.sh |
| modules: `exec` | exec.blood `Exec.start`, `Exec.hear`, `Exec.finish`; scootkit/proc.blood | scootbar/exec_tests.blood "a command's lines are shown, its last without a newline too"; scootbar/exec_tests.blood "each early end doubles the wait to a minute, and a long run resets it"; scootbar/exec_tests.blood "one that cannot start is tried again later"; scootkit/proc.blood "a killed command takes its group along"; bench/custom.sh |
| modules: The update payload | payload.blood `read_line`, `read_node` | scootbar/payload_tests.blood "a line of text is trimmed, and its controls are spaces"; scootbar/payload_tests.blood "an object says text, tooltip, class and icon"; scootbar/payload_tests.blood "what is wrong changes nothing"; none for the limits of `msg set` |
| modules: Icons | config_icons.blood; custom.blood `Custom.show` | scootbar/config_icons_tests.blood "modules without an icon take none"; scootbar/custom.blood "text kept off the bar is told instead, and a sent icon wins"; bench/icons.sh |
| theming: From a look | worn.blood `dressed`, `Fresh.over`; style.blood `Look.wear` | scootbar/worn_tests.blood "the user's setting stands, the look's fills what they left open"; scoot-look/picker_tests.blood "the bar's text is the recorded look, whatever is there"; bench/wear-bar.sh; bench/wear-live.sh |
| theming: From Stylix | a Nix module, not Blood code; the colors it writes are read by style.blood `set_colors` | none for the Nix side; scootbar/config_tests.blood "every key lands where it should" |
| troubleshooting: Symptoms | faults.blood `Faults.tell`; popups.blood `Bar.grumble`; modules.blood `Modules.leave_out`; reload.blood `open_font` | scootbar/faults_tests.blood "each kind of fault is told once a second, and a fast one hides no other"; scootbar/reload_tests.blood "a font that was named is used or refused by name, and a pipe holds nobody up"; none for the out-of-memory messages |
| troubleshooting: Diagnose without running | reload.blood `check`; report.blood `Bar.query`, `Bar.write_layout` | bench/bar-words.pl; none for the modules `--check` should start (missing, above) |

## Notifications, wallpaper and launcher

| Page: section | Where in Blood | Proof |
|---|---|---|
| scootnotify/center.md: Open it | scootnotify/pane.blood Screen.toggle_center, Screen.open_center; words.blood read_center | `bench/notify-center.sh`; `scootnotify/feed_tests.blood`: "the center hangs under the bell as far as the screen lets it" |
| scootnotify/center.md: What it shows | scootnotify/panel.blood panel, grouped; panel_paint.blood Brush.strips | `scootnotify/center_tests.blood`: "whatever the history holds, its rows are in order and all can be reached" |
| scootnotify/center.md: Act on an entry | scootnotify/drawer.blood Drawer.press, Drawer.use_it; desk.blood Desk.act_past | `scootnotify/center_tests.blood`: "each thing in the center asks for its own" |
| scootnotify/center.md: Keys and the pointer | scootnotify/nav.blood Nav.go; drawer.blood Drawer.key, Drawer.wheel | `scootnotify/center_tests.blood`: "the keyboard reaches everything and never leaves the lines"; "pages, ends and sides" |
| scootnotify/center.md: Configure it | scootnotify/config.blood parse_config; pane.blood Screen.center_wish | `scootnotify/config_tests.blood`: "a full file is read as written"; `bench/notify-center.sh` |
| scootnotify/center.md: Drive it from a script | scootnotify/pane.blood Screen.tell_center; request.blood read_request | `bench/notify-center.sh`; `scootnotify/request_tests.blood`: "each request reads back as itself" |
| scootnotify/center.md: Troubleshooting | as the sections above | `bench/notify-center.sh` |
| scootnotify/cli.md: Commands | scootnotify/words.blood read_words; main.blood main | `scootnotify/words_tests.blood`: "what is not a daemon's or msg's word is told apart" |
| scootnotify/cli.md: Configure | scootnotify/main.blood check; config.blood read_config | `bench/notify.sh`; `scootnotify/config_tests.blood`: "what is wrong is said by name, as the Rust daemon says it" |
| scootnotify/cli.md: Ask the running daemon | scootnotify/words.blood read_msg; daemon.blood House.request; client.blood ask | `scootnotify/words_tests.blood`: "each command asks for its thing and prints what is wanted"; `bench/notify.sh` |
| scootnotify/cli.md: Aim at a card | scootnotify/aim.blood aim; shown.blood Screen.tell | `bench/notify-hands.sh`, `bench/notify-around.sh` |
| scootnotify/cli.md: Wait for one | scootnotify/client.blood await_card, first_match | `bench/notify.sh` |
| scootnotify/cli.md: The control socket | scootkit/control.blood Server.accept, subscribe, publish (12 connections, no 30 s limit: differs) | `scootkit/control.blood`: "a full house drops its oldest client that is not subscribed" (checks Blood's own number); refusal of a 5th subscriber and the 30 s: none |
| scootnotify/cli.md: The JSON view | scootnotify/say.blood say_card | `bench/notify.sh`; `scootnotify/service_tests.blood`: "subscribers hear of what they asked for, in words that parse" |
| scootnotify/cli.md: History entries | scootnotify/say.blood say_entry; client.blood entry_lines | `bench/notify.sh` |
| scootnotify/cli.md: Troubleshooting | as the sections above; the `dropped` line is never sent | `bench/notify.sh`; dropped subscriber: none |
| scootnotify/configure.md: Placement | scootnotify/screen.blood Screen.output, Screen.margins; config.blood Config.set | `bench/notify-look.sh`; `output` that is gone and its warning: none |
| scootnotify/configure.md: Timeouts and urgency | scootnotify/desk.blood Limits.stay, Desk.pause, Desk.expire; screen.blood Screen.watch, Screen.holds | `scootnotify/desk_tests.blood`: "a card stays as long as it asks, within limits, and closes in the order of time"; "time that stands still is not lost"; idle and lock feeding the pause: none |
| scootnotify/configure.md: Limits | scootnotify/desk.blood Desk.allow, Desk.make_room | `scootnotify/desk_tests.blood`: "a sender in a hurry is slowed down, and only that one"; "the oldest makes way, a critical one only among its like" |
| scootnotify/configure.md: History | scootnotify/desk.blood Desk.remember, Desk.trim, Desk.restore | `scootnotify/desk_tests.blood`: "a held one comes back under its own id, a closed one under a new one" |
| scootnotify/configure.md: Do not disturb | scootnotify/quiet.blood Quiet.look, Quiet.choose; hours.blood Hours.at | `scootnotify/hours_tests.blood`: "a choice holds until the quiet hours next change"; "quiet hours begin and end on the minute, over midnight too" |
| scootnotify/configure.md: The bar feed | scootnotify/feed.blood Feed.due, Feed.answer; daemon.blood House.call_bar | `scootnotify/feed_tests.blood`: "whatever the bar does, once it is well the bell shows what is true"; `bench/notify-swap.py` |
| scootnotify/configure.md: Rules | scootnotify/rules.blood judge, Rule.applies; daemon.blood House.settle | `scootnotify/config_tests.blood`: "rules say together what applies"; `bench/notify.sh` |
| scootnotify/configure.md: The look layer | scootnotify/look.blood read_look, Look.set, dressed | `bench/notify-look.sh` |
| scootnotify/configure.md: Effects over any look | scootnotify/look.blood dressed, Dressed.own | `bench/notify-look.sh` |
| scootnotify/configure.md: Depth | scootnotify/paint.blood Brush.cast, Brush.shadow, Brush.sheet | `scootnotify/paint_tests.blood`: "any part of the cards and of the center is as it is in the whole"; `bench/notify-look.sh` |
| scootnotify/configure.md: Frosted backdrop | scootnotify/behind.blood Screen.look_behind, Screen.see_frost, Screen.reduce | `bench/notify-frost-parity.sh` |
| scootnotify/configure.md: The card | scootnotify/stack.blood stack; paint.blood Brush.card | `scootnotify/stack_tests.blood`: "whatever is on the cards, nothing overlaps, sticks out or is forgotten"; `bench/notify-shapes.sh` |
| scootnotify/configure.md: Icons | scootnotify/art.blood portray, by_name; screen.blood Screen.read_themes (on the daemon's own thread: differs) | `bench/notify-look.sh` (that icons show); reading in the background: none |
| scootnotify/configure.md: Card styles | scootnotify/look.blood Look.over; tones.blood Look.block; wear.blood Closet.wear | `bench/notify-look.sh` |
| scootnotify/configure.md: Fonts | scootnotify/screen.blood font_for; scootui/fonts.blood | `scootui/fonts_tests.blood`: "the one given, the look's file, its family, a usual one: and why not"; `bench/notify-look.sh` |
| scootnotify/configure.md: Title weight and spacing | scootnotify/look.blood Look.track; rows.blood measure | `scootnotify/stack_tests.blood`: "rows break at spaces, in words too long, and where the sender did"; `bench/notify-look.sh` |
| scootnotify/configure.md: Motion | scootnotify/motion.blood Moves.turn, Moves.pose | `scootnotify/motion_tests.blood`: "a card comes and goes the way the look says" |
| scootnotify/index.md: What it does | scootnotify/daemon.blood run; service.blood Service.call | `bench/notify.sh`, `bench/notify-hands.sh` |
| scootnotify/index.md: Install | not in the programs: install and packaging text | none |
| scootnotify/index.md: Spec conformance | scootnotify/service.blood Service.call; arrival.blood read_notify; markup.blood read_markup | `bench/notify.sh`; `scootnotify/arrival_tests.blood`: "a call is read as it was meant" |
| scootnotify/index.md: Nix | not in the programs: install and packaging text | none |
| scootbg/cli.md: Commands | scootbg/cli.blood read_command | `bench/bg-cli.pl`; `scootbg/cli_tests.blood`: "the words mean what they say" |
| scootbg/cli.md: When a command returns, and its exit status | scootbg/settle.blood Daemon.settle_waiters; client.blood send; main.blood carry_out | `bench/bg-cli.pl`, `bench/bg-basic.steps` |
| scootbg/cli.md: Slideshows | scootbg/slides.blood slides_in, Slideshow.next, Daemon.turn_slide | `bench/bg-slides.steps`; `scootbg/files_tests.blood`: "a slideshow goes round all its files, in order or drawn once each" |
| scootbg/cli.md: `apply-config` | scootbg/deliver.blood apply_config; section.blood read_section; apply.blood Daemon.apply | `bench/bg-config.steps`; `scootbg/request_tests.blood`: "what a section may not say is refused by name" |
| scootbg/cli.md: `check-image` | scootbg/file.blood check_picture | `bench/bg-pictures.sh` |
| scootbg/cli.md: `sample-image` | scootbg/draw.blood sample; file.blood map_picture | `bench/bg-pictures.sh` |
| scootbg/cli.md: `query` | scootbg/answer.blood Daemon.query | `bench/bg-daemon.sh`, `bench/bg-basic.steps` |
| scootbg/from-url.md: A wallpaper from a link | scootbg/fetch.blood fetch, download, curl_failure, sweep | `bench/bg-web.steps`; `scootbg/files_tests.blood`: "why a download failed is said in one line" |
| scootbg/from-url.md: From Nix: fetch at build time | not in the programs: install and packaging text | none |
| scootbg/images.md: Colors and images | scootbg/picture.blood place_picture; draw.blood draw_picture; decode.blood read_bitmap (no limit of 65536 for a scaled side: differs) | `bench/bg-scale.steps`, `bench/bg-pictures.sh`; `scootbg/draw_tests.blood`: "a placed picture shows only what there is, where there is room"; the 65536 limit: none |
| scootbg/images.md: Scale | scootbg/screen.blood Screen.pixels, Screen.derived | `scootbg/screen_tests.blood`: "a surface covers the output at any scale, and a fraction for another is not used"; `bench/bg-basic.steps` |
| scootbg/index.md: The `[wallpaper]` section | scootbg/section.blood read_section; apply.blood Daemon.put_section | `bench/bg-config.steps` |
| scootbg/index.md: Variants by time of day | scootbg/hours.blood Section.variant, Daemon.hour_came | `scootbg/hours_tests.blood`: "the variant that names most is shown, and the hour counts for more"; `bench/bg-stand-ins.steps` |
| scootbg/index.md: A file per output shape | scootbg/section.blood nearest, file_for | `scootbg/hours_tests.blood`: "an output gets the file for the shape nearest its own"; `bench/bg-stand-ins.steps` |
| scootbg/index.md: One wallpaper per workspace | scootbg/section.blood read_workspaces; choices.blood Choices.winner | `bench/bg-config.steps`, `bench/bg-spaces.steps` |
| scootbg/index.md: A picture for your lock screen | scootbg/copies.blood lock_copy, lock_file; folder.blood Daemon.settle_folders | `scootbg/files_tests.blood`: "the index names the copies that are there, and only those"; `bench/bg-daemon.sh` with COPIES=1 |
| scootbg/index.md: A backdrop for frosted surfaces | scootbg/copies.blood frost_copy, frost_head | `scootbg/copies_tests.blood`: "the copies are the ones Rust made"; `bench/bg-daemon.sh` with COPIES=1 |
| scootbg/index.md: The daemon and its socket | scootbg/daemon.blood serve; scootkit/control.blood; scootbg/request.blood read_request | `scootbg/request_tests.blood`: "a request is read as it was meant"; `scootkit/control.blood`: "a claimed socket answers, refuses a second daemon, and is gone after" |
| scootbg/outputs.md: One output or every output | scootbg/choices.blood Choices.winner, Choices.put | `scootbg/choices_tests.blood`: "the latest wish counts, in whatever order wishes are done"; `bench/bg-basic.steps` |
| scootbg/restore.md: Restore | scootbg/state.blood read_state, write_state; keep.blood Keeper.save; apply.blood Daemon.start_with | `scootbg/state_tests.blood`: "what is written is read again"; `bench/bg-basic.steps`, `bench/bg-config.steps` |
| scootbg/transitions.md: Options | scootbg/cli.blood read_command; given.blood Given.entrance | `bench/bg-cli.pl` |
| scootbg/transitions.md: The kinds | scootbg/easing.blood Entrance.at; field.blood Field.front, light_of; times.blood brightest | `bench/bg-ways.sh`; `scootbg/ways_tests.blood`: "a way in starts with the old, ends with the new, and never goes back" |
| scootbg/transitions.md: How it works | scootbg/play.blood Daemon.enter, Daemon.playing; player.blood Player.play | `bench/bg-ways.steps`, `bench/bg-back.steps` |
| scootbg/transitions.md: See also | links only | none |
| scootbg/troubleshooting.md: Symptoms | as the sections of the other pages (the words "out of memory ... for scaling" do not exist: differs) | `bench/bg-basic.steps`, `bench/bg-config.steps`; out of memory: none |
| scootbg/troubleshooting.md: Diagnose with query | scootbg/answer.blood Daemon.query | `bench/bg-daemon.sh` |
| scootbg/workspaces.md: How switching works | scootbg/daemon.blood Daemon.workspaces_changed; spaces.blood Spaces.active | `bench/bg-spaces.steps`; `scootbg/screen_tests.blood`: "an output shows the active workspace of its own group" |
| scootbg/workspaces.md: What it costs | scootbg/settle.blood Daemon.draw_ahead, Daemon.drop_arts | `bench/bg-cost.sh` (measures, no pass or fail) |
| scootbg/workspaces.md: Animated images | scootbg/frames.blood check_frames; decode.blood first_frame | `bench/bg-pictures.sh`, `bench/bg-spaces.steps` |
| scootbg/workspaces.md: Saved and restored | scootbg/state.blood write_wish; choices.blood Choices.tidy | `bench/bg-spaces.steps`; `scootbg/choices_tests.blood`: "a workspace keeps its place in the list, whatever is kept meanwhile" |
| scootbg/workspaces.md: See also | links only | none |
| scootlaunch/cli.md: Commands | scootlaunch/args.blood read; main.blood main | `scootlaunch/args_tests.blood`: "command lines, right and wrong"; `bench/launch.py` |
| scootlaunch/cli.md: Dmenu mode | scootlaunch/lines.blood read, split; panel.blood run, print | `bench/launch-panel.py`; `scootlaunch/lines_tests.blood`: "lines are what lies between line ends" |
| scootlaunch/cli.md: Run mode | scootlaunch/others.blood commands; panel.blood App.act | `bench/launch-panel.py`; `scootlaunch/others_tests.blood`: "a command is a file that may be run, by the first folder that has it" |
| scootlaunch/cli.md: Windows mode | scootlaunch/others.blood windows; panel.blood run | `bench/launch-panel.py` |
| scootlaunch/cli.md: Switcher mode | scootlaunch/switcher.blood open, App.drive; cards.blood Cards.take | `bench/launch-switcher.py`; `scootlaunch/cards_tests.blood`: "whatever scoot tells, what is shown is what it last said" |
| scootlaunch/cli.md: Per-invocation colors | scootlaunch/look.blood color; args.blood hex | `bench/launch-panel.py` |
| scootlaunch/cli.md: Ranking | scootlaunch/rank.blood Finder.score; history.blood History.weight | `scootlaunch/rank_tests.blood`: "every score is what the rules give"; `bench/launch.py` |
| scootlaunch/cli.md: The agent JSON schema | scootlaunch/entry.blood Entry.json | `bench/launch.py` |
| scootlaunch/cli.md: Run one entry headlessly | scootlaunch/main.blood run; start.blood Job.start, Report.json; choose.blood choose | `bench/launch-start.py`; `scootlaunch/choose_tests.blood`: "only a whole id is taken" |
| scootlaunch/cli.md: Look picker | scootlaunch/looks/picker.blood; looks/ask.blood send | `bench/launch-looks.py` |
| scootlaunch/cli.md: Troubleshooting | as the sections above | `bench/launch-ends.py`, `bench/launch.py` |
| scootlaunch/index.md: What it does | scootlaunch/files.blood index; panel.blood open (no cache of the index on disk: differs) | `bench/launch.py`, `bench/launch-panel.py` |
| scootlaunch/index.md: Install | not in the programs: install and packaging text | none |
| scootlaunch/index.md: Nix | not in the programs: install and packaging text | none |
| scootlaunch/looks.md: Keys | scootlaunch/looks/model.blood Model.aside, Model.down, Model.typed; looks/picker.blood | `scootlaunch/looks/looks_tests.blood`: "whatever is typed, pressed and asked, the focus is on what is shown"; `bench/launch-looks.py` |
| scootlaunch/looks.md: What the preview changes | scootlaunch/looks/picker.blood; looks/model.blood Model.choice | `scootlaunch/looks/looks_tests.blood`: "a trial leaves the rest of the desktop alone, what is kept does not"; `bench/launch-looks.py` |
| scootlaunch/looks.md: Wallpapers | scootlaunch/looks/model.blood Model.walls, wearer; looks/paint.blood Painter.settle; scootlaunch/looks/sample.blood Sampler.turn, Sampler.gather | `scootlaunch/looks/looks_tests.blood`: "every look wears its own wallpaper first, then each other's once" |
| scootlaunch/looks.md: Where it opens | scootlaunch/looks/picker.blood; looks/desk.blood lay | `scootlaunch/looks/looks_tests.blood`: "nothing is laid out past the pane and a click finds what is under it"; `bench/launch-looks.py` |
| scootlaunch/looks.md: Drive it from a script or an agent | scootlaunch/looks/ask.blood read_ask, state (`keyboard` differs) | `scootlaunch/looks/looks_tests.blood`: "a request is one the gallery knows, or is refused with a reason"; `bench/launch-looks.py`; the value of `keyboard`: none |
| scootlaunch/panel.md: Size | scootlaunch/layout.blood wanted, fit_rows | `scootlaunch/layout_tests.blood`: "few entries still have room, and a length that is there stays"; `bench/launch-panel.py` |
| scootlaunch/panel.md: Icons | scootlaunch/picture.blood Pictures.put, initial; scootui/icons.blood | `bench/launch-icons.py`, `bench/launch-panel.py` |
| scootlaunch/panel.md: Keys | scootlaunch/ui.blood Ui.key, Ui.click; panel.blood App.hear | `scootlaunch/ui_tests.blood`: "keys lead to a choice that fits what is typed"; `bench/launch-panel.py` |
| scootlaunch/panel.md: Config | scootlaunch/config.blood read | `scootlaunch/config_tests.blood`: "what the file may say" |
| scootlaunch/panel.md: What a pick launches | scootlaunch/exec.blood words; launch.blood platform; start.blood Job.run | `scootlaunch/exec_tests.blood`: "commands as the specification has them"; `bench/launch-start.py` |
| scootlaunch/panel.md: Windows | scootlaunch/others.blood windows, find; panel.blood run | `bench/launch-panel.py`; `scootlaunch/others_tests.blood`: "a program is found by its id, then its windows' name, then in any case" |
| scootlaunch/panel.md: Theming | scootlaunch/look.blood load, Look.set | `scootlaunch/look_tests.blood`: "each key sets its own"; `bench/launch-panel.py` |
| scootlaunch/panel.md: App colors | scootlaunch/ui.blood app_hue; scootkit/hue.blood; scootlaunch/picture.blood Pictures.color | `scootkit/hue.blood`: "the twelve colors are the Rust shell's, on a dark ground and a light one" |
| scootlaunch/panel.md: Depth and motion | scootlaunch/draw.blood room, Panel.shade; motion.blood | `bench/launch-panel.py` |
| scootlaunch/panel.md: Effects over any look | scootlaunch/look.blood Loaded.effects | `bench/launch-panel.py` |
| scootlaunch/panel.md: Depth | scootlaunch/draw.blood Panel.shade; scootkit/depth.blood | `bench/launch-panel.py`; `scootkit/depth_tests.blood`: "a shadow stays off what its card covers whole" |
| scootlaunch/panel.md: Motion | scootlaunch/motion.blood Motion.pose, Motion.go; panel.blood App.leave | `scootlaunch/motion_tests.blood`: "it comes from a little smaller and unseen, and ends as itself"; `bench/launch-panel.py` |
| scootlaunch/panel.md: Troubleshooting | as the sections above | `bench/launch-ends.py`, `bench/launch-panel.py` |

## Looks, lock and login

| Page: section | Where in Blood | Proof |
|---|---|---|
| scootlock/index.md: (intro) | scootlock/lock.blood run, answers; core.blood Lock.next; scootui/surface.blood Shell.lock | "every order of keys, answers, deaths and time: only a yes opens it"; lock-parity.sh |
| scootlock/index.md: Set up PAM first | scootlock-check/main.blood main; scootpam/pam.blood authenticate, account, credentials; scootlock/checker.blood understand | "only a yes that was asked for is a yes"; lock-faults.sh |
| scootlock/index.md: Use it | scootlock/lock.blood Locker.key, Locker.turn_once; core.blood Lock.types; scootui/line.blood Line.key | "long evenings of guessing"; "what is shown while it checks, waits and rests"; lock-scenes.sh (basic, edit, capslock, lockout); lock-auto.sh |
| scootlock/index.md: Screen readers | scootlock/hears.blood Hears.*, table; lock.blood Locker.reader_key | lock-scenes.sh (heard); a11y.sh |
| scootlock/index.md: Start one from the lock screen | scootlock/reader.blood Reader.*; lock.blood Locker.start_reader, Locker.no_reader; stage.blood Settings.read | "the keys in every order: one reader at the most, and it goes when it is told"; lock-scenes.sh (reader) |
| scootlock/index.md: Options | scootlock/cli.blood parse; stage.blood load | "the command line reads as the Rust locker's does" |
| scootlock/index.md: Exit status | scootlock/main.blood main; stage.blood failed; lock.blood run | lock-parity.sh; lock-scenes.sh (second, gone, wrongfd) |
| scootlock/index.md: If scootlock crashes | compositor side; scootlock/stage.blood own_scope | lock-scenes.sh (killed); lock-auto.sh |
| scootlock/index.md: Limits | scootlock/core.blood Lock.*, cost; scootui/line.blood Line.secret; checker.blood Checker.ask | "the password reaches the checker, whole and once"; "a password's memory is its own page and is wiped" |
| scootlock/index.md: The backdrop | scootlock/backdrop.blood pick, load; scootui/draw/decode.blood backdrop | "the index names files right beside it, and nothing else"; "a picture is read only where scootbg would put one"; lock-scenes.sh (picture) |
| scootlock/index.md: Which side the text takes | scootui/draw/look.blood Look.parse; draw/place.blood Place.new; scoot-look/render.blood Look.text_side | "a narrow screen puts all in the middle, a wide one at the side asked for"; "the login screen writes away from what the picture shows" |
| scootlock/index.md: Motion | scootui/draw/ease.blood; draw/look.blood Look.set; draw/words.blood | "motion starts at nothing and ends whole, and turns back from where it is"; "a file that says nothing of motion has none, and a spring bounces whole"; lock-scenes.sh (still) |
| scootlock/index.md: Your picture | scootui/draw/decode.blood face, face_of; draw/avatar.blood Avatar.new | "a login that is no file name reads no file"; greet-scenes.sh (face) |
| scootlock/index.md: Troubleshooting | scootlock/stage.blood words, load, failed; words.blood message; checker.blood | lock-scenes.sh (badlook, noted, reader); lock-faults.sh |
| scootgreet/index.md: (intro) | scoot-greet/main.blood main; cli.blood command | none for the overview itself; see the rows below |
| scootgreet/index.md: What `scootgreet login` does | scoot-greet/login.blood Login.next; talk.blood Talk.reply | "every way a login can go ends clean"; greet.sh |
| scootgreet/index.md: Install | not Blood code (Nix modules, packaging) | none |
| scootgreet/login.md: (intro) | scoot-greet/main.blood log_in | greet.sh |
| scootgreet/login.md: Set it up | scoot-greet/main.blood log_in, answers; the rest is greetd configuration | greet.sh |
| scootgreet/login.md: Flags | scoot-greet/cli.blood login_command, flag_at, value_at, unknown; main.blood given | "a flag counts once"; "no secret and no guess of one is repeated from the command line"; greet.sh (command lines, one with half a character) |
| scootgreet/login.md: Answers | scoot-greet/answer.blood Answer.took, Answer.end; main.blood read_line, answers; kernel.blood refuse_dumps | "an answer is taken as it was typed, or not at all"; "an answer is never copied to the heap"; "the kernel protects an answer" |
| scootgreet/login.md: After a wrong answer | scoot-greet/talk.blood rest, Talk.may_go_on; login.blood Login.rests; lockout.blood is_lockout | "the wait doubles up to its end, and only a session ends it"; "after a refusal it tries again only if there may be an answer" |
| scootgreet/login.md: Sessions | scoot-greet/sessions.blood find_session, session, without_codes, data_dirs | "a session is its whole command, or nothing" |
| scootgreet/login.md: Exit status and output | scoot-greet/main.blood main, tell; login.blood Login.complain | "every way a login can go ends clean"; greet.sh |
| scootgreet/login.md: What it guarantees | scoot-greet/talk.blood Talk.cancel, Talk.lost; main.blood cancel_over; shown.blood bare | "one session at the most, and nothing left behind, whatever happens"; "words for a terminal hold nothing that cannot be seen"; "PAM may talk, but not for ever, and not of locks" |
| scootgreet/login.md: Troubleshooting | scoot-greet/main.blood log_in, answers; login.blood Login.complain; frame.blood read | "a session that does not start is cleared away on the spot"; greet.sh |
| scootgreet/screen.md: (intro) | scoot-greet/supervise.blood supervise; greeter.blood greet | greet-parity.sh; greet-session.sh |
| scootgreet/screen.md: From a package | not Blood code (Nix modules, packaging) | none |
| scootgreet/screen.md: The text login's session | not Blood code (the scootgreet-greeter script and greetd settings) | none |
| scootgreet/screen.md: Set it up | not Blood code (packaging, PAM); settings read by scoot-greet/settings.blood load_settings | greet-parity.sh (the settings only) |
| scootgreet/screen.md: On NixOS | not Blood code (Nix modules, packaging) | none |
| scootgreet/screen.md: Logging in | scoot-greet/flow.blood Flow.*; greeter.blood Greeter.key; people_row.blood; corner.blood | "a login, as it is shown"; "refusals say the same of every name typed, and count down from the third on"; "what is typed ahead waits for a plain password and nothing else"; greet-parity.sh |
| scootgreet/screen.md: Screen readers | scoot-greet/hears.blood Hears.*, Greeter.tell_reader; reader.blood Reader.* | greet-scenes.sh (heard, reads, noreader); a11y.sh |
| scootgreet/screen.md: Who it offers | scoot-greet/people.blood read_people, lets_in; plan.blood plan, Plan.offer_for; memory.blood recall, remember; names.blood | "people are the accounts of people whose shell lets them in"; "a login is remembered over what others wrote meanwhile, and over nothing unreadable"; "nobody's session tells who there is when the list is hidden" |
| scootgreet/screen.md: Settings | scoot-greet/settings.blood Settings.set; roster.blood Roster.equip. | "a setting that cannot be used is named and left"; greet-scenes.sh (badset, large, contrast, named); scoot-greet/list_tests.blood (what fallback-session starts with) |
| scootgreet/screen.md: Power buttons | scoot-greet/powers.blood Powers.*; controls.blood Controls.ask, Controls.confirm | "logind in every order: what it said last counts, and only what it was asked"; "nothing is done without two yeses, and Escape always leads back"; "each refusal has its words"; greet-scenes.sh (logind, corner) |
| scootgreet/screen.md: What it says, and where | scoot-greet/journal.blood journal, write_diary; supervise.blood Watched.tell, Watched.note; say.blood | greet-session.sh; "the last 64 lines are kept"; "each end has its words" |
| scootgreet/screen.md: When the text login comes up | scoot-greet/vigil.blood Vigil.*, End.why; supervise.blood watch, startup_of | "a login ends well, whatever comes after it, and nothing else does"; "the time for the first picture"; greet-session.sh; greet-scenes.sh (hung, struck) |
| looks/index.md: (intro) | scootctl/look.blood; scootctl/looks/run.blood run | "a right command is known by its name"; look-ctl.pl |
| looks/index.md: Cycle and preview | scootctl/looks/choose.blood in_turn, cycle, keep, start_timer; pending.blood; revert.blood | "next goes round all the others once, prev the other way, random never stays"; "the power may go at every step of a change that is on trial"; look-ctl-cases.pl (in turn, a trial ...) |
| looks/index.md: Switch automatically | scootctl/looks/auto.blood auto, turn_on, turn_off, arm | look-ctl-cases.pl (auto ...) |
| looks/index.md: On a schedule | scootctl/looks/units.blood is_light, Plan.of, timer | "each minute of the day is light or dark, and turns at the two hours" |
| looks/index.md: At sunrise and sunset | scootctl/looks/auto.blood with_sun; scoot-look/sun.blood Place.next_change | "sunrise and sunset are where an almanac has them"; "each change is one, and none comes between" |
| looks/index.md: Following the desktop setting | scootctl/looks/auto.blood with_desktop, shade_of, ask | look-ctl-cases.pl (the desktop says ...) |
| looks/index.md: Every trigger | scootctl/looks/auto.blood install_units, foreign, stand_of; units.blood read_service | "what a unit says is read back as it was meant"; "a unit names no path that systemd would read as another" |
| looks/index.md: Pick and apply | scootctl/looks/pick.blood pick, gallery; apply.blood apply_look; swap.blood swap | "what the picker says is a pick only if it is one"; "all go to the new look or all go back, whatever anyone answers"; look-ctl-cases.pl (apply ..., pick from a menu) |
| looks/index.md: Another look's wallpaper | scootctl/looks/draft.blood wear_paper, Draft.wear; apply.blood paper_of | look-ctl-cases.pl (wallpapers, sync with a borrowed wallpaper) |
| looks/index.md: What is live and what is next-launch | scootctl/looks/leaves.blood tell_programs, tell_terminals; peers.blood; scoot-look/follower.blood | "an app takes a look whole, keeps the user's own, and stands when there is none"; look-ctl-cases.pl (themed programs, daemons) |
| looks/index.md: The chrome fades with the wallpaper | scoot-look/shift.blood Shift.at; follower.blood Follower.step; scootctl/looks/swap.blood | "a fade ends on its colors, and text on it is never lost"; "looks that come one on the other never jump, and the last one stays" |
| looks/index.md: Third-party daemons | scootctl/looks/leaves.blood reload_mako, restart; scoot-look/others.blood | look-ctl-cases.pl (daemons, no daemons to ask) |
| looks/index.md: Files and flags | scootctl/looks/store.blood Draft.render, prune; scoot-look/state.blood point, write_whole; scootctl/looks/ask.blood | "the power may go at every step of a change"; "the newest renders are kept, and any that is shown"; "the state is where the session says, then where the user keeps it" |
| looks/index.md: Dark mode and the toolkit step | scootctl/looks/toolkit.blood write_settings, restore_settings, write_toolkit_files; choose.blood switch_toolkit | "a setting somebody else made is never written over"; "only a file a look wrote is written again"; look-ctl-cases.pl (someone else sets a key, a broken dconf) |
| looks/index.md: Terminal (foot) | scootctl/looks/foot.blood foot_version, old_foot_note; leaves.blood foot_note; scoot-look/others.blood Look.foot, Look.foot_old | "foot's version is the first word that reads as one"; "terminals: alpha to two digits, sixteen colors, two shapes" |
| looks/index.md: Helix, Neovim, btop and starship | scootctl/looks/wiring.blood; scoot-look/files.blood Look.files; folder.blood btop_problem | "a ready-made theme is what its name says"; look.sh |
| looks/index.md: One-time setup (no Nix) | scootctl/looks/wiring.blood includes, wiring; show.blood tell_wiring | look-ctl.pl |
| looks/index.md: The Nix catalog | not Blood code (Nix modules, packaging); scootctl/looks/declared.blood read_declared | look-ctl-cases.pl (owned by nix) (the claims only) |
| looks/index.md: Look packs | not Blood code (Nix modules, packaging) | none |
| looks/index.md: `scoot look sync` | scootctl/looks/sync.blood verdict, sync_held; declared.blood | "a sync wears what is newly declared and else what was chosen"; "a look that got a new name is no new declaration"; look-ctl-cases.pl (sync ...) |
| looks/index.md: Authoring | scootctl/looks/new.blood new_look; save.blood save; watch.blood watch_look; judge.blood validate, build | "a new look takes nobody's place and leaves nothing behind"; "whatever the configs say, what is saved of them is a look"; look-watch.py |
| looks/index.md: From your own wallpaper | scootctl/looks/new.blood picture_at, draw_look; scoot-look/from_picture.blood; picture.blood | "any picture makes a look that can be read, dark or light"; "six pictures give the looks they always gave"; look-make.pl |
| looks/index.md: Sharing | scootctl/looks/export.blood export; install.blood install; parcel.blood Parcel.of_tar; download.blood | "only what a look uses is packed"; "a tar file gives its files and nothing that climbs, points or runs"; look-take.py |
| looks/index.md: Install from git | scootctl/looks/repository.blood source_of, check_url, cloned; install.blood | "a word is a repository only by a plain https or ssh address"; "of a repository only plain files of a look are read"; look-take.py |
| looks/index.md: Exit codes and JSON | scootctl/looks/tell.blood Object.*, show; choose.blood change_object; show.blood json_of | look-ctl.pl; "a wrong command is refused in Rust's words" |
| reference/look-format.md: (intro) | scoot-look/read.blood read; look.blood resolve | "any damaged look is refused with a reason, or reads, resolves and renders"; look.sh |
| reference/look-format.md: A look is a directory | scoot-look/folder.blood read_plain, check_pictures, subject_beside; catalog.blood | "a folder in the Nix store is named without its hash"; "looks are found in order, the first of a name winning, and each oddity is told" |
| reference/look-format.md: look.toml | scoot-look/read.blood shape, Sheet.read_token, check; rules.blood; tokens.blood | "each setting out of its bounds is named with what it must be"; look.sh |
| reference/look-format.md: Per-app override keys and values | scoot-look/apps.blood app_rule, check_apps; look.blood Look.in_app | "the bar's own settings win, its corners have a limit, and what it would refuse is left out"; look.sh |
| reference/look-format.md: State ladder | scoot-look/read.blood Sheet.read_state; look.blood Look.step, Look.ring. Wording differs from the quoted symptom (read.blood:126) | look.sh (but it compares only the first words of a TOML error) |
| reference/look-format.md: extends | scoot-look/look.blood Sheet.extend, resolve, replacement, migrate | "a base is found, a retired one replaced, and a ring of them refused" |
| reference/look-format.md: Values | scoot-look/words.blood is_color, is_tint, is_family; rules.blood Rule.fits; look.blood Sheet.unsaid | "each setting out of its bounds is named with what it must be"; "what is left unsaid follows what is said" |
| reference/look-format.md: Contrast | scoot-look/contrast.blood Look.pairs, Pair.low; color.blood contrast | "contrast is the standard's"; "a pair is low below its least, and only there" |
| reference/look-format.md: Translucent surfaces over any wallpaper | scoot-look/contrast.blood Look.glasses, Glass.floor, Glass.legible | "the worst wallpaper is found without trying them all"; "a surface too clear to read on is told how much to close" |
| reference/look-format.md: Rendered fragments | scoot-look/files.blood Look.files; render.blood; others.blood | "toolkits get the look's names, sizes and colors"; "scootbg's settings are all text and its pictures are full paths"; look.sh |
| reference/look-format.md: Validate and build | scoot-look/main.blood validate, build; scootctl/looks/judge.blood validate, build; built.blood | look.sh; look-ctl-cases.pl (a build over a build) |
| reference/look-format.md: Generate from pixels | scoot-look/from_picture.blood; picture.blood read_ppm; clusters.blood; roles.blood | "four hundred noisy pictures give the looks they always gave"; "a picture over a base keeps the base's words and its own colors"; look-make.pl |
| reference/look-format.md: Import from base16 | scoot-look/scheme.blood read_scheme, read_yaml; base16.blood import_base | "a scheme becomes a look of its own name, and says what is wrong with it"; "damage to a scheme never gives a look that is not one"; look-make.pl |
| reference/look-targets.md: (intro) | scootctl/looks/targets.blood read_targets, filled; scoot-look/targets.blood | look-ctl-cases.pl (targets, own targets) |
| reference/look-targets.md: Make a target | scootctl/looks/targets.blood read_one, filled, reload_targets | look-ctl-cases.pl (own targets) |
| reference/look-targets.md: target.toml | scoot-look/targets.blood read_target, check_reload; scootctl/looks/targets.blood clash, check_output, reload_targets; helpers.blood started | "a target names files that stay under the config folder"; "outputs that cannot both be there clash"; look-ctl-cases.pl (own targets); none that a reload's own children end with it |
| reference/look-targets.md: Template tokens | scoot-look/targets.blood Look.token, Look.fill | "a template gets each token as asked, a target's own first" |
| reference/look-targets.md: Overrides from a look | scoot-look/read.blood shape; targets.blood check_targets, fill_from. Wording differs from the quoted symptom, and no line is given (read.blood:85) | "a template gets each token as asked, a target's own first"; look.sh (but it compares only the first words of a TOML error) |
| reference/look-targets.md: Starter pack | template files, not Blood code; rendered by scoot-look/targets.blood Look.fill | none for the shipped templates |
| reference/look-targets.md: Add a pack | scootctl/looks/add_target.blood add_target, read_pack, Offered.review, put_targets | "the review of a target hides nothing"; look-take.py |
| scoot/theming.md: (intro) | scootctl/looks/apply.blood apply_look; scoot-look/files.blood | look-ctl.pl |
| scoot/theming.md: Where the wallpaper's subject sits | scoot-look/folder.blood subject_beside, subject_of; render.blood Look.text_side; scootctl/looks/draft.blood Draft.subject | "the login screen writes away from what the picture shows" |
| scoot/theming.md: The example desktops | not Blood code (look files and Nix examples) | none |
| scoot/theming.md: Retired looks | scoot-look/look.blood replacement, migrate, retired_note; scootctl/looks/draft.blood Draft.retired | "a base is found, a retired one replaced, and a ring of them refused" |
| scoot/theming.md: Add-on looks | not Blood code (Nix modules, packaging) | none |
| scoot/theming.md: Where looks live | scoot-look/catalog.blood look_folders, discover, Catalog.scan | "looks are found in order, the first of a name winning, and each oddity is told"; look-parts.pl |
| scoot/theming.md: What one look sets | scoot-look/files.blood Look.files; render.blood; others.blood | "toolkits get the look's names, sizes and colors"; look.sh |
| scoot/theming.md: What stays a static file, and why | scoot-look/layer.blood Reader.own; scootctl/looks/shadowed.blood shadowed | "the user's own settings win, and their accent brings its hover"; "a setting of the person's hides the look's own" |
| scoot/theming.md: Dark mode, X11 and Flatpak | scootctl/looks/toolkit.blood; scoot-look/others.blood Look.gtk_settings, Look.fontconfig; the rest is Nix or by hand | "a setting somebody else made is never written over" (dark mode only) |
| scoot/theming.md: Stylix | not Blood code (Nix modules, packaging); scootctl/looks/declared.blood owners | none |
| scoot/theming.md: Make a look | scootctl/looks/new.blood new_look; publish.blood publish | "a new look is there whole or not at all, whenever the power goes" |
