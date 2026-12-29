# Is all of the Rust scoot in Blood?

It holds for main up to d82fd926c (#1429): the tables were taken from the Rust source of eb2856898 and the
pages of `site/` at 08f1caf65, and what changed after that is under "Rust's changes since". None of it was
taken from the notes beside this file. Four ways, each with its own weakness:

1. `bench/speed/parity.py` asks both programs, name by name: every command and help page, every key of every
   settings file with a wrong value, every Wayland global with its version, a list of keyboard requests on
   four sets of layouts. A key that is known may still do something else.
2. Every section of the 374 on the pages about the programs was read beside the Rust and the Blood
   code. The tables at the end say where each is and what would fail without it. That a test is named says
   that it exists, not that it covers the whole section; those lines were read, not run.
3. Every scene with pictures was played with both and compared pixel by pixel: `PICTURES.md`, which gives the
   reason for each that differs. What programs are told, where windows are, the words of a command and its exit code
   are compared by `bench/compositor/compositor-talk.py`, `bench/card/seat-talk.py`, `bench/card/vkms-session.py` and `bench/speed/last-lines.py`.
4. What differed is listed first. **All of it was found by reading**, unless a row says "seen live". No
   test would have caught any of them.

## Missing or otherwise

**A** is felt by the person at the screen or can stop a session, **B** by few or by programs, **C** hardly.
S is up to a hundred lines, M more. The places are under `crates/` and `blood/`.

### A

| # | What | Rust | Blood | Size |
|---|---|---|---|---|
| M7 | **Chosen**, by the owner: no input method on the password fields of the lock and the login. What is typed would pass through another program, and one that hangs would keep people out (KDE's bug 306932). Text is composed with layouts, dead keys and Compose. The lock and the login name a sole layout without Latin letters | `scoot/src/compositor/session_lock/tests/ime_popup.rs:61` | `scoot/ime.blood enter_inputs` | done |

### B

| # | What | Rust | Blood | Size |
|---|---|---|---|---|

### C

| # | What | Rust | Blood | Size |
|---|---|---|---|---|

A run on a real x86-64 machine with a screen: `GAPS.md`.

**Pages that are wrong for both**: a click opens the bar's looks popup only with a binding
(`modules.md`); `scootbar msg set` checks the length of a bare text only; `scootnotify` draws no links in the
accent color.

**Rust's own fault, not in Blood**: `scoot-dbus/src/atspi/bridge.rs`, `Serve::work`. A screen reader that
registers and asks in one turn is answered from the table of before.
`scoot --config` with a path that is not UTF-8 panics in `std::env::args`; Blood says so and ends with 2.
`scoot msg type` refuses `…` and `ẞ` on a German keyboard and `#` on a Russian one, though keys give them
(`bench/compositor/typing-signs.py`): it knows a sign by one of its two numbers and tries only one key for it.

**Open, after 0.10.0**: of panels on two monitors that both want the keyboard always, when a short-lived one goes, the keys go to
an idle one on the pointer's monitor and not back to the prompt that had them. One that says `none` and then `exclusive` again
counts as coming up, as in Rust (`scoot/layer.blood exclusive_layer`).

**Otherwise on purpose**: on a layout of another script (Russian, Greek) a key that is bound to nothing there
does what it does on the first Latin layout of the session, so the built-in bindings work. In Rust they are dead.
`scootbg`'s state file has its lines in the order the wallpapers were set, so the desktop is the same after a restart; Rust's has
them by kind and forgets which came later (RUST-BUGS.md, W8). Each reads the other's file.
What was said to a push module or the bell of `scootbar` outlives a full reload, by the module's name; a name that is gone or
is of another kind now begins anew. Rust's bar forgets all of it (RUST-BUGS.md, B19).
A wrong line in `bar.toml` or `launch.toml` does not take the bar or the launcher away: they start with the built-in settings,
or without the `font` that cannot be used, and say the file, the line and why on stderr and once on screen (a toast under the bar;
in the launcher's empty field). `scootbar msg reload` takes the mended file, and refuses a broken one as before; `--check` still ends with 1,
as does a named file that cannot be read. Rust's end with 1 and show nothing (RUST-BUGS.md, B20 and L11). `bench/hostile/wrong-start.py`.
A list where `config.toml` has a table (`scroll = [60]`, `autostart = []`) costs that table alone and is noted; Rust fills the settings from it
by their order in its source, or does not use the file at all.
`bench/hostile/wrong-settings.py` gives every setting of the four files 28 wrong values each, in both programs: 16,652 in all, and in none
does Blood use less of the file or say less than Rust, but for such lists.
`launch.toml` has to be a file, as `bar.toml` has in both: a pipe is refused, also as `--config <(…)`, which Rust's reads
(and waits for a FIFO for ever: RUST-BUGS.md, L13). `scoot look install` hands curl every address of a host, not the lowest alone (T18).
Refusals name the line wherever the key stands in one place; Rust's do not for a wrong word or a number out of range.
`notify.toml`'s and `launch.toml`'s name the file too.
Where the scripts of `bench/` hold Blood against Rust, `bench/wanted.txt` has these differences line by line: any other is a fault, and so is none.
The lock says that a password didn't work only when one was refused. After "The password could not be checked. Try
again." or a closed account's words, Rust's says so too once a letter was typed and erased (RUST-BUGS.md, G9).
`scoot-look import-base16 --out DIR` without `--name` calls the look like its folder, as the site's example needs; Rust's
refuses unless the scheme's own name is the folder's (RUST-BUGS.md, T17).
Of a picture for two outputs `scootbg` makes each size in a process of its own, which reads the file anew: a file that breaks a
decoder ends that process alone, and its memory goes back with it. Restoring one picture on 2560x1440 and 1920x1080 costs both
processes together 100 to 590 ms of CPU, mostly under 260 (Rust 160 to 210) and 31 to 67 MB at most (Rust 39 to 43). It keeps the descriptor of each picture that is
shown, which the fade to the next one and the copies for the lock and the panels are made from; Rust's closes it.
The lock's clock follows a time zone that is changed while it is locked; Rust's stays in the one it began in (seen live, 3 of 3 each).
Whoever still waits when `scootbg` is told to end hears that nothing was changed, or, of a picture that is already on some of the outputs, that it was stopped before that was to be seen
everywhere; Rust's closes the connection without a word. This holds for the 16 connections that are kept; who still waits to be let in is cut off as with Rust's.
The bar listens to the pointer though no module of its answers it, and hears of it only while it is over the bar.
`scootlaunch looks` with more than one output names none in `--looks-msg state` until the compositor says where it is. Both programs
wait for that word; Blood's compositor gives it with the first picture (about 20 ms), Rust's before ("Told otherwise", below).
Wallpapers that are set in a burst are drawn three at a time, and each `set` is answered once its own, or a newer one, is on
the screen; Rust draws the first and the last, and answers those between with the last. In both the last one stays.
`pointer move` and `pointer click` beyond the screens go to the nearest edge, as a hand's motion and a program's virtual pointer do
in both. In Rust these two alone put the pointer out of sight, where a click meets nothing.
A second scoot on a control socket that is in use is refused; Rust's takes the socket away from the first, which
nobody can reach from then on (seen live with two `--headless`).

Monitors that go one after another each have their own windows again, whichever is back first; Rust's remembers only who
took them in last, so the first to go comes back empty. Of 2000 random worlds in which two of three or more monitors went and came
back in any order, 420 lost some, 2296 of 9235 windows in all; now none does. A second screen at the plug of one whose windows it had
taken in gets that one's, and its own wait for it. `output_restored` says so: `adopter` and `adopted_start` are who has the windows
now and where; Rust's are those of the removal, whatever happened since.
A window with the focus keeps it and is shown when its monitor is back, also one that got the focus or was made fullscreen
meanwhile; in Rust the monitor shows the workspace and the windows that were in front when it went. A window that was made fullscreen
or maximized meanwhile is the one shown in its column.

## Told otherwise, on purpose

`bench/compositor/twin-storm.py` plays random sessions to both compositors and compares, step by step, all that every program was
told, IPC's answers and the pictures. Where they differ, one of these is the reason (`twin_wanted.py` knows each by its name),
or a fault of Rust's in `RUST-BUGS.md`, "scoot", from S66 on. In each of these both ways are allowed.

| What | Rust | Blood |
|---|---|---|
| A window that shows nothing: before its first picture, or after it took it away | has the ring, the keyboard, the clipboard and the input method | has none of them until it shows something |
| The size, the states and who draws the frame, for a window that took its picture away | told at once | told when it asks to be shown again |
| A window that no output shows | hears of some new sizes | hears of them when it is seen |
| Menus of a window that hides, and of a panel whose output goes | stay, untold | are closed, and told so |
| A button that is down when its window goes | is handed on to what is there, or let go for the last menu | is handed to nobody |
| A floating window that is pulled closes, is tiled or goes out of sight, or another button goes down, and then the button goes up over a window | that window hears a release without a press | nobody hears it |
| A second button that goes down beside a menu, while the first is down | closes the menu, and goes to what is there | closes the menu, and nobody hears of it |
| The place on a window while a button is down there | counted from where the window is now | from where it was pressed, also when the window slides |
| A pressed column that slides away for the press, while its program has a menu up | loses the pointer when anything moves next, though the button is down | keeps it until a hand moves it |
| What comes into sight for the instant between a new window and the word that it is a dialog | hears nothing | is told to draw on, if a picture was made just then |
| A floating window that is moved or sized over the socket while the pointer pulls it | is back where the pull has it as soon as anything is arranged anew | is back there with the pointer's next motion |
| The press a program may answer with a drag | any of the last ten seconds | the one that is held |
| The key or button a program may answer with a menu | any of the last ten seconds | any of the last eight it was sent |
| A second menu that grabs, beside another | ends the program, as the protocol has it | is taken |
| Behind the lock | windows hear which outputs they are on | nobody does, until it is open |
| The lock and the login, when the locker died | the screen is red | it says too how to get out of it |
| A picture that was waiting when its surface went, or another took its place | is given back late or never | at once |
| Which output a part or a menu is on | each is looked at alone | that of its window |
| Panels under a fullscreen window, windows scrolled away, parts that show nothing, also a panel before its first picture | are on the output | are on none |
| When to draw next, for what is not shown | is answered | when it is seen again |
| The pointer, when its output is scaled anew | jumps | stays on the same pixel |
| The only screen goes and another comes at another plug | the output keeps the old plug's name | it has the new plug's name for `scoot msg outputs`, programs that start from then on, and the config once it is read again; programs that run keep the old one |
| A screen that does not say which it is, where one was before | is another one, if that one did say it: the windows stay away | is that one, until it says otherwise |
| Who draws the frame, changed late | shows with the window's next commit | at once |
| What a reload changed | in the order of its source | in that of the table of settings |
| A program or the locker started while a file is held whose close never ends | waits for it, and all stand still | starts, but as in Rust where `scoot` may have fewer than 256 files, or fewer than 128 without asking for more, or the kernel gives a child no table of its own (before Linux 5.9, or a sandbox that refuses `close_range`) |

On a Mac, where scoot is its client alone: Rust's needs macOS 14, Blood's 15; and `look watch`, which looks at the files again and again
in both, ends in Rust's after a day in which nothing was saved, in Blood's never. Rust's also tells of a file that is only half written, Blood's waits for the rest.
Of a look with two files whose names differ only in case, which are one name on most Macs' disks, Rust's installs one and says nothing; Blood's refuses
the look and names both.

## Asked of both programs

`bench/speed/parity.py RUST_TREE RUST_PROGRAMS BLOOD_PROGRAMS`, with `-v` for the proof found for each name.

| What | Asked | Otherwise |
|---|---|---|
| Commands, help pages, wrong flags, with their exit codes | 468 | 1: `scootlock` with no compositor also names the socket it tried |
| Settings of `bar.toml` | 431 | 0 |
| Settings of `notify.toml` | 53 | 0 |
| Settings of `launch.toml` | 7 | 0 |
| Settings of `config.toml` | 97 | 1: Rust reads `scroll = [60]` by position, Blood notes it and leaves `scroll` as usual |
| Settings of `look.toml` | 111 | 0 |
| Wayland globals and their versions | 40 | 0 |
| The same with `virtual_input` and `client_gestures` | 43 | 0 |
| `type`, `key` and `keyboard` on us, de, us with de and us with ru | 88 | 0 |

By name only, in the source: 29 IPC requests, 36 actions, 10 events, 31 answers, 40 environment
variables, 43 D-Bus and app names. All are there.

## Rust's changes since

Every commit of main from eb2856898 up to d82fd926c (#1429) was held against Blood by a test or by a run of
both programs, but for #1420 and #1422, which only change how Rust's own tests start children. The tables below are still those of eb2856898: none of these commits adds
an option or a word.

| Change | In Blood | Proof |
|---|---|---|
| #1421 the feed finds a bar that starts again | the same fault, fixed | `scootnotify/feed_tests.blood` |
| #1423 locks are undone before they are closed | not undone either, fixed. Never seen to do harm: in 50,000 starts of a program no lock outlived its close | with a copy of the lock's file held open: `scootctl/looks/hold_tests.blood`, `scootkit/claim_tests.blood` |
| #1424 the bar's socket through a swap and a folder made anew | the same fault, fixed. Then also through a link to the socket, and one call instead of five while the folder is busy | `bench/notify/notify-swap.py`; `scootnotify/feed_tests.blood` "a bar in the place of another has tries of its own" |
| #1425 the state lock through the whole end of a timed preview | the same fault, fixed. A trial whose end could not be started also took away the mark of a newer one | `scootctl/looks/swap_tests.blood`; `bench/look/look-hold.py` |
| #1426 the same as #1423 for the Wayland socket | not undone either, fixed. Two could also hold one name if its owner left in between; Rust has that check | `scoot/name_tests.blood` |
| #1427 test: a window at rest stays asleep when the clock is set | no such fault; the check was missing | `bench/speed/idle.py` |
| #1428 test: where a timed preview looks at its mark | the check was missing | `scootctl/looks/swap_tests.blood` "a trial that begins while an older one waits to end stays on", "a trial whose end cannot be started takes only its own mark away" |
| #1429 test: an X window before its first buffer | no such fault; the check was missing | `scoot/xwindow_tests.blood` "an X window with a surface and nothing drawn on it is neither seen nor clicked" |
| #1430, still open (fbf154c13), the apps' half: what comes to a pointer at rest is not pointed at | came with `enter` before, as in Rust; now from the first motion on. Cards that a hand is on keep the height and the pixel under it when others go, so their time does not run on; a press lands with or without a motion | `scootnotify/hover_tests.blood`, both edges, list and deck, with motion and without; `scootui/seat_tests.blood`; `scootbar/tip_tests.blood`, `pointer_tests.blood`; `scoot-greet/controls_tests.blood`; `bench/compositor/at-rest.py` plays bar, cards and launcher |

Found on the way, seen live: `scootctl look` took a link for no file at all. NixOS puts links in the config
folders, so there the declared look, its claims and the wiring went unseen. Fixed:
`scootctl/looks/links_tests.blood`.

## The compositor

| Page: section | Where in Blood | Proof |
|---|---|---|
| appearance: Appearance (intro and table) | scoot/settings_table.blood (rows), look.blood Look.fit, wash.blood World.wear, trim.blood, scoot-cursor | options_tests "settings are read, and brought into range with a note"; settings_tests "the printed file is the defaults, and with every line of it taken up still is"; trim_tests "only the window in focus glows, and a fullscreen one has nothing around it"; trim_tests "a window without focus has a frame of its own width, or else the same"; idle_tests "the pointer hides on a window that covers the output" |
| appearance: Smooth corners | scoot/corner.blood Mask, Round | corner_tests "the masks are the Rust compositor's, pixel by pixel"; corner_tests "a shape too small for its corners has rounder ones, and one with none is whole"; bench/compositor/corner-curves.sh; bench/compositor/compositor-compare.sh |
| appearance: Client frames outside the window | scoot/trim.blood, decide in look.blood | trim_tests "a window that draws its own frame casts a shadow only where its corners are cut"; trim_tests "who draws the frame is the client's choice when the settings say so" |
| appearance: The look layer | scoot/worn.blood sheet, lay_under; dress.blood first_look, reload_look | worn_tests "what the user sets wins over the look, and is named"; worn_tests "a layer holds appearance and wallpaper, each key checked"; dress_tests "a look is under the config at a reload, and a broken one changes nothing"; bench/compositor/compositor-looks.py |
| appearance: The built-in cursors | scoot-cursor draw.blood, theme.blood; scoot/reload.blood take_pointer | draw_tests "the pictures are the Rust compositor's"; theme_tests "themes are looked for where other programs do"; theme_tests "a theme's own names, its parents, and Mocu for the rest"; bench/compositor/cursor-shapes.sh |
| backends: The three backends | scoot/main.blood run, window; args.blood; tty.blood; nested.blood | server_tests "scoot in scoot: pixels go out, keys and the pointer come in, and it can end"; args_tests "every option finds its place, and what follows -- is the command"; bench/compositor/nested-compare.sh; bench/card/seat.py. Log line `scoot is up`: bench/compositor/log-lines.py |
| backends: Recording a headless session | scoot/record/run.blood, camera.blood, slots.blood | record_tests "a session, picture by picture, and each of its ends"; record_tests "a stop lets a picture end within its time and no longer"; record_tests "each buffer is asked for what it lacks, and what is new is told"; bench/compositor/record.pl (many small changes); record_tests "without what it needs it says what is missing"; bench/compositor/record.pl |
| backends: Gestures in a nested session | scoot/nested_fingers.blood, nested.blood | nested_fingers.blood "a gesture has a beginning, and an end even when the host forgets it"; bench/compositor/nested-host.py |
| backends: Private look state | scoot/dress.blood settle_state, copy_state, leave_state | dress_tests "a session's own state is a copy that goes with it" |
| backends: Which renderer draws the frames | scoot/renderer.blood resolve, choose, judge; main.blood asked, gpu, chosen; route.blood | renderer_tests "the flag beats the variable, and a bad variable stops nobody"; renderer_tests "without being asked, only a real GPU behind a real screen draws"; route_tests "whatever a screen refuses, there is another way, down to memory"; trial_tests "how it ends says what is missing", "a program that never answers is given up in its time"; bench/card/gpu-absent.py: libraries that are missing or never answer, live |
| backends: Files that the graphics driver reads for itself | not Blood code: Mesa looks for `~/.drirc` and its shader cache in the home by itself, as under Rust. With `--tty` and a GPU a home whose disk does not answer can hold the start there; `--renderer cpu` does without | none |
| backends: Which DRM device `--tty` drives | scoot/tty.blood cards, Tty.open | bench/card/seat.py (nobody_there: no screen ends the start). args_tests "every option finds its place, and what follows -- is the command" and renderer_tests (an empty `gpu`); bench/card/vkms-steer.py: the warning about a rejected card, live; the warning about a rejected card and what is said when none is left: refusal_tests, bench/card/seat.py (nobody_there, seat_taken, seat_taken_named) |
| backends: HDR readiness in the `--tty` startup log | scoot/drm_deep.blood | drm_deep_tests "what keeps deep colors off is said, piece by piece"; bench/card/vkms-steer.py: the line is there |
| backends: Hotplug, VT switching, captures | scoot/tty.blood Tty.next, arrange, give_up; connectors.blood replan; stage.blood match_screens, leaves; seatd.blood; report.blood outputs | connectors_tests "whatever is plugged and pulled, each screen has one head and there is always a head"; monitor_tests "a terminal is asked for only when that can work"; bench/card/seat.py (plugs, pulled_out, away_and_back, race_lost, seat_gone, other_screen). report_tests "answers are whole whatever windows are called" (`live`); bench/card/seat.py seat_gone (it ends with 1); against Rust, told clients, places and pictures: bench/compositor/compositor-talk.py and bench/card/seat-talk.py `plug_*`, bench/card/vkms-session.py on the kernel's card, by CPU and GPU; on a machine with the real logind, another terminal and back by keys, with Rust and with Blood: `nix/vt-switch-vm-test.nix` (GitHub run 51894326577, 2026-12-26) |
| backends: Captures and the pointer | scoot/capture.blood | capture_tests "pictures come out as the frame is, with and without the pointer"; capture_tests "with the pointer on it, the pointer is news too"; capture_tests "of a buffer that says where it is behind, only that and the news are written" |
| configure: The config file | scoot/reload.blood config_path, first_options; settings_text.blood; front.blood place_default | settings_tests "the printed file is the defaults, and with every line of it taken up still is"; options_tests "an empty file is the defaults"; bench/compositor/scoot-texts.sh |
| configure: Failure semantics | scoot/reload.blood read_options, first_options; options.blood parse_over | options_tests "what is wrong refuses the file and says where"; options_tests "no damage to a file does more than refuse it"; reload_tests "a word that nobody knows leaves the setting as it was"; bench/compositor/compositor-config.pl |
| configure: Reloading the config | scoot/reload.blood take_options, Report | reload_tests "a reload changes what is on the screen, and a bad file nothing"; settings_tests "every key is read, and a reload names it and no other"; signal_tests "a hangup reads the settings again, and a broken file keeps the old ones"; bench/compositor/compositor-config.pl; bench/speed/hangup.sh |
| configure: Autostart | scoot/reload.blood take_autostart, begin | reload_tests "only commands that are new to the file are run" |
| configure: Lock | scoot/locker.blood, lock.blood, guard.blood, idle.blood | lock_tests "the session locks itself once nobody was there for long enough"; locker_tests "behind a lock only what may be done is done"; lock_tests "a locker that dies leaves the session shut, red, and to the next"; bench/lock/lock-auto.sh |
| configure: Lock, before sleep (only here: Rust leaves it to swayidle, and sleeps unlocked when that is late) | scoot/sleep.blood, logind.blood, locker.blood; locktrial.blood (the locker is tried first, and nothing is locked with one that fails; one that fails after something changed during its trial is tried once more first; while it is being tried the machine is held too: for the trial's end, or at 40 % of logind's limit the locker is started without knowing, and the session is shut if that fails; one that only lacks a font is used, and the user hears of it). It sleeps once every screen has shown the lock; a screen that has not said so by 90 % of logind's limit is not waited for: the session is locked then, but that screen may still show what it showed | sleep_tests "in any order, the machine sleeps only when nothing is to be seen or its time is nearly up, and is never kept up", "a locker that is still being tried holds the machine, and is started when there is no more time to wait"; logind_tests "a machine that is to sleep while the locker is being tried waits for that"; alone_tests "a locker is tried before it is relied on, and again when it or the settings change"; bench/compositor/sleep.py; on a machine with the real logind, all but the sleep itself: `nix/blood-vm-test.nix` (GitHub run 51894326577, 2026-12-26) |
| scootlock/index.md: If scootlock crashes, on scoot (more than Rust, whose screen stays plain red until somebody starts a locker from another terminal) | scoot/relock.blood, alone.blood, plight.blood, letters.blood | relock_tests "whatever failed before, a locker that works gets the session, and nothing else opens it"; alone_tests "without a locker the screen says why, and one is started until one is there"; bench/compositor/sleep.py |
| scootlock/index.md: Options, `--check` (only here) | scootlock/checks.blood | "what would keep the locker from working is found without a lock"; "a lock that has no font is ready, and warns of it apart" |
| configure: Screens off | scoot/power.blood, locker.blood | locker_tests "the last light goes out once the session is locked, or its locker is gone"; bench/lock/lock-auto.sh |
| configure: Animation | scoot/motion.blood | motion_tests "the curves give the Rust compositor's positions"; motion_tests "a new window fades in once, and none without being new"; options_tests "motion is off until it is asked for, and as asked"; bench/compositor/motion-curves.sh |
| configure: Accessibility | scoot/reload.blood take_options (accessibility, published as an event) | settings_tests "every key is read, and a reload names it and no other" (the key); bench/speed/last-lines.py accessibility (the event) |
| configure: Toasts | scoot/toast.blood; reload.blood announce | toast_tests "words become one line of a glance's length"; toast_tests "a source can be turned off, and a bar without a length has no value"; options_tests "each source of toasts has its own switch" |
| configure: Scroll | scoot/steps.blood; hands.blood bound_scroll | steps_tests "clicks and small turns come to the same number of steps"; steps_tests "a pause, a turn back or another device starts over" |
| configure: Gestures | scoot/gesture.blood, touchpad.blood | gesture_tests "the columns go against the fingers, faster or not at all if the config says so"; gesture_tests "a flick goes on to the next column, unless the fingers rested"; tablet_tests "gestures are offered only when the config says so"; bench/card/seat-talk.py |
| configure: Example config.toml | scoot/settings_text.blood default_file | settings_tests "the printed file is the defaults, and with every line of it taken up still is"; bench/compositor/scoot-texts.sh |
| index: How scrolling columns work | scoot-core layout.blood, world.blood | replay_tests "every recorded script leaves the state the Rust crate left"; scoot-core/world_tests "windows open to the right, take the focus and scroll into view"; layout_tests "scrolling moves the least needed, and never past the strip" |
| index: Launch it three ways | scoot/args.blood; main.blood run | args_tests "every option finds its place, and what follows -- is the command"; args_tests "the words for a mistake are Rust's"; bench/compositor/scoot-texts.sh |
| index: Starting a session | scoot/reload.blood begin (autostart first, then `--`); session.blood. The launcher is the shell script resources/scoot-session, shared, not Blood | session.blood "what the login said stays"; bench/compositor/session-live.sh |
| index: More than one output | scoot/outputs.blood; main.blood run (--outputs) | outputs_tests "outputs lie where the user wants them, the others to the right"; bench/card/gpu-outputs.py |
| keybindings: Cheat sheet | scoot/bind.blood BUILT_IN | bench/compositor/compositor-words.pl with compositor-keys.txt; bind_tests "every action can be written, read back and is the same" |
| keybindings: Move around | scoot/bind.blood BUILT_IN; scoot-core | replay_tests "every recorded script leaves the state the Rust crate left"; hands_tests "a binding that may repeat does so until its key is let go" |
| keybindings: Switch windows | scoot/switcher.blood Cycle; hands.blood turn_cycle, commit | switcher_tests "letting go of the keys that opened it ends it, and only that"; hands_tests "the switcher takes its keys while it is open, and gives all others back" |
| keybindings: Move windows | scoot-core | replay_tests "every recorded script leaves the state the Rust crate left"; scoot-core/world_tests "a window joins the column beside it, and leaves it again" |
| keybindings: Shape windows | scoot-core | replay_tests "every recorded script leaves the state the Rust crate left"; invariants_tests "leaving fullscreen or maximized puts every window back where it was" |
| keybindings: Launch and leave | scoot/obey.blood; hands.blood guide | bench/compositor/compositor-words.pl with compositor-keys.txt (the bindings); bench/speed/last-lines.py keymap (what the terminal is started with) |
| keybindings: Looks | scoot/change.blood; dress.blood | change_tests "what the program says decides what follows"; change_tests "a look for a while comes back"; bench/compositor/compositor-looks.py |
| keybindings: Show the keymap | scoot/bind.blood Table.list; hands.blood guide; scootctl text | scootctl/text_tests "binds are grouped, sorted and lined up"; bench/compositor/compositor-words.pl; bind_tests "on a screen the keys to other terminals are listed, and nobody's to take" |
| keybindings: Change one binding | scoot/bind.blood Table.apply | bind_tests "the config's bindings go over the built-in ones"; bench/compositor/compositor-config.pl |
| keybindings: The bind grammar | scoot/bind.blood; keys.blood | bind_tests "two names for one key bind nothing, and say so"; bind_tests "flags count only where they mean something"; keys_tests "chords are read as people write them" |
| keybindings: Scroll binds | scoot/hands.blood scroll_bind, step_bind, spin; claim.blood; steps.blood | hands_tests "a wheel does what is bound to it, and rolls the client else"; steps_tests "a pause, a turn back or another device starts over"; claim_tests "a scroll of the fingers is all scoot's or all the client's"; hands_tests "a scroll of the fingers is taken whole or left whole, whatever the keys do" |
| keybindings: Touchpad gestures | scoot/gesture.blood, touchpad.blood | gesture_tests "nothing moves before it is known where to, and then all that was swiped counts"; gesture_tests "up and down take a hundred pixels"; swipe_tests "columns let go of go on from where the fingers left them to where they come to rest" |
| keybindings: Global shortcuts | scoot/shortcut.blood; reload.blood grab_of | shortcut_tests "whatever is registered, bound and left, a key sets off the one that took it last"; shortcut_tests "no one can fill the book"; reload_tests "a shortcut has the key the file gives it, and loses to a binding" |
| keybindings: Portal backend | scoot-portal (outside this group) | bench/speed/portal.sh |
| layout: Layout (fields) | scoot-core layout.blood; scoot/options.blood | layout_tests "an unusable config is repaired, a usable one kept"; layout_tests "columns whose shares add up to one fill the output" |
| layout: One gap | scoot/report.blood outputs (gap); scoot-core | bench/compositor/compositor-words.pl; layout_tests "columns whose shares add up to one fill the output" |
| outputs: Outputs (intro and table) | scoot/screens.blood take_outputs, scale_of, modes_of; outputs.blood set_scale | screens_tests "the config places outputs, scales them and gives them a size"; reload_tests "a scale from the socket lasts until the file is read again"; monitor_tests "the size asked for, else the preferred one, else the first" |
| outputs: Moving across outputs | scoot-core world.blood | scoot-core/world_tests "going right walks the outputs by corner, left first and then top, and round again"; model_tests "a monitor unplugged and put back, whatever its windows did meanwhile" |
| outputs: Arranging monitors | scoot/outputs.blood pack, restore; drm.blood panel_in | outputs_tests "outputs lie where the user wants them, the others to the right"; outputs_tests "an output that goes gives its windows to the next, and has them again when it is back", "another screen at the same plug gets nothing of the one before, which has it again when it is back", "a screen that does not say yet which it is gets the windows of the last one there, and another gives them back", "a screen exchanged unseen keeps what is on it, is another one from then on, and gets what it had", "screens that go at the same moment each have their windows again, in whatever order they are back", "screens that go one after another each have their windows again, in whatever order they are back", "the only two screens go one after the other, and each has its windows again whichever is back first"; scoot-core/model_tests "two monitors unplugged one after the other and put back in any order, whatever their windows did meanwhile"; panel_tests (what an EDID says); bench/card/seat.py other_screen |
| remote-desktop: whole page (no sections) | scoot/remote.blood, far.blood, grip.blood | remote_tests "a binding pressed from afar is done once and never goes on"; remote_tests "a lock is not shut on a key, and none gets behind it"; far_tests "nobody finds them where they are not offered"; far_tests "behind a lock nothing is done but to take a keymap and to leave"; bench/compositor/far-tools.sh |
| troubleshooting: No picture | scoot/tty.blood Tty.open; seatd.blood; report.blood outputs | bench/card/seat.py (nobody_there, seat_taken); refusal_tests "a seat that gives nothing is blamed itself, and no other card is advised" |
| troubleshooting: Keys | scoot/bind.blood; hands.blood | bind_tests "two names for one key bind nothing, and say so"; hands_tests "a client sees neither end of a bound key, and both ends of any other" |
| troubleshooting: Config | scoot/reload.blood | reload_tests "a reload changes what is on the screen, and a bad file nothing"; bench/compositor/compositor-config.pl |
| troubleshooting: Windows and outputs | scoot/rules.blood; outputs.blood; remote.blood | rules_tests "later rules win, each for what it says"; outputs_tests "an output that goes gives its windows to the next, and has them again when it is back" |
| windows: Windows (intro, floating) | scoot/haul.blood; scoot-core | haul_tests "with the modifier held any place of a floating window moves it"; scoot-core/world_tests "a dialog floats over the middle of its parent and gives the focus back" |
| windows: Window switcher | scoot/switcher.blood; hands.blood turn_cycle, commit, let_go; remote.blood released; locker.blood | switcher_tests "whatever is opened, stepped and closed, the choice is a window that is there"; remote_tests "the switcher is chosen from by who may, and by nobody who is gone". server.blood "the switcher takes its keys while it is open, and gives all others back" (closing without a switch) |
| windows: Configure the switcher | scoot/switcher.blood Artist; hands.blood call_artist | switcher_tests "a program that cannot stay up is not started for ever"; the warning: bench/compositor/log-lines.py |
| windows: Window rules | scoot/rules.blood | rules_tests "a pattern matches what the obvious way says"; rules_tests "later rules win, each for what it says" |
| xwayland: whole page | scoot/xserver.blood, xlife.blood, xwindow.blood, xscale.blood; scoot-xwm wm.blood, pick.blood, dnd.blood | xserver_tests "without the program there is no display, and with it one that costs two sockets"; xlife_tests "one that lasted is started again however often it dies"; xwindow_tests "a scale that changes keeps every X window as large as it was"; pick_tests "a copy out of X is whole, however it is sent"; bench/compositor/xwayland-compare.sh; bench/compositor/xwayland-faults.sh. The searched PATH in the message: bench/compositor/log-lines.py |

## Protocols, `scoot msg` and agents

| Page: section | Where in Blood | Proof |
|---|---|---|
| protocols: What is implemented | scoot/globals.blood; scoot/request.blood | scoot/protocol_tests.blood "every request is read when it is right, and only then"; bench/compositor/compositor-talk.py |
| protocols: Per-client limits on what scoot keeps | scoot/state.blood (MAX_* constants, World.fail); scoot/dmabuf.blood; scoot/server.blood (Server.open: most_pools) | scoot/world_tests.blood "a client has only so many keyboards, and the house is full at some time"; scoot/world_tests.blood "a thousand surfaces are fine, four thousand and more are not"; scoot/dmabuf_tests.blood "no client can hoard descriptors"; scoot/server_tests.blood "a client that wants every pool there is leaves some for others"; scoot/server_tests.blood "impossible sizes, stray descriptors and pipes end only their client"; bench/compositor/compositor_desk_scenes.py scene `stray_descriptors` ; scoot/limits_tests.blood "a client has eight lists of all kinds, and hears that the ninth is over"; scenes `nesting`, `many_lists` |
| protocols: Tiled windows | scoot/window.blood (to_tell); scoot-core | scoot-core/world_tests.blood "windows open to the right, take the focus and scroll into view"; scoot-core/world_tests.blood "a window that will not shrink widens its column, once"; bench/compositor/compositor-compare.sh |
| protocols: Floating windows | scoot/haul.blood; scoot-core | scoot/haul_tests.blood "a client moves its window by its own press and by nobody else's"; scoot-core/world_tests.blood "a dialog floats over the middle of its parent and gives the focus back"; bench/compositor/compositor_motion_scenes.py scene `hauling` |
| protocols: Fullscreen | scoot/window.blood (World.cover, window_commit); scoot-core/events.blood (set_cover) | scoot-core/invariants_tests.blood "leaving fullscreen or maximized puts every window back where it was"; scoot/world_tests.blood "a fullscreen window covers the bar, which loses the keyboard" ; scoot/world_tests.blood "a window that covered the output and unmaps comes back as a column"; bench/compositor/compositor_desk_scenes.py scene `fullscreen_unmapped` |
| protocols: Maximized | scoot/window.blood (World.cover); scoot-core/events.blood (set_cover) | scoot-core/invariants_tests.blood "leaving fullscreen or maximized puts every window back where it was" |
| protocols: XWayland (opt-in) | scoot/xserver.blood; scoot/xlife.blood; scoot-xwm/wm.blood; scoot/xscale.blood. As in Rust a picture of a GPU counts as two descriptors where scoot draws with one, so the X server ends when all X programs together have some 2016 | scoot/xserver_tests.blood "without the program there is no display, and with it one that costs two sockets"; scoot/xlife_tests.blood "whatever happens to the X server, there is one at most and none is waited for without end"; bench/compositor/xwayland-compare.sh |
| protocols: X windows in the layout | scoot/xwindow.blood; scoot-xwm/wm.blood | scoot/xwindow_tests.blood "a floating X window may resize itself, a tiled one is told what it has"; scoot/xwindow_tests.blood "a scale that changes keeps every X window as large as it was"; bench/compositor/xwayland-scenes.sh |
| protocols: Focus: X windows ask, scoot decides | scoot/xwindow.blood; scoot/token.blood | scoot/xwindow_tests.blood "an X window takes the focus only of nothing, of its own program, or for a token"; scoot/xwindow_tests.blood "a stranger's wish to come to the front is not heard, and nobody's is under the lock" |
| protocols: Clipboard, drag-and-drop and input methods | scoot/xpick.blood; scoot-xwm/pick.blood; scoot-xwm/dnd.blood | scoot/xwindow_tests.blood "a copy goes from X to a Wayland client, and back"; scoot/xwindow_tests.blood "what an X client drags is offered to a Wayland window, and only with the button down on its own"; bench/compositor/xwayland-picks.sh |
| protocols: Layer shell (bars, wallpapers, launchers) | scoot/layer.blood | scoot/world_tests.blood "a bar keeps its room from windows, and gives it back"; scoot/world_tests.blood "layer surfaces go where they are anchored" |
| protocols: More than one output | scoot/layer.blood; scoot/outputs.blood | scoot/outputs_tests.blood "a bar is closed with its output, a capture of it ends, and others do not notice"; bench/compositor/compositor_scenes.py scene `outputs_layers` |
| protocols: Keyboard focus | scoot/seat.blood (keyboard_owner, click); scoot/act.blood (World.act) | scoot/world_tests.blood "a launcher takes the keyboard, a bar only when clicked"; scoot/outrank_tests.blood "a press beside the launcher asks it to close, one on it does not"; bench/compositor/compositor_desk_scenes.py scene `panel_outside`; scoot/hands_tests.blood "only a program's action takes the keyboard from a panel that was clicked" |
| protocols: Popup menus (`xdg_popup`) | scoot/popup.blood (World.popup_request, World.dismiss_menus) | scoot/world_tests.blood "popups flip, slide and shrink as far as they are allowed"; scoot/world_tests.blood "a menu that answers a click has the keyboard until a click elsewhere"; scoot/world_tests.blood "a menu nobody asked for, or over another's, is over at once"; scoot/world_tests.blood "a menu goes when its window does, and can be moved" ; scoot/outrank_tests.blood "a menu goes when a panel takes the keyboard, and none opens under it", "a panel's own menu has the keyboard before it, and the panel after", "an input method that takes the keys closes a menu, and none opens"; bench/compositor/compositor_desk_scenes.py scenes `panel_and_menu`, `menu_and_method` ; scoot/refit_tests.blood "a reactive popup is told its new place, once, and any other keeps its own"; scene `reactive_popups` ; scoot/limits_tests.blood "popups are taken away from the top, and a wrong order is an error"; scene `out_of_order` |
| protocols: Subsurfaces (`wl_subsurface`) | scoot/surface.blood (get_subsurface) | scoot/world_tests.blood "a synchronized subsurface waits for its parent, a free one does not"; scoot/limits_tests.blood "subsurfaces nest 64 deep, and no deeper" |
| protocols: Workspaces (`ext-workspace-v1`) | scoot/lists.blood (World.open_board, tell_board) | scoot/world_tests.blood "a bar changes the workspace when it commits, and sees it change"; bench/compositor/compositor_scenes.py scene `hotplug` |
| protocols: Window lists (two protocols) | scoot/lists.blood (World.open_watch, tell_watch) | scoot/world_tests.blood "a dock sees titles, and can focus, cover and close windows" |
| protocols: `ext-foreign-toplevel-list-v1` | scoot/lists.blood | scoot/world_tests.blood "a title is text and has an end"; bench/compositor/compositor_scenes.py scene `outputs` |
| protocols: `wlr-foreign-toplevel-management-unstable-v1` | scoot/lists.blood | scoot/world_tests.blood "a dock sees titles, and can focus, cover and close windows" |
| protocols: Display information | scoot/heads.blood (World.open_chief) | scoot/wishes_tests.blood "who watches the outputs has a new number for each change, and one answer to a plan"; bench/compositor/compositor_motion_scenes.py scene `heads` |
| protocols: Screen capture | scoot/capture.blood | scoot/capture_tests.blood "a second picture waits until there is something new"; scoot/capture_tests.blood "a buffer that does not fit gets no picture"; scoot/capture_tests.blood "sessions and frames have an end"; bench/compositor/compositor_scenes.py scene `capture_many` ; scoot/capture_tests.blood "a picture bears the beat it was drawn for, or else the time"; scoot/pace_tests.blood "beats are whole sixtieths of each second, and no moment is without one"; `scoot record` of a moving screen: no hitches, as Rust (before, 23 in 6 s) |
| protocols: GPU-rendering clients | scoot/dmabuf.blood | scoot/dmabuf_tests.blood "a GPU's table: the two known to all first, then its own order"; scoot/dmabuf_tests.blood "without formats the protocol is not there"; bench/compositor/compositor_dmabuf_scenes.py scene `offers` |
| protocols: A client's buffer comes back once it shows another, also where nothing seen differs | scoot/feed.blood Feed.is_behind; scoot/stage.blood Server.tell_screens | scoot/feed_tests.blood "a client's image that is replaced leaves the screen, also where nothing seen differs"; scoot/feed_tests.blood "each of two screens is asked for itself"; scoot/screen_storm_tests.blood (each program repeats itself at the end); bench/card/vkms-screens.py scene `beyond`: a client with two buffers goes on, as with Rust (before, it stood still for good) |
| protocols: Per-surface feedback: the scanout tranche | scoot/steer.blood; scoot/lane.blood Lane.steer; scoot/dmabuf.blood World.send_feedback | steer_tests "a window that suits a screen is told so, once, and when it no longer does", "a plane is offered what it reads"; bench/card/vkms-steer.py: the same moments as Rust, live |
| protocols: Explicit sync | scoot/fences.blood; scoot/sync.blood; scoot/timeline.blood | scoot/fences_tests.blood "a client's timeline is waited for without a pause, and told when we are done"; scoot/sync_tests.blood "so many timelines, and so many commits that wait"; scoot/sync_tests.blood "points that do not go together end their client" |
| protocols: Screen locking | scoot/lock.blood; scoot/guard.blood; scoot/locker.blood | scoot/lock_tests.blood "a lock hides all, tells its owner once, and only its owner opens it"; scoot/lock_tests.blood "a locker that dies leaves the session shut, red, and to the next"; scoot/lock_tests.blood "the keyboard is where there is light" ; scoot/lock_tests.blood "lock surfaces follow their outputs, and one that goes is not waited for"; scoot/guard_tests.blood "a locker that has not drawn yet is waited for, a silent screen not for ever"; bench/compositor/compositor_desk_scenes.py scene `locker_slow` |
| protocols: Idle detection | scoot/idle.blood | scoot/idle_tests.blood "who waits hears once that nobody is there, and once that somebody is"; scoot/idle_tests.blood "a client that goes takes its inhibitors along" |
| protocols: Screen power | scoot/power.blood; scoot/outputs.blood (power_output) | scoot/outputs_tests.blood "a power control outlives its output, and does nothing"; scoot/locker_tests.blood "the last light goes out once the session is locked, or its locker is gone"; bench/compositor/compositor_scenes.py scene `power` |
| protocols: Clipboard and primary selection | scoot/clip.blood; scoot/drag.blood | scoot/clip_tests.blood "what one client copies the next one pastes"; scoot/clip_tests.blood "a clipboard manager sees and sets both selections from the back"; scoot/clip_tests.blood "something is dragged from one window and dropped on the other" |
| protocols: Night light | scoot/gamma.blood | scoot/wishes_tests.blood "a gamma table is measured by its output, and goes with who set it"; scoot/wishes_tests.blood "a gamma table is as long as it says, neither shorter nor longer"; bench/compositor/compositor_motion_scenes.py scene `gamma` |
| protocols: Cursor shapes | scoot/idle.blood; scoot/reload.blood (take_pointer) | scoot/idle_tests.blood "the pointer's shape is asked for by name"; bench/compositor/compositor_scenes.py scene `shapes` |
| protocols: Focus handoff | scoot/token.blood | scoot/wishes_tests.blood "a token of who was just used brings a window forward, for a while"; scoot/wishes_tests.blood "tokens do not pile up, and no two are alike"; bench/compositor/compositor_motion_scenes.py scene `activation` |
| protocols: Window icons | scoot/icon.blood; scoot/window.blood (window_commit) | scoot/world_tests.blood "a window has the icon it was given, from its next commit"; scoot/world_tests.blood "an icon is square, keeps its pictures, and does not change once given" |
| protocols: Input methods | scoot/ime.blood | scoot/ime_tests.blood "text goes from the input method to the text input that is on"; scoot/ime_tests.blood "a grab takes the keys, and each goes up where it went down"; scoot/ime_tests.blood "its popup lies under the line, or over it, and always on the output" (on the lock screen: refused on purpose) |
| protocols: Output scaling | scoot/outputs.blood (tell_scale, describe) | scoot/world_tests.blood "a fractional scale is told in 120ths, and rounded up for the rest"; scoot/world_tests.blood "a surface hears the scale when it is made and when the whole number changes"; scoot/reload_tests.blood "a scale from the socket lasts until the file is read again" |
| protocols: Single-pixel buffers | scoot/buffer.blood | scoot/wishes_tests.blood "one color comes to the same in every depth"; bench/compositor/compositor_motion_scenes.py scene `one_color` |
| protocols: The pointer follows what is on the screen (#1430). Under a host its enter alone is no motion here; Rust sends one | scoot/seat.blood (refocus_pointer, catch_up_pointer, World.rest_at); scoot/stack.blood (World.settle); scoot/tether.blood (stays_confined) | scoot/rest_tests.blood, all, of which "one order to the pointer says a hand was there: from elsewhere, to where it is, with a click" is what an agent does by `msg pointer move` or `msg click`, with the real bar in bench/compositor/at-rest.py; scoot/xwindow_tests.blood "a dialog or menu of X that comes to a resting pointer, or moves there, has the next press"; scoot/sync_tests.blood "a commit that was waited for takes the resting pointer along when it is there, not before"; bench/planted/rest.txt; bench/compositor/rest-cost.py |
| protocols: Pointer scrolling | scoot/wheel.blood (roll); scoot/steps.blood | scoot/world_tests.blood "a wheel's frame reaches each pointer in the words of its version"; scoot/steps_tests.blood "clicks and small turns come to the same number of steps" |
| protocols: Relative pointer and pointer constraints | scoot/tether.blood | scoot/wishes_tests.blood "a held pointer stands where it is and still says where the hand went"; scoot/wishes_tests.blood "a hold for once ends when the pointer goes, one for good comes back with it"; bench/compositor/compositor_motion_scenes.py scene `tethers` |
| protocols: Drawing tablets | scoot/tablet.blood | scoot/tablet_tests.blood "a pen comes, writes, is lifted and goes"; scoot/tablet_tests.blood "a pen that is on a window says how the pointer looks, with the right serial"; bench/card/seat-talk.py scene `pens` |
| protocols: Presentation-time feedback | scoot/present.blood | scoot/wishes_tests.blood "a frame that was seen is told of with its time, and by whom"; bench/compositor/compositor_motion_scenes.py scene `presentation` ; scoot/present_tests.blood "only the window whose buffer the display read hears of no copy" (`refresh` is the screen's own; Rust says 60 Hz on any) |
| protocols: Rendering hints | scoot/surface.blood; scoot/request.blood | bench/compositor/compositor_motion_scenes.py scene `partly`; bench/compositor/compositor_motion_scenes.py scene `content` |
| msg/actions: Actions | scoot/act.blood; scoot/obey.blood; scoot/translate.blood; scootctl/request.blood | scootctl/request_tests.blood "every request and action says what Rust says"; bench/compositor/compositor-compare.sh; bench/ctl/live.pl |
| msg/events: Events | scoot/desk.blood (Desk.tell, Desk.publish); scoot/report.blood | scoot/shortcut_tests.blood "whatever is registered, bound and left, a key sets off the one that took it last"; scoot/toast_tests.blood "a note says what its source did when it brings no words"; bench/ctl/live.pl ; scoot/layouts_tests.blood "a change of layout is told once, and to who asked for it" |
| msg/events: Protocol versions | scoot-ipc (PROTOCOL_VERSION); scoot/obey.blood (.Version) | bench/ctl/live.pl |
| msg/index: The socket | scootkit/control.blood; scoot/desk.blood (Desk.open) | scoot/server_tests.blood "the control socket answers, and refuses in words"; scoot-ipc/parts_tests.blood "the socket is the one named, or the usual one, and an empty name is none" |
| msg/index: Rules an agent needs | scoot/report.blood; scoot/obey.blood; scoot/seat.blood | scoot/report_tests.blood "answers are whole whatever windows are called"; scoot/locker_tests.blood "behind a lock only what may be done is done" |
| msg/requests: Requests | scoot/obey.blood; scoot/desk.blood (Desk.takes) | scootctl/request_tests.blood "every request and action says what Rust says"; scoot/server_tests.blood "who waits for a still screen is answered in order, and not too soon"; bench/ctl/live.pl  |
| msg/requests: `type` vs `key` | scoot/keys.blood (Keyboard.on, Keyboard.chord, Keyboard.typing); sheet.blood; chord.blood; compose.blood; obey.blood (Server.typed) | scoot/keys_tests.blood "chords are read as people write them"; scoot/sheet_tests.blood "every sign that a layout has arrives as itself"; "the layout in use is the one that counts"; scoot/layouts_tests.blood; bench/compositor/typing-signs.py |
| msg/requests: What the replies carry | scoot/report.blood; scoot-ipc/response.blood | scoot-ipc/codec_tests.blood "every message comes back as Rust writes it"; bench/compositor/compositor-compare.sh |
| msg/screenshots: Take one | scoot/obey.blood (.Screenshot) | scoot/png_tests.blood "any picture reads back as it was"; bench/compositor/compositor-compare.sh |
| msg/screenshots: Pre-LUT | scoot/obey.blood (.Screenshot): picture of the frame, before gamma | bench/card/seat.py, its scene with the gamma tables (a screenshot under a table is the picture that the card was given) |
| msg/screenshots: Retry rules | scoot/obey.blood (.Screenshot): answered at once, never refused for pace | bench/speed/last-lines.py captures: Rust refuses the second of two in one frame, Blood answers both, in order |
| msg/screenshots: The pointer in a screenshot | scoot/shoot.blood; scoot/obey.blood (.Screenshot) | scoot/capture_tests.blood "pictures come out as the frame is, with and without the pointer" (the test is of the shared painter for clients' captures) |
| msg/troubleshooting: What the socket refuses | scoot/desk.blood (Desk.open limits); scootkit/control.blood; scoot/obey.blood | scoot/server_tests.blood "the control socket answers, and refuses in words"; scoot/desk_tests.blood "64 callers that read nothing lose their places after ten seconds, and nobody else does"; bench/compositor/stalled.py (open again after 9 s, as Rust; before, never); scoot/desk_tests.blood "with few descriptors left a caller hears why it is turned away"; scoot/desk_turns_tests.blood and bench/hostile/run.sh, part `control` (who asks for much makes nobody wait); scoot/gauge_tests.blood "a client needs 128 to be left, a caller 16" |
| msg/troubleshooting: Resource bounds | scoot/state.blood; scoot/server.blood (Server.open) | scoot/world_tests.blood "wrong uses of memory have their errors"; scoot/dmabuf_tests.blood "a client has so many buffers, and fewer when others need room"; scoot/capture_tests.blood "sessions and frames have an end"; scoot/wishes_tests.blood "tokens do not pile up, and no two are alike" |
| agents/index: The loop | scoot/obey.blood; scoot/desk.blood (Desk.finish) | scoot/server_tests.blood "who waits for a still screen is answered in order, and not too soon"; bench/ctl/live.pl |
| agents/index: Launch apps without screenshots | scoot/obey.blood; scoot/report.blood (windows) | bench/compositor/compositor-compare.sh |
| agents/index: Wait for a notification | scoot/toast.blood; scoot/desk.blood (Desk.publish) | scoot/toast_tests.blood "a note says what its source did when it brings no words" (the words); bench/speed/last-lines.py waits (what is waited for, what passes by, the time over) |
| agents/index: Machine-readable docs | the site, not the compositor; `scootctl` help as JSON | scootctl/text_tests.blood "the help for programs is JSON" |

## The bar

| Page: section | Where in Blood | Proof |
|---|---|---|
| cli: Commands | cli.blood `read`, main.blood `main` | scootbar/cli_tests.blood "every word is taken or refused as the Rust bar does"; scootbar/cli_tests.blood "help is asked for in every way"; bench/bar/bar-words.pl |
| cli: `daemon` flags | flags.blood `read`, config_flags.blood `over` | scootbar/flags_tests.blood "every flag is the setting its row names"; scootbar/flags_tests.blood "without a file any list given is the whole bar, with one it is that list"; bench/bar/bar-flags.pl |
| cli: The config file | config_parse.blood `parse`, `tree`; config_modules.blood `Config.set` | scootbar/config_tests.blood "every key lands where it should"; scootbar/config_tests.blood "a bad file names its key"; bench/speed/parity.py |
| cli: `--check`: validate without running | reload.blood `check`, `beginning` | bench/bar/bar-words.pl (config, flags and exit status only; `bench/bar/wire-tap.py` bare (that the modules are started, and what they say)) |
| cli: `scootbar msg` | msg.blood `request`, `talk`; request.blood `read`; answers.blood `Bar.answer` | scootbar/msg.blood "the words become the protocol's line"; scootbar/request_tests.blood "each request is read for what it is"; bench/bar/bar-words.pl |
| cli: The agent interface | report.blood `Bar.query`, `Bar.write_layout`, `Bar.tell`; answers.blood `Bar.invoke`, `Bar.subscribe` | bench/bar/parity.sh; bench/bar/windows.sh; bench/bar/bus-modules.py; bench/bar/wire-tap.py told, dropped; scootkit/control.blood "where all are subscribed the oldest goes, and is told" |
| cli: Edge cases | bar.blood `run`, `connect`; surfaces.blood `Bar.size`; scootkit/control.blood, scootkit/claim.blood | scootkit/control.blood "a claimed socket answers, refuses a second daemon, and is gone after"; scootkit/claim_tests.blood "three programs in any order: never two, never one out of reach, nobody's socket taken"; bench/speed/ends.sh; bench/speed/last-lines.py margins. Only where margins leave exactly nothing Rust still draws one pixel and Blood none |
| cli: Exit status | main.blood `main`, `ended` | bench/bar/bar-words.pl; bench/speed/ends.sh; bench/bar/wire-tap.py bare ("no usable font (with a module placed)") |
| configure: The built-in default | default.blood `built_in` | scootbar/config_tests.blood "an empty file is the plain bar, not the built-in one"; scootbar/worn_tests.blood "the built-in bar is a file like any other" |
| configure: Layout | layout.blood `arrange`, `together`; letters.blood `Letters.cut`, `Letters.measure` | scootbar/layout_tests.blood "sections sit at the ends and in the middle"; scootbar/layout_tests.blood "a crowded bar cuts the right, never overlaps"; scootbar/layout_tests.blood "a left section past the middle pushes the center along" |
| configure: Fonts | letters.blood `open`; scootui/fonts.blood `open`, `choose`; reload.blood `open_font`, `Bar.adopt` | scootbar/reload_tests.blood "a font that was named is used or refused by name, and a pipe holds nobody up"; scootui/fonts_tests.blood "the one given, the look's file, its family, a usual one: and why not"; scootbar/reload_tests.blood "a bar of no modules opens no font, and any other says why it has none"; scootui/draw/still_tests.blood "a font written over in place goes on drawing its own letters, and says that the file is another"; bench/bar/wire-tap.py bare |
| configure: Font weight | scootui/fonts.blood `choose`, `family`; letters.blood `open` | scootui/fonts_tests.blood "a file's name says which face it is"; scootui/fonts_tests.blood "a family is taken whole from the first folder that has it" |
| configure: Fallback fonts and icons | scootui/fonts.blood `open`; letters.blood `open` | scootui/fonts_tests.blood "a font behind draws what the first lacks, and must load"; scootbar/reload_tests.blood "a font that was named is used or refused by name, and a pipe holds nobody up" |
| configure: Colors | style.blood `set_colors`, `color`, `Look.theme` | scootbar/config_tests.blood "every key lands where it should"; bench/bar/bar-flags.pl |
| configure: Popup and tooltip states | style.blood `Look.theme`; sheet_paint.blood `Dress.of`; fade.blood `Way.shown` | scootbar/look_config_tests.blood "shapes, shadows and colors of states land where they should"; scootbar/fade_tests.blood "states fade between two looks that have them, else they are there at once"; bench/bar/popups.py |
| configure: Look layer | worn.blood `start`, `again`, `relook`, `dressed`; reload.blood `Bar.reload_look`, `Bar.fade` | scootbar/worn_tests.blood "the user's setting stands, the look's fills what they left open"; scootbar/worn_tests.blood "over the built-in bar the look has the last word"; scootbar/reload_tests.blood "a look dresses what runs and starts nothing, with a module missing too"; scootbar/fade_tests.blood "a fade starts from what is seen, steps every frame and ends on time"; bench/bar/wear-bar.sh |
| configure: What it does on the compositor | wayland.blood `Bar.start`, `Bar.layer_event`; surfaces.blood `Bar.surface`, `Bar.draw`; screen.blood `Screen.scale120` | scootbar/screen_tests.blood "the scale is the finest the compositor named, within bounds"; scootbar/region_tests.blood "a bar that shows anything through hides nothing"; scootbar/screen_tests.blood "a bar that is closed is made again once, and after hiding afresh"; scootbar/lacks_tests.blood "only what somebody misses is noted"; bench/bar/wire-tap.py closed, lacks, fractions |
| configure: Layers and the zone | surfaces.blood `Bar.dress`; style.blood `Stand.set` | scootbar/config_tests.blood "every key lands where it should"; bench/bar/bar-flags.pl |
| configure: Outputs | outputs.blood `read`, `stand_on`, `places_on`, `Outputs.select`; screen.blood `Screen.settle` | scootbar/outputs_tests.blood "an output with a table stands as that says, others as the bar"; scootbar/outputs_tests.blood "any section of its own replaces all three"; scootbar/outputs_tests.blood "a bad output is refused by its key"; scootbar/screen_tests.blood "an output takes what its own table says, and only what could start"; bench/bar/looks.sh |
| configure: Hiding the bar | answers.blood `Bar.set_shown`; surfaces.blood `Bar.follow_wish` | bench/bar/parity.sh; bench/bar/popup_scenes.py (a popup closes); bench/bar/wire-tap.py burst |
| configure: Not built: auto-hide | not built, as the page says | none (nothing to prove) |
| configure: Margins | style.blood `margin`; outputs.blood `follow_gap`, `set_gap`; scootkit/control.blood `layout_gap` | scootbar/outputs_tests.blood "the layout gap reaches those that follow it"; scootkit/control.blood "the gap is the first output's"; bench/bar/bar-flags.pl |
| configure: Spacing | layout.blood `arrange`, `lines`; module.blood `Rooms.at` | scootbar/look_config_tests.blood "a mark stands between two modules of a section"; scootbar/layout_tests.blood "lines stand in the middle of the gaps that are marked"; bench/bar/looks.sh |
| configure: Shape, opacity and depth | chrome.blood `Shadow.of`, `Room.of`; region.blood `clicks`, `solid`; painter.blood `Painter.ground` | scootbar/chrome_tests.blood "the shadow falls away from the edge the bar is at"; scootbar/chrome_tests.blood "a surface grows to the windows by all of the shadow, elsewhere by the margin"; scootbar/region_tests.blood "the bar takes clicks where it is drawn and nowhere else"; bench/bar/looks.sh |
| configure: Effects over any look | style.blood `set_effects`, `behind`; worn.blood `dressed` | scootbar/look_config_tests.blood "shapes, shadows and colors of states land where they should"; bench/bar/wear-bar.sh |
| configure: Islands and module chrome | layout.blood `arrange`; chrome.blood `Dress.spacing` | bench/bar/looks.sh |
| configure: `shape`: one bar, a capsule per section, or one capsule | layout.blood `arrange`, `together`; region.blood `clicks` | scootbar/layout_tests.blood "each section is a capsule with room at its ends"; scootbar/layout_tests.blood "one island holds the sections in order, apart, in the middle"; scootbar/region_tests.blood "only the capsules take clicks"; bench/bar/looks.sh |
| configure: `chrome`: what each module sits on | chrome.blood `chip`, `chip_inset`, `Dress.line`; painter.blood `Painter.chip`, `Painter.paint_line` | scootbar/chrome_tests.blood "modules stand apart enough for what is between them"; scootbar/chrome_tests.blood "a chip is as tall as its text at least"; bench/bar/looks.sh |
| configure: Icons | config_icons.blood `Config.take_drawing`; drawings.blood `Drawings.add` | scootbar/config_icons_tests.blood "every module that has an icon takes any kind of it"; scootbar/config_icons_tests.blood "each module gets its own drawing"; bench/bar/icons.sh |
| configure: Path icons | scootkit/art.blood; drawings.blood `Drawings.draw` | scootkit/art.blood "bad path data says what is wrong"; scootbar/drawings_tests.blood "paths take the bar's color, pictures keep theirs"; bench/bar/icons.sh; scootkit/art.blood "a path has 1024 commands at most, repeated ones and ends counted" |
| configure: Image icons | png.blood `load`, `decode`; drawings.blood `Drawings.fitted` | scootbar/png_tests.blood "a picture is told by its size before it is unpacked"; scootbar/png_tests.blood "a missing file, a directory and an empty one say so"; scootbar/drawings_tests.blood "each size of each picture is fitted once, and not many are kept"; bench/bar/icons.sh |
| index: Enable it | Nix modules, not Blood code; config path in config_parse.blood `default_path` | none in blood/scootbar |
| index: When the bar exits | bar.blood `run`, `Bar.turn`; main.blood `ended` | bench/speed/ends.sh (signals); bench/speed/last-lines.py alone (the compositor goes away: 1, and one line why) |
| index: Drive it | msg.blood `run`; answers.blood `Bar.answer` | scootbar/msg.blood "the words become the protocol's line"; bench/bar/parity.sh |
| modules: Modules | module.blood `Module.of`; modules.blood `Modules.open`, `Modules.leave_out` | scootbar/module_tests.blood "every module has a name, a row and its actions to itself"; scootbar/reload_tests.blood "a look dresses what runs and starts nothing, with a module missing too" |
| modules: The clock | clock.blood `Clock.read`, `Clock.write`; modules.blood `Modules.tick` | scootbar/clock_tests.blood "every specifier"; scootbar/clock_tests.blood "a zone is asked about now, and the alarm is for the next minute"; scootbar/clock_tests.blood "a format is checked when it is read"; bench/bar/tick.sh; the clock set, a night with a later clock and another time zone, live: `nix/blood-vm-test.nix` (GitHub run 51894326577, 2026-12-26) |
| Asleep without a clock | modules.blood `Modules.tick`, `Modules.listen`; scootkit/door.blood `Door.expect`. As in Rust: a timer only while a clock is placed on some output, and a control socket that is out of descriptors tries again after a second (`daemon/listen.rs`); so do the other programs and the launcher's panel, which in Rust spins, and the compositor after a tenth, where Rust's turns the caller away | scootbar/modules_tests.blood "the clock's timer wakes the bar while any output has a clock, and is not set for one that has none"; scootkit/control_tests.blood "a server that is out of files looks away from the door until it has rested"; bench/hostile/door.py |
| modules: Workspaces | spaces.blood `Spaces.done`, `Spaces.write`; screen.blood `Screen.space`; hands.blood `Bar.space_under` | scootbar/spaces.blood "nothing shows before done, then in the compositor's order"; scootbar/screen_tests.blood "a workspace is found by its number, its place or from the active one"; bench/bar/wire-tap.py lacks |
| modules: The active workspace's pill | pill.blood `Row.pill`, `Row.underline`, `Row.dot`; painter.blood `Painter.paint_spaces` | scootbar/painter_tests.blood "a warm bar is placed and painted without memory, whatever its look"; bench/bar/looks.sh |
| modules: Window title | windows.blood `Windows.show`, `Windows.focused`; painter.blood `Painter.paint_title` | scootbar/windows_tests.blood "the focused window's title is shown on its own output"; scootbar/windows_tests.blood "a long title is cut between characters, and windows are bounded"; scootbar/windows_tests.blood "any title is shown soon, focus at once, and titles at most ten times a second"; bench/bar/windows.sh |
| modules: Column minimap | minimap.blood `Minimap.open`, `plan`, `Minimap.act`, `Minimap.mark` | scootbar/minimap_tests.blood "any strip fits its capsule: blocks in order, apart, the focused one among them"; scootbar/minimap_tests.blood "an action names the window to focus"; scootbar/minimap_tests.blood "a compositor that keeps hanging up is asked at most twice a second, and never given up"; bench/bar/windows.sh; the reason in the log line: scootbar/minimap_tests.blood "it says why scoot cannot be reached", bench/compositor/log-lines.py |
| modules: Volume | volume.blood `Volume.act`, `Volume.show`; pulse.blood `Talk.handle` | scootbar/volume_tests.blood "the level shows, and changes elsewhere are followed"; scootbar/volume_tests.blood "changes are absolute, held to the limits, and one at a time"; scootbar/pulse_tests.blood "every order of clicks, unplugging and switching devices ends right"; bench/bar/sound.sh |
| modules: Network | nets.blood `Nets.look`; network.blood `Network.show`, `Network.act`; network_join.blood `Network.join` | scootbar/nets_tests.blood "the best route decides, and the next one takes over"; scootbar/network.blood "WiFi is shown by name, strength and level"; scootbar/network_join_tests.blood "the network picked is the one that was shown, whatever came since"; bench/bar/network.sh; bench/bar/wifi.sh |
| modules: Brightness | light.blood `Light.open`, `Light.act`, `Light.show` | scootbar/light.blood "the first good backlight is shown, stepped and set"; bench/bar/windows.sh |
| modules: Battery | battery.blood `Battery.refresh`, `Battery.show`; modules.blood `Modules.watch_charge` | scootbar/battery.blood "a battery shows its charge, state and class"; scootbar/battery.blood "only a power event reads the batteries again, once for a storm"; scootbar/modules_tests.blood "a battery that is low at the start did not get low"; none with a real battery |
| modules: Tray | tray.blood; tray_serve.blood `Tray.serve`; tray_menus.blood; tray_theme.blood `load` | scootbar/tray_tests.blood "it shows what has an icon and is not passive"; scootbar/tray_tests.blood "it takes over from a watcher that goes, and gives way to one that comes"; scootbar/tray_tests.blood "actions reach the item"; scootbar/tray_theme_tests.blood "an icon is looked for in order, and nowhere else"; scootbar/tray_menu_tests.blood "one goes into submenus and back"; bench/bar/bus-modules.py; bench/bar/popups.py |
| modules: Media | media.blood `Media.showing`, `Media.show`, `Media.act` | scootbar/media_tests.blood "what plays is shown before what played, and that before the rest"; scootbar/media_tests.blood "actions reach the player shown, within what it can"; bench/bar/bus-modules.py |
| modules: Bluetooth | bluetooth.blood `Bluetooth.show`, `Bluetooth.toggle`; buses.blood `Buses.open_menu` | scootbar/bluetooth_tests.blood "it says off, on, or the first device connected with its charge"; scootbar/bluetooth_tests.blood "turning it on and off"; bench/bar/bus-modules.py |
| modules: Power | logind.blood `Power.press`; power.blood `Menu.press`, `Menu.sheet` | scootbar/power_tests.blood "all but the lock are asked for twice"; scootbar/power_tests.blood "a refusal shows until something is done"; scootbar/config_tests.blood "the power menu takes rows, a glyph and a command for each"; bench/bar/power.sh |
| modules: Looks | looks.blood `Looks.rows`, `Looks.act`, `Looks.sheet` | scootbar/looks_tests.blood "the popup marks the look that is worn, closes on a choice and stays for a page"; scoot-look/picker_tests.blood "every look is on one page, in order, and no page is too long"; none for the bare click without a binding |
| modules: Pointer input | pointer.blood `Pointer.release`, `Pointer.scrolled`; hands.blood `Bar.fire`, `Bar.perform`, `quit_scoot` | scootbar/pointer_tests.blood "a click is a press and a release on one module"; scootbar/pointer_tests.blood "in any order, only a button alone clicks, and only where it went down"; scootbar/pointer_tests.blood "notches add up, a turn back starts afresh, and a wheel beats a touchpad"; scootkit/proc.blood "eight commands run at once, and a ninth is told of them"; bench/bar/custom.sh |
| modules: Popups | popups.blood `Bar.open_popup`, `Bar.pop_key`, `Bar.settle_pops`; pops.blood; sheet_hand.blood; sheets.blood `Modules.sheet` | scootbar/pops_tests.blood "whatever is opened, drawn, changed and closed in whatever order, no compositor could object"; scootbar/sheet_tests.blood "each popup shows what its module knows"; scootbar/sheet_hand_tests.blood "the keys go through every row that can be pressed, and bring it into sight"; bench/bar/popups.py |
| modules: Tooltips | tip.blood `Hover.look`, `wrap`; popups.blood `Bar.show_tip`, `Bar.untip` | scootbar/tip_tests.blood "a tooltip shows after a rest, once, and never beside a popup"; scootbar/tip_tests.blood "none shows when they are off"; scootbar/tip_tests.blood "a tooltip breaks at spaces, within words that are too long, and ends in dots"; bench/bar/popups.py |
| modules: Button, push and exec modules | custom.blood `wrong_name`, `Custom.show`; config_parse.blood `Config.define` | scootbar/config_tests.blood "a file defines modules, places them and binds what they do"; scootbar/custom.blood "a name is a plain word"; bench/bar/custom.sh |
| modules: `button` | custom.blood `Custom.show`; exec.blood `Exec.idle` | scootbar/config_tests.blood "a file defines modules, places them and binds what they do"; bench/bar/custom.sh |
| modules: `push` | modules.blood `Modules.set`; answers.blood `Bar.answer` | scootbar/payload_tests.blood "an object says text, tooltip, class and icon"; bench/bar/custom.sh |
| modules: The bell | bell.blood `Bell.hear`, `Bell.show`, `Bell.badge`; hands.blood `Bar.open_center` | scootbar/bell_tests.blood "the object says how many wait, and the text says what it leaves out"; scootbar/bell_tests.blood "a new one lights the badge in its color for two seconds"; scootbar/config_tests.blood "a bell takes a margin and bindings, and nothing it would show"; bench/bar/bell.sh |
| modules: `exec` | exec.blood `Exec.start`, `Exec.hear`, `Exec.finish`; scootkit/proc.blood | scootbar/exec_tests.blood "a command's lines are shown, its last without a newline too"; scootbar/exec_tests.blood "each early end doubles the wait to a minute, and a long run resets it"; scootbar/exec_tests.blood "one that cannot start is tried again later"; scootkit/proc.blood "a killed command takes its group along"; bench/bar/custom.sh |
| modules: The update payload | payload.blood `read_line`, `read_node` | scootbar/payload_tests.blood "a line of text is trimmed, and its controls are spaces"; scootbar/payload_tests.blood "an object says text, tooltip, class and icon"; scootbar/payload_tests.blood "what is wrong changes nothing"; bench/speed/last-lines.py sets (16 values at the limits) |
| modules: Icons | config_icons.blood; custom.blood `Custom.show` | scootbar/config_icons_tests.blood "modules without an icon take none"; scootbar/custom.blood "text kept off the bar is told instead, and a sent icon wins"; bench/bar/icons.sh |
| theming: From a look | worn.blood `dressed`, `Fresh.over`; style.blood `Look.wear` | scootbar/worn_tests.blood "the user's setting stands, the look's fills what they left open"; scoot-look/picker_tests.blood "the bar's text is the recorded look, whatever is there"; bench/bar/wear-bar.sh; bench/look/wear-live.sh |
| theming: From Stylix | a Nix module, not Blood code; the colors it writes are read by style.blood `set_colors` | none for the Nix side; scootbar/config_tests.blood "every key lands where it should" |
| troubleshooting: Symptoms | faults.blood `Faults.tell`; popups.blood `Bar.grumble`; modules.blood `Modules.leave_out`; reload.blood `open_font` | scootbar/faults_tests.blood "each kind of fault is told once a second, and a fast one hides no other"; scootbar/reload_tests.blood "a font that was named is used or refused by name, and a pipe holds nobody up"; bench/speed/last-lines.py little (14 limits from 4000 MB to 7: it runs, or ends and says why) |
| troubleshooting: Diagnose without running | reload.blood `check`; report.blood `Bar.query`, `Bar.write_layout` | bench/bar/bar-words.pl; bench/bar/wire-tap.py bare |

## Notifications, wallpaper and launcher

| Page: section | Where in Blood | Proof |
|---|---|---|
| scootnotify/center.md: Open it | scootnotify/pane.blood Screen.toggle_center, Screen.open_center; words.blood read_center | `bench/notify/notify-center.sh`; `scootnotify/feed_tests.blood`: "the center hangs under the bell as far as the screen lets it" |
| scootnotify/center.md: What it shows | scootnotify/panel.blood panel, grouped; panel_paint.blood Brush.strips | `scootnotify/center_tests.blood`: "whatever the history holds, its rows are in order and all can be reached" |
| scootnotify/center.md: Act on an entry | scootnotify/drawer.blood Drawer.press, Drawer.use_it; desk.blood Desk.act_past | `scootnotify/center_tests.blood`: "each thing in the center asks for its own" |
| scootnotify/center.md: Keys and the pointer | scootnotify/nav.blood Nav.go; drawer.blood Drawer.key, Drawer.wheel | `scootnotify/center_tests.blood`: "the keyboard reaches everything and never leaves the lines"; "pages, ends and sides" |
| scootnotify/center.md: Configure it | scootnotify/config.blood parse_config; pane.blood Screen.center_wish | `scootnotify/config_tests.blood`: "a full file is read as written"; `bench/notify/notify-center.sh` |
| scootnotify/center.md: Drive it from a script | scootnotify/pane.blood Screen.tell_center; request.blood read_request | `bench/notify/notify-center.sh`; `scootnotify/request_tests.blood`: "each request reads back as itself" |
| scootnotify/center.md: Troubleshooting | as the sections above | `bench/notify/notify-center.sh` |
| scootnotify/cli.md: Commands | scootnotify/words.blood read_words; main.blood main | `scootnotify/words_tests.blood`: "what is not a daemon's or msg's word is told apart" |
| scootnotify/cli.md: Configure | scootnotify/main.blood check; config.blood read_config | `bench/notify/notify.sh`; `scootnotify/config_tests.blood`: "what is wrong is said by name, as the Rust daemon says it" |
| scootnotify/cli.md: Ask the running daemon | scootnotify/words.blood read_msg; daemon.blood House.request; client.blood ask | `scootnotify/words_tests.blood`: "each command asks for its thing and prints what is wanted"; `bench/notify/notify.sh` |
| scootnotify/cli.md: Aim at a card | scootnotify/aim.blood aim; shown.blood Screen.tell | `bench/notify/notify-hands.sh`, `bench/notify/notify-around.sh` |
| scootnotify/cli.md: Wait for one | scootnotify/client.blood await_card, first_match | `bench/notify/notify.sh` |
| scootnotify/cli.md: The control socket | scootkit/control.blood Server.accept, subscribe, publish (16 connections; who takes nothing for 30 s goes) | `scootkit/control.blood`: "a full house drops its oldest client that is not subscribed"; scootkit/control_tests.blood "a client that takes nothing for too long goes, and one that reads slowly stays"; bench/speed/last-lines.py subscribers (the fifth is refused, a wait too) |
| scootnotify/cli.md: The JSON view | scootnotify/say.blood say_card | `bench/notify/notify.sh`; `scootnotify/service_tests.blood`: "subscribers hear of what they asked for, in words that parse" |
| scootnotify/cli.md: History entries | scootnotify/say.blood say_entry; client.blood entry_lines | `bench/notify/notify.sh` |
| scootnotify/cli.md: Troubleshooting | as the sections above | `bench/notify/notify.sh`; `bench/bar/wire-tap.py` told |
| scootnotify/configure.md: Placement | scootnotify/screen.blood Screen.output, Screen.margins; config.blood Config.set | `bench/notify/notify-look.sh`; `bench/notify/notify-disk.py` (an `output` that is gone is told of once) |
| scootnotify/configure.md: Timeouts and urgency | scootnotify/desk.blood Limits.stay, Desk.pause, Desk.expire; screen.blood Screen.watch, Screen.holds | `scootnotify/desk_tests.blood`: "a card stays as long as it asks, within limits, and closes in the order of time"; "time that stands still is not lost"; bench/speed/last-lines.py pauses and locked (nobody there; a card that comes behind a lock) |
| scootnotify/configure.md: Limits | scootnotify/desk.blood Desk.allow, Desk.make_room | `scootnotify/desk_tests.blood`: "a sender in a hurry is slowed down, and only that one"; "the oldest makes way, a critical one only among its like" |
| scootnotify/configure.md: History | scootnotify/desk.blood Desk.remember, Desk.trim, Desk.restore | `scootnotify/desk_tests.blood`: "a held one comes back under its own id, a closed one under a new one" |
| scootnotify/configure.md: Do not disturb | scootnotify/quiet.blood Quiet.look, Quiet.choose; hours.blood Hours.at | `scootnotify/hours_tests.blood`: "a choice holds until the quiet hours next change"; "quiet hours begin and end on the minute, over midnight too" |
| scootnotify/configure.md: The bar feed | scootnotify/feed.blood Feed.due, Feed.answer; daemon.blood House.call_bar | `scootnotify/feed_tests.blood`: "whatever the bar does, once it is well the bell shows what is true"; `bench/notify/notify-swap.py` |
| scootnotify/configure.md: Rules | scootnotify/rules.blood judge, Rule.applies; daemon.blood House.settle | `scootnotify/config_tests.blood`: "rules say together what applies"; `bench/notify/notify.sh` |
| scootnotify/configure.md: The look layer | scootnotify/look.blood read_look, Look.set, dressed | `bench/notify/notify-look.sh` |
| scootnotify/configure.md: Effects over any look | scootnotify/look.blood dressed, Dressed.own | `bench/notify/notify-look.sh` |
| scootnotify/configure.md: Depth | scootnotify/paint.blood Brush.cast, Brush.shadow, Brush.sheet | `scootnotify/paint_tests.blood`: "any part of the cards and of the center is as it is in the whole"; `bench/notify/notify-look.sh` |
| scootnotify/configure.md: Frosted backdrop | scootnotify/behind.blood Screen.look_behind, Screen.see_frost, Screen.reduce | `bench/notify/notify-frost-parity.sh` |
| scootnotify/configure.md: The card | scootnotify/stack.blood stack; paint.blood Brush.card | `scootnotify/stack_tests.blood`: "whatever is on the cards, nothing overlaps, sticks out or is forgotten"; `bench/notify/notify-shapes.sh` |
| scootnotify/configure.md: Icons | scootnotify/pictures.blood Screen.portray, Screen.hang; slip.blood Slip.turn; finder.blood Finder; reader.blood Reader (a helper reads, one picture at a time); art.blood picture_of | `bench/notify/notify-look.sh` (that icons show); `scootnotify/finder_tests.blood`: "in every order of eight things that happen, each picture comes or is given up, by one helper at a time"; `scootnotify/reader_tests.blood`: "a picture that takes too long is given up, and said, and not before"; `bench/notify/notify-disk.py` (a disk that never answers) |
| scootnotify/configure.md: Card styles | scootnotify/look.blood Look.over; tones.blood Look.block; wear.blood Closet.wear | `bench/notify/notify-look.sh` |
| scootnotify/configure.md: Fonts | scootnotify/screen.blood font_for; scootui/fonts.blood | `scootui/fonts_tests.blood`: "the one given, the look's file, its family, a usual one: and why not"; `bench/notify/notify-look.sh` |
| scootnotify/configure.md: Title weight and spacing | scootnotify/look.blood Look.track; rows.blood measure | `scootnotify/stack_tests.blood`: "rows break at spaces, in words too long, and where the sender did"; `bench/notify/notify-look.sh` |
| scootnotify/configure.md: Motion | scootnotify/motion.blood Moves.turn, Moves.pose | `scootnotify/motion_tests.blood`: "a card comes and goes the way the look says" |
| scootnotify/index.md: What it does | scootnotify/daemon.blood run; service.blood Service.call | `bench/notify/notify.sh`, `bench/notify/notify-hands.sh` |
| scootnotify/index.md: Install | not in the programs: install and packaging text | none |
| scootnotify/index.md: Spec conformance | scootnotify/service.blood Service.call; arrival.blood read_notify; markup.blood read_markup | `bench/notify/notify.sh`; `scootnotify/arrival_tests.blood`: "a call is read as it was meant" |
| scootnotify/index.md: Nix | not in the programs: install and packaging text | none |
| scootbg/cli.md: Commands | scootbg/cli.blood read_command | `bench/wallpaper/bg-cli.pl`; `scootbg/cli_tests.blood`: "the words mean what they say" |
| scootbg/cli.md: When a command returns, and its exit status | scootbg/settle.blood Daemon.settle_waiters; client.blood send; main.blood carry_out | `bench/wallpaper/bg-cli.pl`, `bench/wallpaper/bg-basic.steps` |
| scootbg/cli.md: Slideshows | scootbg/slides.blood slides_in, Slideshow.next, Daemon.turn_slide | `bench/wallpaper/bg-slides.steps`; `scootbg/files_tests.blood`: "a slideshow goes round all its files, in order or drawn once each" |
| scootbg/cli.md: `apply-config` | scootbg/deliver.blood apply_config; section.blood read_section; apply.blood Daemon.apply | `bench/wallpaper/bg-config.steps`; `scootbg/request_tests.blood`: "what a section may not say is refused by name" |
| scootbg/cli.md: `check-image` | scootbg/file.blood check_picture | `bench/wallpaper/bg-pictures.sh` |
| scootbg/cli.md: `sample-image` | scootbg/draw.blood sample; file.blood check_picture | `bench/wallpaper/bg-pictures.sh` |
| scootbg/cli.md: `query` | scootbg/answer.blood Daemon.query | `bench/wallpaper/bg-daemon.sh`, `bench/wallpaper/bg-basic.steps` |
| scootbg/from-url.md: A wallpaper from a link | scootbg/fetch.blood fetch, download, curl_failure, sweep | `bench/wallpaper/bg-web.steps`; `scootbg/files_tests.blood`: "why a download failed is said in one line" |
| scootbg/from-url.md: From Nix: fetch at build time | not in the programs: install and packaging text | none |
| scootbg/images.md: Colors and images | scootbg/picture.blood place_picture; draw.blood Drawing.rows; decode.blood open_picture; room.blood may_scale, find_room (a wallpaper that cannot be scaled is refused and the old one stays, where Rust takes it and shows none) | `bench/wallpaper/bg-scale.steps`, `bench/wallpaper/bg-pictures.sh`; `scootbg/draw_tests.blood`: "a placed picture shows only what there is, where there is room"; `scootbg/room_tests.blood`: "a side longer than 65536 is scaled neither from nor to"; `bench/wallpaper/bg-room.py` |
| scootbg/images.md: Scale | scootbg/screen.blood Screen.pixels, Screen.derived | `scootbg/screen_tests.blood`: "a surface covers the output at any scale, and a fraction for another is not used"; `bench/wallpaper/bg-basic.steps` |
| scootbg/index.md: The `[wallpaper]` section | scootbg/section.blood read_section; apply.blood Daemon.put_section | `bench/wallpaper/bg-config.steps` |
| scootbg/index.md: Variants by time of day | scootbg/hours.blood Section.variant, Daemon.hour_came | `scootbg/hours_tests.blood`: "the variant that names most is shown, and the hour counts for more"; `bench/wallpaper/bg-stand-ins.steps` |
| scootbg/index.md: A file per output shape | scootbg/section.blood nearest, file_for | `scootbg/hours_tests.blood`: "an output gets the file for the shape nearest its own"; `bench/wallpaper/bg-stand-ins.steps` |
| scootbg/index.md: One wallpaper per workspace | scootbg/section.blood read_workspaces; choices.blood Choices.winner | `bench/wallpaper/bg-config.steps`, `bench/wallpaper/bg-spaces.steps` |
| scootbg/index.md: A picture for your lock screen | scootbg/copies.blood lock_copy, lock_file; folder.blood Daemon.settle_folders | `scootbg/files_tests.blood`: "the index names the copies that are there, and only those"; `bench/wallpaper/bg-daemon.sh` with COPIES=1 |
| scootbg/index.md: A backdrop for frosted surfaces | scootbg/copies.blood frost_copy, frost_head | `scootbg/copies_tests.blood`: "the copies are the ones Rust made"; `bench/wallpaper/bg-daemon.sh` with COPIES=1 |
| scootbg/index.md: The daemon and its socket | scootbg/daemon.blood serve; scootkit/control.blood; scootbg/request.blood read_request | `scootbg/request_tests.blood`: "a request is read as it was meant"; `scootkit/control.blood`: "a claimed socket answers, refuses a second daemon, and is gone after" |
| scootbg/outputs.md: One output or every output | scootbg/choices.blood Choices.winner, Choices.put | `scootbg/choices_tests.blood`: "the latest wish counts, in whatever order wishes are done"; `bench/wallpaper/bg-basic.steps` |
| scootbg/restore.md: Restore | scootbg/state.blood read_state, write_state; keep.blood Keeper.save; apply.blood Daemon.start_with | `scootbg/state_tests.blood`: "what is written is read again"; `bench/wallpaper/bg-basic.steps`, `bench/wallpaper/bg-config.steps` |
| scootbg/transitions.md: Options | scootbg/cli.blood read_command; given.blood Given.entrance | `bench/wallpaper/bg-cli.pl` |
| scootbg/transitions.md: The kinds | scootbg/easing.blood Entrance.at; field.blood Field.front, light_of; times.blood brightest | `bench/wallpaper/bg-ways.sh`; `scootbg/ways_tests.blood`: "a way in starts with the old, ends with the new, and never goes back" |
| scootbg/transitions.md: How it works | scootbg/play.blood Daemon.enter, Daemon.playing; player.blood Player.play | `bench/wallpaper/bg-ways.steps`, `bench/wallpaper/bg-back.steps` |
| scootbg/transitions.md: See also | links only | none |
| scootbg/troubleshooting.md: Symptoms | as the sections of the other pages | `bench/wallpaper/bg-basic.steps`, `bench/wallpaper/bg-config.steps`; `bench/wallpaper/bg-room.py`; `scootbg/room_tests.blood`: "room that is not there is told by its size" |
| scootbg/troubleshooting.md: Diagnose with query | scootbg/answer.blood Daemon.query | `bench/wallpaper/bg-daemon.sh` |
| scootbg/workspaces.md: How switching works | scootbg/daemon.blood Daemon.workspaces_changed; spaces.blood Spaces.active | `bench/wallpaper/bg-spaces.steps`; `scootbg/screen_tests.blood`: "an output shows the active workspace of its own group" |
| scootbg/workspaces.md: What it costs | scootbg/settle.blood Daemon.draw_ahead, Daemon.drop_arts | `bench/wallpaper/bg-cost.sh` (measures, no pass or fail) |
| scootbg/workspaces.md: Animated images | scootbg/frames.blood check_frames; rows/gif.blood, webp/told.blood | `bench/wallpaper/bg-pictures.sh`, `bench/wallpaper/bg-spaces.steps` |
| scootbg/workspaces.md: Saved and restored | scootbg/state.blood write_wish; choices.blood Choices.tidy | `bench/wallpaper/bg-spaces.steps`; `scootbg/choices_tests.blood`: "a workspace keeps its place in the list, whatever is kept meanwhile" |
| scootbg/workspaces.md: See also | links only | none |
| scootlaunch/cli.md: Commands | scootlaunch/args.blood read; main.blood main | `scootlaunch/args_tests.blood`: "command lines, right and wrong"; `bench/launch/launch.py` |
| scootlaunch/cli.md: Dmenu mode | scootlaunch/lines.blood read, split; panel.blood run, print | `bench/launch/launch-panel.py`; `scootlaunch/lines_tests.blood`: "lines are what lies between line ends" |
| scootlaunch/cli.md: Run mode | scootlaunch/others.blood commands; panel.blood App.act | `bench/launch/launch-panel.py`; `scootlaunch/others_tests.blood`: "a command is a file that may be run, by the first folder that has it" |
| scootlaunch/cli.md: Windows mode | scootlaunch/others.blood windows; panel.blood run | `bench/launch/launch-panel.py` |
| scootlaunch/cli.md: Switcher mode | scootlaunch/switcher.blood open, App.drive; cards.blood Cards.take | `bench/launch/launch-switcher.py`; `scootlaunch/cards_tests.blood`: "whatever scoot tells, what is shown is what it last said" |
| scootlaunch/cli.md: Per-invocation colors | scootlaunch/look.blood color; args.blood hex | `bench/launch/launch-panel.py` |
| scootlaunch/cli.md: Ranking | scootlaunch/rank.blood Finder.score; history.blood History.weight | `scootlaunch/rank_tests.blood`: "every score is what the rules give"; `bench/launch/launch.py` |
| scootlaunch/cli.md: The agent JSON schema | scootlaunch/entry.blood Entry.json | `bench/launch/launch.py` |
| scootlaunch/cli.md: Run one entry headlessly | scootlaunch/main.blood run; start.blood Job.start, Report.json; choose.blood choose | `bench/launch/launch-start.py`; `scootlaunch/choose_tests.blood`: "only a whole id is taken" |
| scootlaunch/cli.md: Look picker | scootlaunch/looks/picker.blood; looks/ask.blood send | `bench/launch/launch-looks.py` |
| scootlaunch/cli.md: Troubleshooting | as the sections above | `bench/launch/launch-ends.py`, `bench/launch/launch.py` |
| scootlaunch/index.md: What it does | scootlaunch/files.blood index; panel.blood open (no cache of the index on disk: differs) | `bench/launch/launch.py`, `bench/launch/launch-panel.py` |
| scootlaunch/index.md: Install | not in the programs: install and packaging text | none |
| scootlaunch/index.md: Nix | not in the programs: install and packaging text | none |
| scootlaunch/looks.md: Keys | scootlaunch/looks/model.blood Model.aside, Model.down, Model.typed; looks/picker.blood | `scootlaunch/looks/looks_tests.blood`: "whatever is typed, pressed and asked, the focus is on what is shown"; `bench/launch/launch-looks.py` |
| scootlaunch/looks.md: What the preview changes | scootlaunch/looks/picker.blood; looks/model.blood Model.choice | `scootlaunch/looks/looks_tests.blood`: "a trial leaves the rest of the desktop alone, what is kept does not"; `bench/launch/launch-looks.py` |
| scootlaunch/looks.md: Wallpapers | scootlaunch/looks/model.blood Model.walls, wearer; looks/paint.blood Painter.settle; scootlaunch/looks/sample.blood Sampler.turn, Sampler.gather | `scootlaunch/looks/looks_tests.blood`: "every look wears its own wallpaper first, then each other's once" |
| scootlaunch/looks.md: Where it opens | scootlaunch/looks/picker.blood; looks/desk.blood lay | `scootlaunch/looks/looks_tests.blood`: "nothing is laid out past the pane and a click finds what is under it"; `bench/launch/launch-looks.py` |
| scootlaunch/looks.md: Drive it from a script or an agent | scootlaunch/looks/ask.blood read_ask, state; scootui/asks.blood Shell.hears_keys | `scootlaunch/looks/looks_tests.blood`: "a request is one the gallery knows, or is refused with a reason"; `bench/launch/launch-looks.py`; `bench/bar/wire-tap.py` keyboard |
| scootlaunch/panel.md: Size | scootlaunch/layout.blood wanted, fit_rows | `scootlaunch/layout_tests.blood`: "few entries still have room, and a length that is there stays"; `bench/launch/launch-panel.py` |
| scootlaunch/panel.md: Icons | scootlaunch/picture.blood Pictures.put, initial; scootui/icons.blood | `bench/launch/launch-icons.py`, `bench/launch/launch-panel.py` |
| scootlaunch/panel.md: Keys | scootlaunch/ui.blood Ui.key, Ui.click; panel.blood App.hear | `scootlaunch/ui_tests.blood`: "keys lead to a choice that fits what is typed"; `bench/launch/launch-panel.py` |
| scootlaunch/panel.md: Config | scootlaunch/config.blood read | `scootlaunch/config_tests.blood`: "what the file may say" |
| scootlaunch/panel.md: What a pick launches | scootlaunch/exec.blood words; launch.blood platform; start.blood Job.run | `scootlaunch/exec_tests.blood`: "commands as the specification has them"; `bench/launch/launch-start.py` |
| scootlaunch/panel.md: Windows | scootlaunch/others.blood windows, find; panel.blood run | `bench/launch/launch-panel.py`; `scootlaunch/others_tests.blood`: "a program is found by its id, then its windows' name, then in any case" |
| scootlaunch/panel.md: Theming | scootlaunch/look.blood load, Look.set | `scootlaunch/look_tests.blood`: "each key sets its own"; `bench/launch/launch-panel.py` |
| scootlaunch/panel.md: App colors | scootlaunch/ui.blood app_hue; scootkit/hue.blood; scootlaunch/picture.blood Pictures.color | `scootkit/hue.blood`: "the twelve colors are the Rust shell's, on a dark ground and a light one" |
| scootlaunch/panel.md: Depth and motion | scootlaunch/draw.blood room, Panel.shade; motion.blood | `bench/launch/launch-panel.py` |
| scootlaunch/panel.md: Effects over any look | scootlaunch/look.blood Loaded.effects | `bench/launch/launch-panel.py` |
| scootlaunch/panel.md: Depth | scootlaunch/draw.blood Panel.shade; scootkit/depth.blood | `bench/launch/launch-panel.py`; `scootkit/depth_tests.blood`: "a shadow stays off what its card covers whole" |
| scootlaunch/panel.md: Motion | scootlaunch/motion.blood Motion.pose, Motion.go; panel.blood App.leave | `scootlaunch/motion_tests.blood`: "it comes from a little smaller and unseen, and ends as itself"; `bench/launch/launch-panel.py` |
| scootlaunch/panel.md: Troubleshooting | as the sections above | `bench/launch/launch-ends.py`, `bench/launch/launch-panel.py` |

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
| reference/look-targets.md: target.toml | scoot-look/targets.blood read_target, check_reload; scootctl/looks/targets.blood clash, check_output, reload_targets; helpers.blood started | "a target names files that stay under the config folder"; "outputs that cannot both be there clash"; look-ctl-cases.pl (own targets); bench/speed/last-lines.py reload_ends |
| reference/look-targets.md: Template tokens | scoot-look/targets.blood Look.token, Look.fill | "a template gets each token as asked, a target's own first" |
| reference/look-targets.md: Overrides from a look | scoot-look/read.blood shape; targets.blood check_targets, fill_from. Wording differs from the quoted symptom, and no line is given (read.blood:85) | "a template gets each token as asked, a target's own first"; look.sh (but it compares only the first words of a TOML error) |
| reference/look-targets.md: Starter pack | template files, not Blood code; rendered by scoot-look/targets.blood Look.fill | bench/speed/last-lines.py targets (all seven, in two looks) |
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
