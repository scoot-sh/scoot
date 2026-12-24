# What makes the Blood compositor a session

Settings, key bindings, window rules, the clipboard, input methods, screen capture,
more than one output and the lock. All of it ran headless, against a Rust scoot
beside it. `--tty` was never run (`SCREENS.md`), so this cannot replace a session yet.

| Files in `scoot/` | What |
| --- | --- |
| `options`, `bind`, `rules`, `reload` | the config file, bindings, window rules, live reload |
| `obey`, `report`, `desk`, `steps` | control socket: actions, answers, who waits; wheel steps |
| `clip`, `drag` | clipboard, primary selection, data-control; drag and drop |
| `idle`, `cursor`, `../scoot-cursor` | who hears of idleness; the pointer by name or theme |
| `capture`, `ime` | pictures for clients; input methods and their popup |
| `outputs` | outputs that come, go and change scale |
| `guard`, `lock`, `locker`, `power` | the lock's rules, its surfaces, its process; outputs off and on |

## What is proven, and how

- **The control socket**: 147 requests, 3 answers differ: `looks` and `look_apply`
  are not built, and nonsense is refused in other words.
- **Settings**: 129 config files, 0 differ in what is taken, reported, refused and
  bound. Of 2,969 randomly damaged ones (two seeds) 0 differ; Rust against itself, one seed: 0. An
  earlier run with another seed had 10 that did: a new line inside an inline table,
  which this reader takes and Rust's refuses. 70 key presses do the same.
- **Protocols**: `bench/compositor-talk.py` plays 29 scenes to both and compares every
  event. All are the same but for the differences each scene prints with "but".
- **The lock**: `guard` is a pure core, and `pkg/verify` walks every order of
  lockers that come, draw, crash, unlock and are replaced, and of outputs that come,
  go and never answer. Only who locked it opens it; a crash leaves it shut; nobody
  hears "locked" while something of the session is on a screen that answers.
- **One locker in both compositors** (`lock-hosts.sh`): 25 scenes, the same words, and
  all 62 pictures the same to the pixel. Idle lock, dark screens and a dead locker
  (`lock-auto.sh`): the same. A checker that misbehaves (`lock-faults.sh`): 19 of 19 with
  each of two pretended checkers. **Real PAM was never used.**
- **Pictures** after all this: 35 of 35 headless, 32 of 32 nested, 0 pixels differ;
  110 of 110 answers.
- **Hostile clients**: every request with wrong objects, sizes and orders, and random
  walks of several clients, in the tests. They end only their own client.
- **195 tests** here, and all pass with the software GPU too. **Planted bugs**: 38 for
  these parts (`session-bugs.txt`), 60 and 34 older ones. All 132 are noticed now. In the
  first round 8 of the new were not, in the second 3, and 1 of the old; that gave new
  tests and one fix.

## What it costs

Rust does more (looks, animation, 11 more protocols), so not all of this is the
language. Three rounds, processor time in ms (`compositor-cpu.sh`), load 5 to 7:

| | Rust | Blood |
| --- | --- | --- |
| Start | 44 to 47 | 12 to 13 |
| 300 lines in foot | 287 to 348 | 109 to 110 |
| Idle | 29 to 109 | 17 to 23 |
| 100 pointer moves | 24 to 28 | 11 to 17 |
| 50 questions | 9 to 12 | 4 to 8 |
| 20 screenshots | 242 to 270 | 135 to 168 |
| 40 changes of scale | 1,403 to 1,492 | 370 to 427 |
| Memory (PSS) | 24 to 29 MB | 8.8 MB |
| Program file | 11.4 MB | 2.2 MB |

| Blood builds | Time |
| --- | --- |
| Release after an edit | 3.7 to 4.4 s |
| `blood check` after an edit | 1.8 to 2.0 s |
| Tests after an edit, built and run | 5.6 to 6.2 s |

**Not timed**: a clean build of this version (35 s before the settings and the lock),
and any build of the Rust compositor, whose folder does not fit on the VM's disk.
**Where Blood does not win**: drawing all the pointer pictures takes 4.7 s against
4.4 s.

## What Blood made better

- **The lock is one small state** (open, closing, closed) with its keeper inside, and
  its orders are walked. In Rust it is spread over the compositor's state.
- **A locker that never draws** is waited for one second. Rust, with two outputs,
  waits without end.
- **Exhaustive `match`** made each new kind of surface, source and alarm name its place
  in stacking, focus, idleness and drawing before it compiled.
- **A setting this scoot cannot do yet is named** in the log and in the answer to a
  reload.
- **States are told once**: Rust often says the same configure, scale or output twice.

## Still shaped like Rust, or missing

- **11 of Rust's 40 protocols**: `wp_alpha_modifier`, `wp_content_type`,
  `wp_presentation`, `wp_single_pixel_buffer`, `xdg_activation`, `xdg_wm_dialog`,
  `zwlr_gamma_control`, `zwlr_output_manager`, `zwp_linux_dmabuf`,
  `zwp_pointer_constraints`, `zwp_relative_pointer`.
- Looks, animation, XWayland. Moving and resizing floating windows by their own frame.
- The GPU draws only one output.
- Settings without effect yet are the ones the log names.
- Drag icons are not drawn (nor in Rust).
- `World` is still one large value that many files may change.

**What `--tty` needs for several outputs**: one `Monitor`, `swap`, `pace` and controller for
each connector, where `tty` has one of each; `World.add_output` and `remove_output` called
when one is plugged; names from the connectors (the first is still "headless" for
clients). The painter has a sheet for each output already. **For input settings**:
libinput's device calls in `seatd`, and the `[input]` keys that are now only named as without
effect. **For power**: DPMS; a dark output keeps its last picture.

## Differences on purpose, or not worth it

An input method's popup stands beside the caret, not on it, and only while somebody
types. A drag may start after a button was held for 10 s. A locker that was refused
and still draws is not cut off. After a change of scale the pointer keeps its pixel.
The keymap is a byte longer.

## Found on the Rust side

None fixed. Most showed up side by side; 2, 3, 8, 11 and 12 have no saved run beside them,
so check those before acting on them:

1. Lock surfaces are never told which output they are on. A destroyed one keeps keyboard
   and pointer until the unlock.
2. `wl_data_source.target` is never sent; `cancelled` goes to sources that are gone. A
   drag is dropped on who did not accept it.
3. A data device made while its client has the keyboard hears nothing of the clipboard.
4. A second input method: "unavailable" goes to the first one.
5. An input method's popup is placed over the line it is for.
6. When a keyboard grab ends, the window is not told of the modifiers.
7. A change of one output's scale tells everything about every output again.
8. Two idle inhibitors on a surface: destroying one releases both.
9. A window rule's `size` with three numbers is taken in silence.
10. A reload reports `column_widths` as changed when it is not, and is silent when a
    clamp moves `default_column_width`.
11. `wait_idle` ends its connection.
12. Themed pointers are squeezed without moving their hot spot, and `XDG_DATA_HOME` is
    searched without `/icons`.

By reading only: with two outputs, a locker that never draws is waited for without end;
records of unplugged outputs are kept for ever; a client that offers endless
types can overfill another client's queue.
