# The bar's popups, tooltips and toasts in Blood

Everything `scootbar` opens beside the bar itself. The Rust bar is untouched.

## Parts

New files in `scootbar/`:

| File | What it does |
|---|---|
| `sheet` | what a popup shows: rows of words, a face and what a press does |
| `sheet_plan`, `sheet_hand` | where rows are; keys, pointer, wheel and sliders |
| `slide` | coming, staying, going, by the clock |
| `tip` | when a tooltip shows, and how its text breaks |
| `toast`, `network_join`, `style_motion` | a toast's words; joining a network; the motion settings |
| `sheets` | which module has which popup: one `match` that must name them all |
| `sheet_paint` | draws a sheet in bands of 48 KB, with colors from one struct, `Dress` |
| `pops`, `link_draw` | the surfaces: grabs, buffers, frames, damage |
| `popups` | ties these to the bar |

Volume, microphone, network, power and the tray have popups. The bell asks
scootnotify for its center, as before.

Nothing new in `scootui`. In `scootkit/depth.blood`, `lay` and `outline` now paint the
whole part of a row at once.

## Checks

In the VM, from `blood/`:

    cd scootbar && blood test . --timeout 60
    python3 bench/popups.py OUT RUST_BAR BLOOD_BAR SCOOT [SCENE...]
    python3 bench/popup-plants.py COPY_OF_BLOOD
    python3 bench/popup-costs.py OUT RUST_BAR BLOOD_BAR SCOOT OLD_BLOOD_BAR

- **Every order of events**: a compositor played in the tests judges each request
  through 240 random runs of 80 steps. A popup painted row by row is the same pixels
  as one painted whole.
- **No allocation** when a row lights up in a warm popup, and **no frame** when
  nothing moves or motion is off. Buffers are unmapped on closing.
- **Planted bugs**: 61, all seen by a test, 8 of them in the wire. The first round
  missed 13; tests were added. `popups` has none planted: only the scenes run it.
- **Side by side**: 17 scenes at scale 1, 1.5 and 2, with a pretended sound server,
  logind and tray, against the Rust bar of eb2856898. Every bar is checked to be alive
  at each picture, and Rust runs twice.

| Scenes | Pictures | The same | Only corners (7) | Other faults of Rust |
|---|---:|---:|---:|---:|
| the usual 7, no look | 597 | 494 | 60 | 43 |
| the same in afterglow | 597 | 254 | 317 | 26 |
| the same in linen | 597 | 254 | 317 | 26 |
| 9 odd ones, no look | 558 | 530 | 0 | 28 |
| a click all along the slider | 42 | 42 | 0 | 0 |
| icons at 41 sizes, no look and linen | 246 | 246 | 0 | 0 |

Every picture that differs was sorted, by where it differs and by what the bar says
(`msg query`) at that step. By the numbers of the faults below:

| Fault | No look | Afterglow | Linen | How it shows that Rust is wrong |
|---|---:|---:|---:|---|
| 1 | 35 | 6 | 6 | at 1.5 Rust says and does other things than Rust at 1 and at 2; Blood the same at all three |
| 2 | 8 | 6 | 6 | at 1 the popup stands under its module in both, at 1.5 and 2 only in Blood |
| 3 | 15 | 3 | 3 | "..." stands where the program has said that its menu is empty |
| 4 | 1 | 0 | 0 | Rust differs from itself, by the same pixel |
| 5 | 12 | 6 | 6 | the popup or tooltip is gone after a reload that changed only the shadow or margin |
| 6 | 0 | 5 | 5 | the first row under the pointer is not lit, or a click on it closes the popup, at 2 only |
| 7 | 60 | 317 | 317 | the shadow breaks off in the squares of the round corners; most plain where a toast lies on a popup |

One was a fault of Blood: a pixel of an icon by 1 of 255, for the sums ran in another
order. `scootkit/area.blood` now adds in Rust's order; the scene `icons` keeps it so.

**The `looks` popup** (`popup_look_scene.py`, with `LOOKS` and `WEAR`): two looks, 35 looks with
odd names over several pages, looks that come and go while it is open, no `scoot` to start and no
looks at all; pointer, keys and the control socket. 90 pictures at the three scales: 63 the
same, 24 differ only in the corners of the popup (fault 7, by 7 of 255 at most) and 3 as said below.
What is started is the same. Rust forgets on `reload --look` that the pointer is on the module
(3 pictures), and `msg query` no longer lists the looks until the popup is opened again.

Not tried: a real sound server, logind or tray program. **The network popup was not
compared with Rust yet**; only unit tests cover it. `bench/wifi.sh` is written for that:
made-up radios (`mac80211_hwsim`) in network namespaces, an open and a secured
network, a wrong password, one that falls silent. It never came as far as a bar. Its first run left
a folder in the test machine's `/sys` that stops new radios until the machine restarts;
the script now removes radios in another order, which is untested.

### What differs from Rust

- **Rust's faults** 1 to 7 below.
- **A new shadow or margin while a popup is open**: Rust makes the bar's surface again
  and closes the popup. Blood keeps the bar and moves the popup with it.
- **Round corners with a shadow or seen through**: Rust leaves the shadow out in their
  squares, which shows on a light ground. Blood draws it on (`trim` in `sheet_paint`).
- **The log and an error**: no "no sound server" line, and the list of modules in the
  error for an unknown one has another order and no `looks`.

## Measured

Second VM (aarch64, 6 cores), Blood 0.0.22, with others at work: load 3.5 to 8. The bars
ran in turns: medians of nine rounds, done twice. Builds are medians of three for Blood
and one run for Rust, both without any shared cache.

| | Rust | Blood |
|---|---|---|
| memory of its own (PSS), popups never opened | 3870 to 3944 KB | 2343 to 2348 KB |
| with one open | 3944 to 3991 KB | 2421 to 2426 KB |
| closed; the same after 41 times | 3901 to 3961 KB | 2386 to 2392 KB |
| pointer onto another row | 34 to 50 µs | 11 to 14 µs |
| pointer moved, nothing changes | 7 to 17 µs | 3 µs |
| open and close | 191 to 213 µs | 196 to 220 µs |
| open and still for 3 s: time, wakeups | 0, 0 | 0, 0 |
| release build from nothing | 51.7 s (80 s of processor) | 3.5 s (8.4 s) |
| release after an edit | 39.1 s (38 s) | 0.7 s (0.8 s) |
| tests from nothing, built and run | 48 s (79 s) | 5.7 s (13 s), 272 tests |
| tests after an edit, built and run | 33 s (29 s) | 2.2 s (4.7 s) |
| binary | 3.54 MB | 2.10 MB |

Before the popups the Blood bar held 2341 to 2347 KB, so popups never opened cost
nothing. After the first one closes, about 45 KB stay. What holds
them was not looked into; they do not grow.

**Where Blood does not win:** opening and closing costs about the same. It took five
messages where Rust sends three; now three (next section). That saved less time than the
noise: 281 to 283 µs after, 299 to 318 before, Rust 295 to 374, at a load of 13 to 21.

Rust has some 1500 tests, and some start daemons and wait for them, so the test rows are
not for the same work. Rust's `fast-release` profile was not measured here.

## One message a turn

`scootkit/wire.blood` used to send what waited, then the request with its descriptor, then
the rest. Now a descriptor is given to the wire, which sends it with the turn and closes
it. One that is only lent is still sent at once, in one message with what waited. At most
8 go with a message; a compositor lets 28 wait. Nothing awaited is held back: every app
flushes before it sleeps, as it had to for the commit that follows a buffer.

A test sends random requests and descriptors over a socket that keeps messages apart: the
bytes, the order, no descriptor after its request, and the fewest messages possible.
Another has a slow reader and a full socket: no descriptor goes twice.

Writes to the compositor, counted by `bench/writes.py`:

| | Rust | before | now |
|---|---|---|---|
| bar: starts | 5 | 8 | 5 |
| bar: a popup opened and closed | 3 | 5 | 3 |
| bar: the volume changed | 1 | 1 | 1 |
| launcher: starts | 6 | 6 | 4 |
| launcher: a letter typed | 1 | 1.2 | 1 |
| notifications: a card comes | 2.5 | 4.2 | 2.5 |
| wallpaper: starts; another color | 4; 1 | 4; 1 | 4; 1 |
| wallpaper: another picture | 1.8 | 2 | 2 |
| lock: starts | not counted | 20 | 14 |
| lock: a letter typed | not counted | 7.5 | 7.3 |

## What Blood made different

- A popup that changes keeps its surface, its lit row and its pressed button at any
  scale. Rust loses them at 1.5.
- Popup, tooltip and toast are one kind of surface with one enum of states, so one test
  covers every order of the three.
- A module added without deciding on its popup does not compile.
- Half the processor time or less for a pointer moving over rows.
- What a popup is, how it moves and when a tooltip shows need no effect at all; time comes
  in as a number. Nothing in them is there only for tests.
- Rust's trait methods and `popup` feature flag are left out: here the popups are data.
- A descriptor given to the wire is a linear value: the caller cannot close it again or
  forget it. Ending such a request needs no effect and cannot fail.
- A press is an enum that holds its row, value or menu entry, so there is no index to
  look up later that may have gone stale.

## Still shaped like Rust, or missing

- Placement limits (rows, letters, lines) are numbers taken from Rust.
- `Pop` has three flags, `ready`, `waits` and `dirty`, where one enum could say which
  of them can be true together. The played compositor covers their orders.
- `popups` is written on the whole `Bar` with all its effects. A core that says what to
  open and close, as `tip` does, would let its orders be tested, too.
- The motion settings are read by hand in `style_motion`, not made from their type.

## Found in the Rust bar

Seen in the scenes:

1. **A popup is made again whenever its content changes at a fractional scale**: its size
   is compared in device pixels. The row under the pointer goes dark, and the next
   click closes the popup.
2. **At scale 1.5 and 2 a popup made again by a reload stands too far left.**
3. **An empty tray menu leaves "..." standing**: an answer that changes nothing does not
   count as news.
4. **Motion can end a pixel short.** It depends on when the last frame comes: Rust differs
   from itself in this.
5. **A reload that changes the shadow or margin closes the popup.**
6. **The popup's input region is given in device pixels.** At scale 2 in a look with a
   shadow the first row does not light up, and a click on it closes the popup.
7. **The corners of a popup with a shadow or opacity are cut to an opaque frame.**

Read in the code only:

8. A size the compositor chose is taken without the room for the shadow.
