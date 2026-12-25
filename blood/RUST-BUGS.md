# Faults found in the Rust programs

Found while writing the same programs in Blood. None is fixed in Rust, and Blood has none of them
unless the row says so.

**Which Rust.** The programs that ran were built from 3f73909c6 or eb2856898, whose `crates/` are the
same. From there to d82fd926c (24 December 2026) main changed 15 files outside its tests, and none of
the places below: locks are now let go before their file is closed, the notifier dials a bar that
restarts, and a timed preview holds the lock over its way back.

**Seen**: `live` happened in a run; `read` stands in the code and nobody made it happen. **+** means that the place
was read again at d82fd926c and is still so. How a run was made is in Git: the reports the rows come from were last
in e1c2ab9c6, as `blood/*.md`.

## The worst first

| What a user notices | Seen | Where |
|---|---|---|
| **The session ends, with all windows.** With `[virtual_input]` on, any program that sends a keymap file shorter than it says ends `scoot` by SIGBUS | live + | `compositor/virtual_input.rs`, `upload_keymap`: the client's file is mapped |
| **The desktop stands still for up to 10 s** when a program hands over a picture that its GPU has not finished (CPU renderer): nobody else is answered meanwhile | live + | Smithay `renderer/pixman/mod.rs`, `sync_plane` |
| **The desktop stands still until Xwayland is killed**, when Xwayland freezes or does not answer. One that announces an answer of 15 GB ends `scoot` | live + | Smithay `xwayland/xwm`: 18 places that wait for a reply |
| **`scoot` does not start**: an unknown `XKB_DEFAULT_LAYOUT` is a panic with a core dump, not a message | live + | `compositor/state.rs`, `.expect("a keymap for the default layout")` |
| **`scoot` never gets ready** when a GPU library hangs while it is loaded (`--renderer gpu`): the trial asks libEGL only, which hands on to the others | live | `compositor/render` |
| **A screen stays black for good** after one answer of the card is lost, until it is plugged anew; and one that refuses its best size stays dark | live, pretended card | `compositor/tty` |
| **Locked with no way in**: when PAM cannot start, that shows only after the first Enter, in a session already shut. When the thread that asks PAM ends, the locker exits and leaves the session locked with no field to type in | read + | `scootlock/src/auth/worker.rs` `died`, `lock/app.rs` `LEFT_LOCKED` |
| **`lock --wait` never answers** with two or more screens, when the locker has a surface on each and does not draw on one | read + | `compositor/session_lock.rs`, `output_blocks_confirm` |
| **A second `scoot` takes the control socket of the first**, which nobody can reach from then on | live + | `compositor/ipc/listener.rs`, `stage`: renamed over whatever is there |
| **All memory goes** when `config.toml` is a link to something without an end, such as `/dev/zero` | live + | `compositor/config.rs`: `read_to_string` without a limit |
| **The machine sleeps unlocked** when `swayidle` is late: nothing in `scoot` holds the sleep until it is locked | read | no such code |
| **A volume change goes to the wrong device** when the default one changes while it waits; a mute that comes meanwhile replaces it | read + | `scootbar/src/modules/volume/mod.rs`, `Queued` holds no device, and is one slot |
| **Tray, media, bluetooth and the power menu stay empty until the bar is restarted**, when the bus's socket was there before anyone listened on it | live + | `scoot-dbus/src/link.rs`, `wait`: no retry for a path |

## scoot

### Keyboard, pointer and remote control

| What a user notices | Seen | Where |
|---|---|---|
| Programs panic (exit 101 or 134) on an argument that is not UTF-8: `scoot`, also `--config`, `scoot msg`, `scootlaunch`, `scootlock`, `scootnotify`, the portal | live for `scoot` and `scootlaunch`, read for the others + | `std::env::args()` in each `main.rs` |
| A remote key stays down until its device is gone, when the program changes its keymap while the key is held | live | `compositor/virtual_input.rs` |
| While `scoot msg` holds a button, a click of a remote device presses it again and lifts it | live | the same |
| Keys that an input method gives back through its own keyboard come back to it and never reach the application | live | `compositor/virtual_input.rs`, `input_method.rs` |
| 260 KB of keymap includes stop everything for 0.8 s | live | `compositor/virtual_input.rs` |
| `wtype Hello` types `hello`. **Blood does the same** | live | clients get the compositor's keymap only |
| `scoot msg type` refuses `…` and `ẞ` on a German keyboard and `#` on a Russian one | live | it tries one key and one of the sign's two numbers |
| On a Russian or Greek layout the built-in key bindings are dead | live | `compositor/keybindings.rs` |
| The lights of num, caps and scroll lock are never lit | live, pretended card | `compositor/tty` |
| A window or card that comes up under a pointer at rest is often not told of it: it lights up only when the pointer moves (missed 50 of 64 times, with either notifier; Blood 0 of 64) | live | the pointer's focus |
| A pointer that a game holds stays held after the user leaves the workspace | live | `compositor/relative_pointer.rs` |
| A swipe that begins while columns slide makes them jump | live | `compositor/gesture.rs` |
| A drag is dropped on a program that did not accept it; the program that offers is never told a `target` | live, no run kept | `compositor/selection.rs` |
| A tablet's vendor and product are swapped, and one that was there first is announced only when a pen comes near | live, pretended device | Smithay; `compositor/tablet.rs` |
| Under `--nested`, a host whose seat is older than version 5 never passes on scrolling | read | `compositor/nested_dispatch.rs` |
| When a keyboard grab ends, the window is not told of the modifiers | live | `compositor/input_method.rs` |

### Screens

| What a user notices | Seen | Where |
|---|---|---|
| It still flips and turns off screens after the seat was given to somebody else | live, pretended card | `compositor/tty` |
| After a switch to another session, a window's own plane lies over the next one's screen (3 of 3) | live, pretended card | Smithay's DRM compositor |
| A refused frame is shown only once there is other news | live, pretended card | `compositor/tty` |
| With a 60 Hz and a 30 Hz screen, both busy, the first gets 40 to 60 frames in two seconds (Blood: 80 to 120) | live, pretended card | the same |
| Programs are told 60 Hz and the time of the event loop, whatever the screen (`wp_presentation`) | live | `compositor/presentation_time.rs` |
| `wl_output` says 60 Hz for every mode. **Blood does the same** | live | `compositor/outputs.rs` |
| Ended by SIGTERM it leaves the seat and devices open; headless, its look folder, socket and lock stay | live | no handler for it |
| Under `--nested`, a host window that goes to another size and back within one frame keeps the wrong one | read | `compositor/nested.rs`, `pending_resize` |
| One output's new scale tells every program everything about all outputs again | live | `compositor/output_scale.rs` |
| What was known of unplugged outputs is kept for ever | read | `compositor/reconnect.rs` |

### Pictures

| What a user notices | Seen | Where |
|---|---|---|
| With the GPU renderer, a picture still being drawn by its program is shown half drawn. With an NV12 picture in several files it waits for the first only | live | `compositor/dmabuf.rs` |
| With the CPU renderer, pictures that say they are upside down are shown so (`Y_INVERT`) | live | Smithay's pixman renderer |
| The GPU renderer answers `created` for a pipe, a socket or a folder in place of a buffer | live | `compositor/dmabuf.rs` |
| No check that a row fits its stride on the CPU | read | the same |
| A rotated buffer with a viewport shows the wrong part | live | Smithay `renderer/element/surface.rs:367` |
| At a fractional scale the output has two sizes: 854x534 for the layout, 853x533 for programs | live | `compositor/output_scale.rs:215` |
| A popup across the left edge is not told its output | live | not looked into |
| A panel fixed to both edges is stretched, not centered. **Blood does the same** | live | Smithay |
| After a change of look, round frames are up to 95 levels off until rebuilt | live | `recolor_strips` |
| A window of a slow program does not fade in: the fade is timed from when it was made | read | `compositor/animation.rs` |
| Themed pointers are squeezed without moving their hot spot; themes under `XDG_DATA_HOME` are looked for without `/icons` | read | `compositor/cursor/theme.rs` |
| Headless, every change draws the whole output again | live | by design |
| X programs do not start under Ubuntu 24.04's Xwayland where there is no `/dev/dri`: dma-bufs are announced for device 0. **Blood does the same** | live | `compositor/dmabuf.rs` |

### X programs

| What a user notices | Seen | Where |
|---|---|---|
| A program with 400 windows or 600 menus holds up everybody for seconds | live | `compositor/xwayland`, Smithay |
| When Xwayland exits at once, a core stays busy | live | the same |
| `_NET_CLIENT_LIST_STACKING` lists each window twice; copied types list `TEXT` three times | live | Smithay |
| A window that draws its own shadow gets the tile's size without it. **Blood does the same** | live | `_GTK_FRAME_EXTENTS` |
| X errors are logged for windows that are gone | live | |

### The session: lock, clipboard, settings, control socket

| What a user notices | Seen | Where |
|---|---|---|
| Lock surfaces are never told their output. One that is destroyed keeps keyboard and pointer until the unlock | live | `compositor/session_lock.rs`; its comments say so |
| If the locker dies, the screen stays plain red until somebody starts another from elsewhere | live | the same |
| A program that opens while it has the keyboard hears nothing of the clipboard | read | `compositor/selection.rs` |
| A second input method makes the first one "unavailable" | live | `compositor/input_method.rs` |
| An input method's popup covers the line it is for | live | the same |
| Two idle inhibitors on one window: the end of one releases both | read | `compositor/idle.rs`: a set, not a count |
| A program that offers endless clipboard types can overfill another's queue | read | `compositor/selection.rs` |
| A window rule's `size` with three numbers is taken in silence | live | `compositor/config.rs` |
| A reload names `column_widths` as changed when it is not, says with `--xwayland` each time that a restart is needed, and is silent when a limit moves `default_column_width` | live, the last read from the code | `compositor/reload.rs` |
| `wait_idle` and `reload --wait-wallpaper` end their connection | live, of the first no run kept | `compositor/ipc` |
| A reload that waits behind a wallpaper that then cannot start may sit out its 30 s | read | `compositor/ipc/reload_wait.rs` |
| When somebody subscribes, all who already did hear the present state again as if it had changed | live | `compositor/ipc` |
| Changing the look from the control socket hangs until its 120 s limit if the child prints more than a pipe holds (64 KB) | read + | `compositor/ipc/look_apply.rs`: read only once the child has ended |
| `scoot record` could repeat a picture without end if a stamp is from another clock; loses more pictures than Blood's when busy (42 against 55 a second) | read; live | `scoot/src/record.rs` |

## scoot-core

| What a user notices | Seen | Where |
|---|---|---|
| Nothing on a real screen: three sums can overflow with sizes near 2^31, which panics in debug builds and wraps in release. **Blood wraps too** | live, in a test | `arrange.rs`, `floating.rs`, `events.rs` |
| An output of negative size keeps that as its usable area. **Blood does the same** | live, in a test | `scoot-core` |

## scootctl and looks

| What a user notices | Seen | Where |
|---|---|---|
| `scoot look preview --capture --timeout` with a huge number panics, and the hidden `scoot` it started runs on for good | live + | `scootctl/src/look/preview.rs:354` |
| `scoot look install` hangs for ever on a pipe | live + | `scootctl/src/look/install.rs`, `collect_tar` |
| Changing the look takes 1.6 s, of which 0.08 is work | live + | `scootctl/src/look/bounded.rs:216` sleeps 50 ms at a time |
| `subscribe \| head -1` does not end. **Blood does the same** | read | `scootctl/src/msg.rs` |
| While `look watch` renders, the worn look is gone for moments; it says twice that it rendered | live | `scootctl/src/look/watch.rs` |
| `look save` leaves its folder behind when it fails, and ignores `[wallpaper]` without `[appearance]`; new and saved looks are not synced to the disk | live, the last read | `scootctl/src/look` |
| A look's file name over 100 bytes in a tar is cut and then refused; one that is not ASCII is installed with `?` in it | live | `install.rs` |
| `look export` leaves out hard-linked files without a word | live | `scootctl/src/look` |
| `look sync` fails when the bar refuses the ready-made render, instead of rendering afresh; refused variants stay in the cache | live | `sync.rs` |
| `look toolkit on` without a state folder complains about a lock | live | `scootctl/src/look` |
| Importing a base16 scheme refuses a quoted name with a doubled quote | live | `scoot-look` |
| Scratch folders are cleared by process id, also those of a live process in another container that shares `/tmp` | read | `scootctl/src/look` |
| The contrast check calls the gray nearest in lightness the worst wallpaper, not the one with least contrast. **Blood does the same** | live | `scoot-look` |
| Some long decimals lose their last digit | live | `serde_json` without `float_roundtrip` |
| `version`, `outputs`, `windows` ignore words after them. **Blood does the same** | live | `scootctl/src/msg.rs` |

## scoot-dbus

| What a user notices | Seen | Where |
|---|---|---|
| An answer over 1 MiB is dropped in silence; its caller waits until it gives up. The documentation of `Event::Dropped` says otherwise | read | `reply_return` |
| A screen reader that registers and asks at once is answered with what was there before | read | `atspi/bridge.rs`, `Serve::work` |

## scootbar

| What a user notices | Seen | Where |
|---|---|---|
| The network module says "offline" while online, when a VPN's route or one of two addresses goes; with two routes it shows the wrong one | live | `modules/network` |
| A click or the next pointer move closes or darkens an open popup, at a fractional scale, whenever its content changes | live | popup size compared in device pixels |
| At scale 2 in a look with a shadow, the first row of a popup does not light up and a click on it closes the popup | live | the input region is in device pixels |
| At scale 1.5 and 2 a popup stands too far left after a reload; a new shadow, margin or look closes it, and a look also takes the count off the bell | live | the popups |
| An empty tray menu shows "..." for ever | live | `modules/tray` |
| Tray icons that need attention vanish when they name no icon for it; an item of a program with two keeps its old title | live | `modules/tray/item.rs`, `watcher.rs` |
| New bluetooth devices do not appear, and those after a 9th adapter are lost | live, pretended BlueZ | `modules/bluetooth/session.rs` |
| A device and its battery can be taken for each other's answer | read | the same |
| Icons that are links are refused, so on NixOS none may be found | read | `modules/tray/theme.rs` |
| Programs with a tray item are not told when one of several items goes, or when the bar takes over as watcher | live | `modules/tray/watcher.rs` |
| The workspace dots are drawn at the bar's left edge, not where the module is | live | `draw_dots` ignores its `x` |
| A popup's shadow breaks off at its round corners; motion can end a pixel short | live | the popups |
| A look whose icon glyph meets the user's own picture for it is refused whole | live | `look` |
| All programs with words: letters that the font lacks are boxes, though a font that has them is installed: with DejaVu and Noto CJK every title in Japanese is. Only the bar can be told of another | live | `scootui/src/text.rs` |
| All programs with words: a variable CFF font of several parts is drawn with the routines of its first part, and the regions a part begins with are passed over. Noto CJK has neither | read | `ttf-parser` 0.25.1, `cff2.rs` |
| `scootbar msg invoke` without a module complains about `msg set`; two more hints name the wrong command | live | `cli` |

## scootlaunch

| What a user notices | Seen | Where |
|---|---|---|
| A program installed after its entry was kept stays hidden, and one that was removed stays in the list (`TryExec`) | live | `src/index.rs` |
| `--list --lenient` after `--list` leaves entries out | live | the same: the kept list does not know the option |
| Starts at the same moment lose counts: 17 of 24 | live | history |
| One killed while writing leaves `history.tmp.PID` | live | history |
| A failed start says "see stderr"; a shown error stays until something else happens | live | `src/spawn.rs`, `panel.rs` |
| When the panel gets shorter, old pixels stay below its corners | live | `panel.rs` |
| Started without a compositor it does not say where it looked | live | |
| The switcher shows fewer cards than there is room for at 1.5 | read | `switcher.rs` |
| An empty `XDG_CONFIG_HOME` gives a path in the current folder | read | |
| `a\\\\;b` in a list is read as an escaped semicolon. **Blood does the same** | read | |

## scootnotify

| What a user notices | Seen | Where |
|---|---|---|
| Do-not-disturb that is on at the start, by the hours, does not show in the bar's bell | read + | `daemon.rs` calls `feed.baseline` after `refresh_dnd`: it counts as told |
| Another program that gives the same name can replace or close a card | read | `model/store.rs` |
| The whole daemon waits up to 100 ms for a sender's process id | read | `origin.rs` |
| In the center, what does not fit the window whole loses its buttons, light and glow; at 1.5 also what fits | live | `center/render.rs`, `whole` |
| Fanned cards collapse when the pointer is in a gap; at the bottom edge the wrong one is lit | live | `stack.input` |
| Four wide buttons on a card without text run under its close button. **Blood does the same** | live | layout |
| A word that just fits goes to the next row if a space follows. **Blood does the same** | live | layout |
| A tab in a button's label is measured otherwise than it is cut | live | layout |
| A card covered before it was drawn counts as seen | live | |
| Toasts are blurred at 1.5 and 2; their level bar ignores the shadow | live | toast |
| The toast about a new look wears the old one; with a private look state nobody is told of a new look; after a change the center has no light around its tiles | live | look |
| After a reload that moves the corner, open cards stay and their frost does not; a card that moves away stays marked | live | popup |
| Restoring, an open card can be told closed; one replaced by a hidden one is never told closed; a body is read as markup twice | read | `model/store.rs` |
| Held notifications have no limit in rate; cards that expire together close in any order; the idle pause leaves out cards that come while idle | read | the same |

## scootlock and scootgreet

| What a user notices | Seen | Where |
|---|---|---|
| Lock: without a font it wakes for motion it does not draw | live | `scootlock/src/lock` |
| Login: "Other..." while greetd is asked, then a lost connection, and the login goes on, possibly with no name | live, pretended greetd | `screen/flow.rs`, `choose` |
| Login: a typed name, a pick while waiting, then Escape: the picked login stays in the field | live, pretended greetd | the same |
| Login: two seats that save at once can lose one's change | read | `state.rs`: no lock |
| Login: a refusal keeps "Or wait to type your password." at its end | live | `screen` |
| Login: on low outputs the list of people hangs over the lower edge and a refusal lifts the session button over the upper; a long name leaves the window (**the last in Blood too**) | live | `screen/pick.rs` |
| Login: on tall outputs the people start in the wrong place; the caret is not painted again when a power button goes | live | `screen` |
| Login: `login --session` reads desktop files less strictly than the list; the help of `session` leaves out `--journal` | read; live | `login.rs`, `cli.rs` |

## scootbg

| What a user notices | Seen | Where |
|---|---|---|
| Transitions run at some 30 frames a second | live | the frame callback is asked for after the commit |
| A transition whose next picture is late is dropped and the picture jumps in | live | |
| Damaged progressive JPEGs are shown as garbage | live | decoder |
| Wallpapers of cleared workspaces stay in memory for ever | live | |
| An animation is decoded whole to show its first frame | live | |
| A section that names a missing workspace picture is answered with "ok" | live | |
| Without a cache folder every section is faulted, also one without a URL | live | |

## The shortcuts portal

| What a user notices | Seen | Where |
|---|---|---|
| A bind that fails half way leaves the shortcuts before it registered; an app whose last shortcut goes is not told | live | |
| It says `ShortcutsChanged` again and again: 626 times where 151 were news | live | |
| It stands still for up to 5 s a request while `scoot` is silent | read | |
| A second `BindShortcuts` forgets what the first bound; any failure to get the bus name is "taken" | read | |

## The site, wrong for both programs

A click opens the bar's looks popup only with a binding (`modules.md`); `scootbar msg set` checks the length of a bare
text only; `scootnotify` draws no links in the accent color.
