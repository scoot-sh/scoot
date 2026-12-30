# Faults found in the Rust programs

Found while writing the same programs in Blood. None is fixed in Rust, and Blood has none of them
unless the row says so. A new row goes to the end of its table: other pages name rows by their number.

**Which Rust.** The programs that ran were built from 3f73909c6 or eb2856898, whose `crates/` are the
same. From there to d82fd926c (24 December 2026) main changed 15 files outside its tests, and none of
the places below: locks are now let go before their file is closed, the notifier dials a bar that
restarts, and a timed preview holds the lock over its way back.

**Seen**: `live` happened in a run; `read` stands in the code and nobody made it happen. **+** means that the place
was read again at d82fd926c and is still so. How a run was made is in Git: the reports the rows come from were last
in e1c2ab9c6, as `blood/*.md`.

## The worst first

| # | What a user notices | Seen | Where |
|---|---|---|---|
| A1 | **The session ends, with all windows.** With `[virtual_input]` on, any program that sends a keymap file shorter than it says ends `scoot` by SIGBUS | live + | `compositor/virtual_input.rs`, `upload_keymap`: the client's file is mapped |
| A2 | **The desktop stands still for up to 10 s** when a program hands over a picture that its GPU has not finished (CPU renderer): nobody else is answered meanwhile | live + | Smithay `renderer/pixman/mod.rs`, `sync_plane` |
| A3 | **The desktop stands still until Xwayland is killed**, when Xwayland freezes or does not answer. One that announces an answer of 15 GB ends `scoot` | live + | Smithay `xwayland/xwm`: 18 places that wait for a reply |
| A4 | **`scoot` does not start**: an unknown `XKB_DEFAULT_LAYOUT` is a panic with a core dump, not a message | live + | `compositor/state.rs`, `.expect("a keymap for the default layout")` |
| A5 | **`scoot` never gets ready** when a GPU library hangs while it is loaded (`--renderer gpu`): the trial asks libEGL only, which hands on to the others | live | `compositor/render` |
| A6 | **A screen stays black for good** after one answer of the card is lost, until it is plugged anew; and one that refuses its best size stays dark | live, pretended card | `compositor/tty` |
| A7 | **Locked with no way in**: when PAM cannot start, that shows only after the first Enter, in a session already shut. When the thread that asks PAM ends, the locker exits and leaves the session locked with no field to type in | read + | `scootlock/src/auth/worker.rs` `died`, `lock/app.rs` `LEFT_LOCKED` |
| A8 | **`lock --wait` never answers** with two or more screens, when the locker has a surface on each and does not draw on one | read + | `compositor/session_lock.rs`, `output_blocks_confirm` |
| A9 | **A second `scoot` takes the control socket of the first**, which nobody can reach from then on | live + | `compositor/ipc/listener.rs`, `stage`: renamed over whatever is there |
| A10 | **All memory goes** when `config.toml` is a link to something without an end, such as `/dev/zero` | live + | `compositor/config.rs`: `read_to_string` without a limit |
| A11 | **The machine sleeps unlocked** when `swayidle` is late: nothing in `scoot` holds the sleep until it is locked | read | no such code |
| A12 | **A volume change goes to the wrong device** when the default one changes while it waits; a mute that comes meanwhile replaces it | read + | `scootbar/src/modules/volume/mod.rs`, `Queued` holds no device, and is one slot |
| A13 | **Tray, media, bluetooth, the power menu and the volume stay empty until the bar is restarted**, when the socket of the bus or of the sound server was there before anyone listened on it | live + | `scoot-dbus/src/link.rs`, `wait`: no retry for a path. The volume has the same (read): `scootbar/src/modules/volume/mod.rs`, `connect` |
| A14 | **Locked with no way in**, when the home folder, or in it `~/.XCompose`, the look or the fonts alone, is on a disk that does not answer, such as a network drive whose machine is gone: the session is locked, the field never shows, and the locker cannot even be ended with SIGTERM | live | `bench/hostile/stuck-home.py`; the home is read by the process that holds the lock |
| A15 | **The whole desktop hangs for good**, SIGTERM or not, at a reload whose config is on a disk that does not answer, and at the start of any program with a folder of `PATH` there. With the config, the cursor theme or the home there, a session does not begin | live | `bench/hostile/stuck-desktop.py`; the event loop reads the files and starts the programs |
| A16 | **The bar, the notifier, the wallpaper daemon and the launcher hang at the start** when their settings, what they kept or the whole home is on a disk that does not answer; the notifier also with the first notification whose command is looked for in a folder of `PATH` there | live | `bench/hostile/stuck-apps.py`; each reads its files itself |
| A17 | **The session ends, with all windows, by one character.** A key's name that holds the character with the number 0 is a panic (exit -6): in a `key` request on the control socket, and in `config.toml` as a key of `[binds]` or a combination in `[global_shortcuts]`, at the start and at a reload. It can be reached in the program as it is shipped | live | `compositor/input.rs`, `keysym_named`, and the one in `global_shortcuts.rs`; xkbcommon 0.9.0 `xkb/mod.rs:334`, `NulError` |
| A18 | **Any program can make the whole desktop stand still for good**, without being root, by a file of a disk that it plays itself (FUSE): as a gamma table, a keymap, what is to be pasted into, a pool, or beside any request. SIGTERM does not end `scoot` then, and SIGKILL neither until that disk is gone | live | `bench/hostile/stuck-files.py`; the event loop reads and closes what clients hand over |
| A19 | **The same by an ordinary network connection**: a program sets SO_LINGER on a TCP connection whose other end does not read, passes it to `scoot` beside any request, or to the control socket, and closes its own. `scoot` has the last of it, and its close waits for as long as the program set, up to days | live | the same, `connection` and `caller`; the kernel closes also what a message brings and nobody takes |
| A20 | **The same while `scoot` starts a program**: it holds such a file, as with half a request or a picture's plane, and somebody starts a program or locks the screen. The program that starts gets copies of all that is open, their close waits, and `scoot` waits for it: the locker never comes | live | the same, `starting` |
| A21 | **The same by an urgent byte** (MSG_OOB) that brings the file: `scoot` passes over the byte, and the kernel closes what came with it | live | the same, `urgent` |
| A22 | **The same once no descriptor is free**: the kernel closes itself what does not fit | live | the same, `full` |

## scoot

### Keyboard, pointer and remote control

| # | What a user notices | Seen | Where |
|---|---|---|---|
| S1 | Programs panic (exit 101 or 134) on an argument that is not UTF-8: `scoot`, also `--config`, `scoot msg`, `scootlaunch`, `scootlock`, `scootnotify`, the portal | live for `scoot` and `scootlaunch`, read for the others + | `std::env::args()` in each `main.rs` |
| S2 | A remote key stays down until its device is gone, when the program changes its keymap while the key is held | live | `compositor/virtual_input.rs` |
| S3 | While `scoot msg` holds a button, a click of a remote device presses it again and lifts it | live | the same |
| S4 | Keys that an input method gives back through its own keyboard come back to it and never reach the application | live | `compositor/virtual_input.rs`, `input_method.rs` |
| S5 | 260 KB of keymap includes stop everything for 0.8 s | live | `compositor/virtual_input.rs` |
| S6 | `wtype Hello` types `hello`. **Blood does the same** | live | clients get the compositor's keymap only |
| S7 | `scoot msg type` refuses `…` and `ẞ` on a German keyboard and `#` on a Russian one | live | it tries one key and one of the sign's two numbers |
| S8 | On a Russian or Greek layout the built-in key bindings are dead | live | `compositor/keybindings.rs` |
| S9 | The lights of num, caps and scroll lock are never lit | live, pretended card | `compositor/tty` |
| S10 | A window or card that comes up under a pointer at rest is often not told of it: it lights up only when the pointer moves (missed 50 of 64 times, with either notifier; Blood 0 of 64). #1430, still open, tells it; cards and bars then light up only once the pointer moves, on purpose, in both. Before #1430 (seen at eb2856898) a move by `scoot msg pointer move` that lands on a surface is told as `enter` alone, so such a bar stays dark and an agent's screenshot shows no hover and no tip; #1430 sends the motion too, as Blood does | live | the pointer's focus |
| S11 | A pointer that a game holds stays held after the user leaves the workspace | live | `compositor/relative_pointer.rs` |
| S12 | A swipe that begins while columns slide makes them jump | live | `compositor/gesture.rs` |
| S13 | A drag is dropped on a program that did not accept it; the program that offers is never told a `target` | live, no run kept | `compositor/selection.rs` |
| S14 | A tablet's vendor and product are swapped, and one that was there first is announced only when a pen comes near | live, pretended device | Smithay; `compositor/tablet.rs` |
| S15 | Under `--nested`, a host whose seat is older than version 5 never passes on scrolling | read | `compositor/nested_dispatch.rs` |
| S16 | When a keyboard grab ends, the window is not told of the modifiers | live | `compositor/input_method.rs` |
| S83 | While a menu is open nothing can be dragged, and the press that closes another program's menu holds nothing: with the button down the pointer goes on to whatever is below | live | the popup grab |
| S67 | A press while another mouse has its button down focuses the window below. A program's menu opens for a press of the first mouse only | live | not looked for |
| S71 | A press on a window that slides away because of it is given to nobody | live | not looked for |
| S74 | On a screen that became smaller the lock's pane still has the pointer that is on another screen | live | not looked for |
| S76 | Behind the lock, any window that comes, goes or changes moves the keyboard to the pane of the screen the pointer is on | live | not looked for |
| S79 | Two old `wl_pointer`s (below version 8) of one program count the parts of a click together: half a click is a whole one for the second | live | Smithay `wayland/seat/pointer.rs`: one count for each surface, and each pointer adds to it |
| S80 | Who was asked to take a drag, and gave the offer away, is dropped on; the program that offers waits for the end for ever | live | not looked for |
| S81 | A part of a window that was put below it is drawn below, and has the pointer where the window lies over it | live | Smithay `desktop/wayland/utils.rs`, `under_from_surface_tree`: found, the window itself does not end the search |

### Screens

| # | What a user notices | Seen | Where |
|---|---|---|---|
| S17 | It still flips and turns off screens after the seat was given to somebody else | live, pretended card | `compositor/tty` |
| S18 | After a switch to another session, a window's own plane lies over the next one's screen (3 of 3) | live, pretended card | Smithay's DRM compositor |
| S19 | A refused frame is shown only once there is other news | live, pretended card | `compositor/tty` |
| S20 | With a 60 Hz and a 30 Hz screen, both busy, the first gets 40 to 60 frames in two seconds (Blood: 80 to 120) | live, pretended card | the same |
| S21 | Programs are told 60 Hz and the time of the event loop, whatever the screen (`wp_presentation`) | live | `compositor/presentation_time.rs` |
| S22 | `wl_output` says 60 Hz for every mode. **Blood does the same** | live | `compositor/outputs.rs` |
| S23 | Ended by SIGTERM it leaves the seat and devices open; headless, its look folder, socket and lock stay | live | no handler for it |
| S24 | Under `--nested`, a host window that goes to another size and back within one frame keeps the wrong one | read | `compositor/nested.rs`, `pending_resize` |
| S25 | One output's new scale tells every program everything about all outputs again | live | `compositor/output_scale.rs` |
| S26 | What was known of unplugged outputs is kept for ever | read | `compositor/reconnect.rs` |
| S61 | A night light that ends while another session has the screen leaves its colors there after the return, until the next one starts; and colors that the other session left on a screen stay, as nobody sets a table when it is lit again | read | `compositor/gamma_control.rs`, `restore_default`: refused, and not tried again |
| S62 | If the card is not given back at the return from another session, or its buffers cannot be made just then, the screens stay dark until the user goes away and back once more | read | `compositor/tty/reconnect.rs`, `tty/mod.rs`, `reacquire_master`: nothing asks again by itself |
| S63 | A screen that is off is put out by its connector's switch alone. If another session had its controller show something on a second screen, that stays there | read | `compositor/tty/mod.rs`, `set_power` |
| S64 | A panel that keeps room and has a margin larger than the screen moves every window off it: the room it keeps may be more than there is | read | Smithay `desktop/wayland/layer.rs`, `arrange`; `compositor/layer_shell.rs`, `refresh_layer_zone` takes it as it is |
| S91 | A reload says that `layout.gap` was applied when a value outside its range is as the one before (`-1` after `0`) | live | `compositor/config.rs` |
| S92 | With `corner_profile = "continuous"`, a ring whose color changed is drawn otherwise than one that had the color from the start: up to 1,512 bytes of the picture, by up to 31 levels | live | `compositor/render` |

### Windows

Found by `bench/compositor/twin-storm.py`, which plays one session to both programs; its
steps and rules (`twin_steps.py`, `twin_wanted.py`) name the row where they are about it. Where a place is not named, it was not looked for.

| # | What a user notices | Seen | Where |
|---|---|---|---|
| S66 | A part of a window that its program destroyed stays on the screen until the window's next commit | live | not looked for |
| S68 | A window that takes its picture away is told its size at once, and when it asks to be shown again, nothing. A program that waits for that answer stays away | live | not looked for |
| S69 | When a part moves that has parts of its own, its window is not measured anew | live | not looked for |
| S70 | New least and largest sizes count only once the title, the app id or the parent changes. They and the parent outlive a window that was taken away and comes back | live | `compositor/shell.rs`, `compositor/floating.rs`: `min_size` is read there, not at each commit |
| S72 | A window that commits before it answered its new width or a reload teaches the layout its old size as its least | live | not looked for |
| S73 | A window that is both fullscreen and maximized and takes its picture away comes back maximized | live | not looked for |
| S75 | A window larger than its screen has room for cannot be made smaller at its edges: each of its pictures ends the pull | live | not looked for |
| S77 | A part that draws for itself is moved, or shows what it had kept, only with its own next commit, not with its window's | live | not looked for |
| S78 | A window's second decoration object is not told who draws the frame. One that gives its decoration back keeps the look it had with it | live | `compositor/handlers.rs`, `new_decoration` |
| S82 | A program that asks when its picture is shown, and closes the window before, is never told that it was not | live | `compositor/presentation_time.rs` |
| S84 | Of a picture that its window took away behind the lock, its program hears that it was shown, once the session is open | live | `compositor/presentation_time.rs` |
| S85 | When a window goes while the switcher is open, those who listen to `switcher` hear the columns and workspaces there were with it, and no word after | live | `compositor/switcher/wire.rs` |
| S86 | A clipboard device that a program makes while it has the keyboard is not told what was copied before: it cannot paste until the next copy, or until the keyboard leaves and returns | live | Smithay, `selection/seat_data.rs` |
| S87 | A window that no output shows, takes its picture away and comes back with a smaller one, is still taken for as large as before: made floating, it is placed by its old size | live | `scoot-core/src/world/events.rs`, or who calls it: not looked for |
| S88 | A workspace taken over from an unplugged screen bears that screen's name. When its only window moves on to the next one, it goes and the next takes its place, but bars are told the old name still, those that start later too | live | `scoot-core/src/world/mod.rs`, `origin_revision`: it does not change, nor does the number of workspaces |

### Pictures

| # | What a user notices | Seen | Where |
|---|---|---|---|
| S27 | With the GPU renderer, a picture still being drawn by its program is shown half drawn. With an NV12 picture in several files it waits for the first only | live | `compositor/dmabuf.rs` |
| S28 | With the CPU renderer, pictures that say they are upside down are shown so (`Y_INVERT`) | live | Smithay's pixman renderer |
| S29 | The GPU renderer answers `created` for a pipe, a socket or a folder in place of a buffer | live | `compositor/dmabuf.rs` |
| S30 | No check that a row fits its stride on the CPU | read | the same |
| S31 | A rotated buffer with a viewport shows the wrong part | live | Smithay `renderer/element/surface.rs:367` |
| S32 | At a fractional scale the output has two sizes: 854x534 for the layout, 853x533 for programs | live | `compositor/output_scale.rs:215` |
| S33 | A popup across the left edge is not told its output | live | not looked into |
| S34 | A panel fixed to both edges is stretched, not centered. **Blood does the same** | live | Smithay |
| S35 | After a change of look, round frames are up to 95 levels off until rebuilt | live | `recolor_strips` |
| S36 | A window of a slow program does not fade in: the fade is timed from when it was made | read | `compositor/animation.rs` |
| S37 | Themed pointers are squeezed without moving their hot spot; themes under `XDG_DATA_HOME` are looked for without `/icons` | read | `compositor/cursor/theme.rs` |
| S38 | Headless, every change draws the whole output again | live | by design |
| S39 | X programs do not start under Ubuntu 24.04's Xwayland where there is no `/dev/dri`: dma-bufs are announced for device 0. **Blood does the same** | live | `compositor/dmabuf.rs` |
| S65 | Where the straight edge of an unfocused window's half-clear frame begins, one row of it is one level too bright (afterglow: 4 pixels at scale 1, 16 at 2). Blood has the exact blend: 71.35 is 71, not 72 | live | `compositor/rounded` |

### X programs

| # | What a user notices | Seen | Where |
|---|---|---|---|
| S40 | A program with 400 windows or 600 menus holds up everybody for seconds | live | `compositor/xwayland`, Smithay |
| S41 | When Xwayland exits at once, a core stays busy | live | the same |
| S42 | `_NET_CLIENT_LIST_STACKING` lists each window twice; copied types list `TEXT` three times | live | Smithay |
| S43 | A window that draws its own shadow gets the tile's size without it. **Blood does the same** | live | `_GTK_FRAME_EXTENTS` |
| S44 | X errors are logged for windows that are gone | live | |
| S89 | One X program can keep all windows of X programs from the screen until Xwayland starts anew: it sends a false `KeymapNotify`, whose bytes are taken for the number of a request | live | `bench/compositor/xwayland-forged.sh`, `keys`; Smithay or x11rb, not looked for |
| S90 | One X program can make another's window leave the desktop: it sends word, as if from the server, that it is gone | live | the same, `events` |

### The session: lock, clipboard, settings, control socket

| # | What a user notices | Seen | Where |
|---|---|---|---|
| S45 | Lock surfaces are never told their output. One that is destroyed keeps keyboard and pointer until the unlock | live | `compositor/session_lock.rs`; its comments say so |
| S46 | If the locker dies, the screen stays plain red until somebody starts another from elsewhere | live | the same |
| S47 | A program that opens while it has the keyboard hears nothing of the clipboard | read | `compositor/selection.rs` |
| S48 | A second input method makes the first one "unavailable" | live | `compositor/input_method.rs` |
| S49 | An input method's popup covers the line it is for | live | the same |
| S50 | Two idle inhibitors on one window: the end of one releases both | read | `compositor/idle.rs`: a set, not a count |
| S51 | A program that offers endless clipboard types can overfill another's queue | read | `compositor/selection.rs` |
| S52 | A window rule's `size` with three numbers is taken in silence | live | `compositor/config.rs` |
| S53 | A reload names `column_widths` as changed when it is not, says with `--xwayland` each time that a restart is needed, and is silent when a limit moves `default_column_width` | live, the last read from the code | `compositor/reload.rs` |
| S54 | `wait_idle` and `reload --wait-wallpaper` end their connection | live, of the first no run kept | `compositor/ipc` |
| S55 | A reload that waits behind a wallpaper that then cannot start may sit out its 30 s | read | `compositor/ipc/reload_wait.rs` |
| S56 | When somebody subscribes, all who already did hear the present state again as if it had changed | live | `compositor/ipc` |
| S57 | Changing the look from the control socket hangs until its 120 s limit if the child prints more than a pipe holds (64 KB) | read + | `compositor/ipc/look_apply.rs`: read only once the child has ended |
| S58 | `scoot record` could repeat a picture without end if a stamp is from another clock; loses more pictures than Blood's when busy (42 against 55 a second) | read; live | `scoot/src/record.rs` |
| S59 | When the scale of a screen changes, the pointer jumps to another pixel, and off the screen if it was far enough right or down: it keeps its logical place | live | `compositor/outputs.rs`; Blood keeps it on its pixel |
| S60 | **The session ends**: `scoot` in a container (a process namespace of its own) is ended by a program from outside it, whose process number reads as 0 there | live | wayland-rs `server_impl/client.rs`, `get_credentials`: "getsockopt failed!?" |
| S61 | A large screenshot is sent in pieces of what the socket holds, one for each frame: a picture of 3840x2160 with text takes 0.5 to 0.9 s to arrive, 0.07 s of it work (Blood 0.03 s) | live, also with `scoot msg screenshot` | `compositor/state.rs`, `pending_shots`: "by the frame tick" |

## scoot-core

| # | What a user notices | Seen | Where |
|---|---|---|---|
| C1 | Nothing on a real screen: three sums can overflow with sizes near 2^31, which panics in debug builds and wraps in release. **Blood wraps too** | live, in a test | `arrange.rs`, `floating.rs`, `events.rs` |
| C2 | An output of negative size keeps that as its usable area. **Blood does the same** | live, in a test | `scoot-core` |

## scootctl and looks

| # | What a user notices | Seen | Where |
|---|---|---|---|
| T1 | `scoot look preview --capture --timeout` with a huge number panics, and the hidden `scoot` it started runs on for good | live + | `scootctl/src/look/preview.rs:354` |
| T2 | `scoot look install` hangs for ever on a pipe | live + | `scootctl/src/look/install.rs`, `collect_tar` |
| T3 | Changing the look takes 1.6 s, of which 0.08 is work | live + | `scootctl/src/look/bounded.rs:216` sleeps 50 ms at a time |
| T4 | `subscribe \| head -1` does not end. **Blood does the same** | read | `scootctl/src/msg.rs` |
| T5 | While `look watch` renders, the worn look is gone for moments; it says twice that it rendered | live | `scootctl/src/look/watch.rs` |
| T6 | `look save` leaves its folder behind when it fails, and ignores `[wallpaper]` without `[appearance]`, though its help promises both; new and saved looks are not synced to the disk | live, the last read | `scootctl/src/look` |
| T7 | A look's file name over 100 bytes in a tar is cut and then refused; one that is not ASCII is installed with `?` in it | live | `install.rs` |
| T8 | `look export` leaves out hard-linked files without a word | live | `scootctl/src/look` |
| T9 | `look sync` fails when the bar refuses the ready-made render, instead of rendering afresh; refused variants stay in the cache | live | `sync.rs` |
| T10 | `look toolkit on` without a state folder complains about a lock | live | `scootctl/src/look` |
| T11 | Importing a base16 scheme refuses a quoted name with a doubled quote | live | `scoot-look` |
| T12 | Scratch folders are cleared by process id, also those of a live process in another container that shares `/tmp` | read | `scootctl/src/look` |
| T13 | The contrast check calls the gray nearest in lightness the worst wallpaper, not the one with least contrast. **Blood does the same** | live | `scoot-look` |
| T14 | Some long decimals lose their last digit | live | `serde_json` without `float_roundtrip` |
| T15 | `version`, `outputs`, `windows` ignore words after them. **Blood does the same** | live | `scootctl/src/msg.rs` |
| T16 | `look validate` refuses a good look when the installed `foot` is too old to know `--check-config`; `look apply` takes it, with foot's older colors | live, a pretended foot; `apply` read | `scootctl/src/look/apply.rs`, `check_foot_fragment`: the second refusal is an error, whatever it says |
| T17 | `scoot-look import-base16 scheme.yaml --extends afterglow --out …/solarized-green`, the second example of its page, is refused: the scheme's own name must be the folder's. Blood names the look after the folder when no `--name` is given | live | `scoot-look/src/main.rs`: "does not match directory" |
| T18 | `look install` tries only the lowest address of the wallpaper's host; when that one does not answer, the look is refused though others do | read | `install.rs`, `fetch_url_wallpaper` |
| T19 | A `look install` that is killed leaves its folder `.install-NAME-PID`, up to 96 MB, beside the installed looks for good; a `look target add` its `.look-targets-add-PID`, up to 4 MB | read | `scootctl/src/look/install.rs`, `staged_parent`; `target_add.rs`, `add_into` |
| T20 | `look preview --capture` that fails reads the whole log of its session into memory to show 20 lines of it | read; Blood did the same, and a flood took 5 GB | `scootctl/src/look/preview.rs`, `tail` |

## scoot-dbus

| # | What a user notices | Seen | Where |
|---|---|---|---|
| D1 | An answer over 1 MiB is dropped in silence; its caller waits until it gives up. The documentation of `Event::Dropped` says otherwise | read | `reply_return` |
| D2 | A screen reader that registers and asks at once is answered with what was there before | read | `atspi/bridge.rs`, `Serve::work` |

## scootbar

| # | What a user notices | Seen | Where |
|---|---|---|---|
| B1 | The network module says "offline" while online, when a VPN's route or one of two addresses goes; with two routes it shows the wrong one | live | `modules/network` |
| B2 | A click or the next pointer move closes or darkens an open popup, at a fractional scale, whenever its content changes | live | popup size compared in device pixels |
| B3 | At scale 2 in a look with a shadow, the first row of a popup does not light up and a click on it closes the popup | live | the input region is in device pixels |
| B4 | At scale 1.5 and 2 a popup stands too far left after a reload; a new shadow, margin or look closes it, and a look also takes the count off the bell | live | the popups |
| B5 | An empty tray menu shows "..." for ever | live | `modules/tray` |
| B6 | Tray icons that need attention vanish when they name no icon for it; an item of a program with two keeps its old title | live | `modules/tray/item.rs`, `watcher.rs` |
| B7 | New bluetooth devices do not appear, and those after a 9th adapter are lost | live, pretended BlueZ | `modules/bluetooth/session.rs` |
| B8 | A device and its battery can be taken for each other's answer | read | the same |
| B9 | Icons that are links are refused, so on NixOS none may be found | read | `modules/tray/theme.rs` |
| B10 | Programs with a tray item are not told when one of several items goes, or when the bar takes over as watcher | live | `modules/tray/watcher.rs` |
| B11 | The workspace dots are drawn at the bar's left edge, not where the module is | live | `draw_dots` ignores its `x` |
| B12 | A popup's shadow breaks off at its round corners; motion can end a pixel short | live | the popups |
| B13 | A look whose icon glyph meets the user's own picture for it is refused whole | live | `look` |
| B14 | `scootbar msg invoke` without a module complains about `msg set`; two more hints name the wrong command | live | `cli` |
| B15 | After a reload that brings another look, the bar forgets that the pointer rests on a module: no light, no hint | live | |
| B16 | At the round ends of a clear bar some pixels are one level off: Blood has the exact blend | live | |
| B17 | All programs with words: letters that the font lacks are boxes, though a font that has them is installed: with DejaVu and Noto CJK every title in Japanese is. Only the bar can be told of another | live | `scootui/src/text.rs` |
| B18 | All programs with words: a variable CFF font of several parts is drawn with the routines of its first part, and the regions a part begins with are passed over. Noto CJK has neither | read | `ttf-parser` 0.25.1, `cff2.rs` |
| B19 | A reload that changes more than looks (the height, the lists of modules, a table) forgets what `scootbar msg set` said to push modules and the bell's count: they show their placeholder until somebody says it again | live | `modules/push`, `modules/bell` |
| B20 | **No bar at all** after a login with one wrong line in `bar.toml`, or a `font` in it that is gone: it ends with 1, and its words go to a log that nobody looks at | live | `main.rs`, `run_daemon`: `return ExitCode::FAILURE` |
| B21 | An output that gets another name while the bar runs keeps the bar of its old name's `[output]` table until the next reload. Before an output has said its name both put up nothing | read | `daemon/surfaces.rs`: `Event::Name` only notes it, `place` runs at the settle and at reloads |
| B22 | A test of Rust's, not the bar: two tests that start at the same moment get one folder, and so one compositor, and the second bar refuses to start beside the first. Seen once, CI run 51926060383, `popup_teardown` | live | `scootui/src/test_support/mod.rs:137` names the folder by the clock alone, and `recursive(true)` takes one that is there |
| B23 | With a sound server at another address (`PULSE_SERVER=unix:/run/x/other`), the volume stays empty for good once that server ends: the bar waits for a file named `native` | read | `scootbar/src/modules/volume/mod.rs:672` |

## scootlaunch

| # | What a user notices | Seen | Where |
|---|---|---|---|
| L1 | A program installed after its entry was kept stays hidden, and one that was removed stays in the list (`TryExec`) | live | `src/index.rs` |
| L2 | `--list --lenient` after `--list` leaves entries out | live | the same: the kept list does not know the option |
| L3 | Starts at the same moment lose counts: 17 of 24 | live | history |
| L4 | One killed while writing leaves `history.tmp.PID` | live | history |
| L5 | A failed start says "see stderr"; a shown error stays until something else happens | live | `src/spawn.rs`, `panel.rs` |
| L6 | When the panel gets shorter, old pixels stay below its corners | live | `panel.rs` |
| L7 | Started without a compositor it does not say where it looked | live | |
| L8 | The switcher shows fewer cards than there is room for at 1.5 | read | `switcher.rs` |
| L9 | An empty `XDG_CONFIG_HOME` gives a path in the current folder | read | |
| L10 | `a\\\\;b` in a list is read as an escaped semicolon. **Blood does the same** | read | |
| L11 | The launcher does not open with one wrong line in `launch.toml`, or a `font` in it that is gone; pressed from a key, that is seen as nothing happening | live | `panel.rs`, "bad is a loud refusal" |
| L12 | With no descriptor left, a second launcher that says to close keeps the open panel busy: a whole processor core until there is one again | live (`bench/hostile/door.py`) | `socket.rs` `accept_close`: any error is "nobody there", and `poll` returns at once |
| L13 | A FIFO as `launch.toml` that nobody writes to holds the launcher for ever, and nothing opens | read | `src/config.rs`, `load` |

## scootnotify

| # | What a user notices | Seen | Where |
|---|---|---|---|
| N1 | Do-not-disturb that is on at the start, by the hours, does not show in the bar's bell | read + | `daemon.rs` calls `feed.baseline` after `refresh_dnd`: it counts as told |
| N2 | Another program that gives the same name can replace or close a card | read | `model/store.rs` |
| N3 | The whole daemon waits up to 100 ms for a sender's process id | read | `origin.rs` |
| N4 | In the center, what does not fit the window whole loses its buttons, light and glow; at 1.5 also what fits | live | `center/render.rs`, `whole` |
| N5 | Fanned cards collapse when the pointer is in a gap; at the bottom edge the wrong one is lit | live | `stack.input` |
| N6 | Four wide buttons on a card without text run under its close button. **Blood does the same** | live | layout |
| N7 | A word that just fits goes to the next row if a space follows. **Blood does the same** | live | layout |
| N8 | A tab in a button's label is measured otherwise than it is cut | live | layout |
| N9 | A card covered before it was drawn counts as seen | live | |
| N10 | Toasts are blurred at 1.5 and 2; their level bar ignores the shadow | live | toast |
| N11 | The toast about a new look wears the old one; with a private look state nobody is told of a new look; after a change the center has no light around its tiles | live | look |
| N12 | After a reload that moves the corner, open cards stay and their frost does not; a card that moves away stays marked | live | popup |
| N13 | Restoring, an open card can be told closed; one replaced by a hidden one is never told closed; a body is read as markup twice | read | `model/store.rs` |
| N14 | Held notifications have no limit in rate; cards that expire together close in any order; the idle pause leaves out cards that come while idle | read | the same |
| N15 | In the center, some pixels at the corners of the chosen row are one level off: Blood is nearer to the exact blend | live | |

## scootlock and scootgreet

| # | What a user notices | Seen | Where |
|---|---|---|---|
| G1 | Lock: without a font it wakes for motion it does not draw | live | `scootlock/src/lock` |
| G2 | Login: "Other..." while greetd is asked, then a lost connection, and the login goes on, possibly with no name | live, pretended greetd | `screen/flow.rs`, `choose` |
| G3 | Login: a typed name, a pick while waiting, then Escape: the picked login stays in the field | live, pretended greetd | the same |
| G4 | Login: two seats that save at once can lose one's change | read | `state.rs`: no lock |
| G5 | Login: a refusal keeps "Or wait to type your password." at its end | live | `screen` |
| G6 | Login: on low outputs the list of people hangs over the lower edge and a refusal lifts the session button over the upper; a long name leaves the window (**the last in Blood too**) | live | `screen/pick.rs` |
| G7 | Login: on tall outputs the people start in the wrong place; the caret is not painted again when a power button goes | live | `screen` |
| G8 | Login: `login --session` reads desktop files less strictly than the list; the help of `session` leaves out `--journal` | read; live | `login.rs`, `cli.rs` |
| G9 | Lock: after "The password could not be checked. Try again." or a closed account's words, a letter typed and erased has it say "That password didn't work. Try again.", though none was refused | read | `scootlock/src/view.rs`, `auth/policy.rs` |
| G10 | Login: while a password is checked, "Other..." and then a session: that person gets the session, and it is remembered as theirs; a pick for someone else takes theirs away | read | `screen/flow.rs`, `who` and `choose_session` |
| G11 | Login: pick someone while another is asked, and type their password before greetd lets go: it shows in clear as a name, and Enter sends it to greetd as one. The end of a password that greetd's error cuts short lands there too | read | `screen/flow.rs`: the field goes by the stage |
| G12 | Login: Escape, Shift+Tab or, after a typed name, "Other..." before greetd asks: the next name is behind dots, and is lost or goes out as the password of whoever was named before | read | the same |
| G13 | Login: greetd hangs up for the third time while a password is typed: the name is taken away, and the end of the password shows in clear as a name; Enter sends it as one | read | `screen/flow.rs`, `offline` and `drop_name` |
| G14 | Login: a visible question comes while a password is typed ahead: the end of it shows in clear, goes out as the answer, and is read out by a screen reader | read | `screen/flow.rs`, `Next::Ask`: only the beginning is wiped |

## scootbg

| # | What a user notices | Seen | Where |
|---|---|---|---|
| W1 | Transitions run at some 30 frames a second | live | the frame callback is asked for after the commit |
| W2 | A transition whose next picture is late is dropped and the picture jumps in | live | |
| W3 | Damaged progressive JPEGs are shown as garbage | live | decoder |
| W4 | Wallpapers of cleared workspaces stay in memory for ever | live | |
| W5 | An animation is decoded whole to show its first frame | live | |
| W6 | A section that names a missing workspace picture is answered with "ok" | live | |
| W7 | Without a cache folder every section is faulted, also one without a URL | live | |
| W8 | A plain `set` or `clear` made after a workspace got its own wallpaper covers that one, until the daemon starts again: then the workspace's own is back | live | `state/format.rs`: the file keeps no order between the two |
| W9 | Some unusual lossless WebPs show wrong colors: of 40 that a test writer made at random, 27 were read otherwise than by Blood, Apple's decoder and Blood's image library, which agree; the ten pictures of usual encoders that were tried were the same | live | the crate `image-webp` 0.2.4; why was not found |

## The shortcuts portal

| # | What a user notices | Seen | Where |
|---|---|---|---|
| P1 | A bind that fails half way leaves the shortcuts before it registered; an app whose last shortcut goes is not told | live | |
| P2 | It says `ShortcutsChanged` again and again: 626 times where 151 were news | live | |
| P3 | It stands still for up to 5 s a request while `scoot` is silent | read | |
| P4 | A second `BindShortcuts` forgets what the first bound; any failure to get the bus name is "taken" | read | |

## The site, wrong for both programs

A click opens the bar's looks popup only with a binding (`modules.md`); `scootbar msg set` checks the length of a bare
text only; `scootnotify` draws no links in the accent color. `renderer.backend = "auto"`, the default, is told as
refused when a reload finds it written out (`backends.md`), and `animation.duration_ms = -1` refuses the whole file, though the page
says that it is taken as 0 (`configure.md`). The defaults of `--margin`, `--padding` and `--spacing` in `scootbar/cli.md` are those of a `bar.toml` without them; the
bar without any file has others. `desktop.audio.dumpPackage` reads as `desktop.audio.osd.dumpPackage` (`desktop/sound.md`). In the table of `--json`
documents (`looks/index.md`), `next`, `prev`, `random` and `sync` say no `wallpaper` and no `preview`; every document of `auto` has `notes`, and
with `portal` it has `path` in place of `timer`. `fonts.nix` takes one attribute path of up to eight parts, not up to eight paths
(`reference/look-format.md`). `bench/pages/pages.py` does what the pages say; what they have wrong is in its
`wrong-pages.txt`.
