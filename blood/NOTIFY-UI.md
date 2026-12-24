# The notification daemon's screen in Blood

`NOTIFY.md` is about the daemon behind it. This is what `blood/scootnotify` shows.

## What is there

| Files | What they do |
|---|---|
| `screen`, `paint`, `shown`, `wear`, `art`, `tones` | the cards: text with its markup, icons and image data, buttons, progress, urgency, stacks and the deck |
| `motion`, `grip`, `aim` | cards that come, move and leave; hover, clicks, a card pulled aside |
| `pane`, `panel`, `panel_paint`, `drawer`, `nav`, `glide`, `stow` | the center: history by app, do-not-disturb, folding, scrolling, keyboard and pointer |
| `toast`, `toaster`, `bells`, `marker` | toasts, the bar's bell the center hangs under, the mark on a notification's window |
| `look` | `look/notify.toml` over `notify.toml`, on `reload` too |

Shared by every app now: panels, washes, rings, rows and switches, icon themes, font
families in bold and italic, laying many pixels at once, and giving drawing memory
back (`scootui/draw`), token and output requests (`scootui/asks`), icon fitting
(`scootkit/shrink`). The event loop is `scootkit.turn` with sources as an enum.

Rust has no inline reply, so there is none here.

## Proven

All in a headless scoot with a bus of its own. "Control" is Rust against itself.

| Check | Result |
|---|---|
| Cards, 13 pictures each (`notify-look.sh`), scales 1, 1.5, 2 | every pixel the same; control at 1 and 1.5 the same |
| Cards in five looks, at 1, 1.5 or 2 | the same, but for one picture in each of the two runs with a deck: Rust's bug 2 below |
| Center, 37 scenes (`notify-center.sh`), scales 1, 1.5, 2 | same places, keys and bus messages; pixels differ where Rust's bug 3 is. With that bug copied into a build for the purpose: 37 of 37 the same at 1; at 1.5 and 2 27 the same and 10 off by one level in 4 to 28 pixels. Control the same |
| Toasts, bell, marks (`notify-around.sh`), scale 1 | 10 of 12 the same, two differ in one tile (bug 3); control the same. At 1.5 and 2 Rust's bugs 5 and 6 show |
| Clicks and drags (`notify-hands.sh`), scales 1 and 1.5 | same steps, bus messages and events |
| The daemon from outside (`notify.sh`) | 48 of 74 files the same. The rest: words of config and connection errors, when `outputs` and `layout` are asked, no first `highlight-window` that clears nothing, order of bus messages in 3 files |
| Planted bugs | `notify-bugs.txt` has 66, the 29 for the screen all caught, 8 of them only after new tests; 11 more in `lay` and `release`, all caught |
| `notify-soak.sh`: cards, quiet times, pointer and center under load | 72 of 72 sessions lived, 18 of them the final build |

Tests walk the center's model, moving cards, the bell and toasts; a warm card and a warm
center paint without memory (`@budget(max_heap_allocs: 0)`).

**One crash of mine, found while measuring.** Giving memory back freed a buffer first
and wiped its pages after: Blood ends a value at its last use, and an address taken
from it is no use. It killed 4 of 30 sessions under load. The soak script stays, since
no unit test can see this. Whoever calls `address_of` must use the buffer afterwards.

## Measured

`notify-draw-cost.sh`, medians of 3 rounds, shared VM, load 0.4 to 6. CPU is of all threads.

| | still, scale 1: Rust / Blood | moving, scale 1 | moving, scale 1.5 |
|---|---|---|---|
| card that comes and goes | 1.70 / 1.19 ms | 4.78 / 2.57 ms | 9.07 / 5.11 ms |
| one after 6 quiet seconds | **1.81 / 2.12 ms** | 6.56 / 5.03 ms | 10.5 / 7.6 ms |
| pointer moved over cards | 110 / 63 us | 125 / 66 us | 211 / 112 us |
| center opened and closed | **4.02 / 4.47 ms** | 13.0 / 10.5 ms | 20.8 / 19.4 ms, within the noise |
| memory (PSS) after start | 2.59 / 2.01 MB | 2.53 / 1.98 MB | 2.59 / 2.01 MB |
| at rest after 60 cards | 2.92 / 2.17 MB | 2.84 / 2.16 MB | 2.99 / 2.28 MB |
| three cards | 3.89 / 2.91 MB | 3.41 / 2.92 MB | 4.42 / 3.03 MB |
| center open | 7.14 / 3.85 MB | 12.2 / 4.5 MB | 13.6 / 6.1 MB |
| at rest after the center | 5.29 / 2.35 MB | 5.12 / 2.43 MB | 5.30 / 2.47 MB |

Bold is where Blood loses: about 10% on opening the center without motion, and the first
card after a quiet time without motion, since the font is let go after 5 s.

| | Rust | Blood |
|---|---|---|
| clean release build | 107 s (load 8, earlier session) | 22.7 s (load 2) |
| release build after an edit | 133 to 148 s (load 31, earlier session) | 5.2 to 5.3 s |
| tests, first run / after an edit | not measured | 13.3 s / 6.0 to 6.5 s |
| binary | 2.36 MB | 2.03 MB |

The two sides of the build rows were not timed at the same load, so the ratio is not exact.

## What Blood made better

- One place says where everything is, for painting, pointer and keyboard alike.
- What moves is painted once and then only laid down; a frame repaints only what changed.
- Nothing is lost at the edge of the scrolled center; toasts are sharp at every scale.
- Memory goes back to the system when a card or the center goes.

## Still shaped like Rust or missing

- A frosted look gets a plain fill. `reduce transparency` from the desktop is not followed.
- A refused toast is only warned about in the journal.
- `look.blood` reads the look by itself. `scoot_look.Follower` (`LOOKS.md`) was not on this
  branch; it should take its place, and brings fades between looks.
- Not tested: a real session or GPU screen, a screen reader, hot-plugged outputs, the
  configured output's name, and the idle pause against a real compositor.
- The entrance's frames in between are not compared with Rust, only how it ends.

## Bugs found in Rust

1. A deck's `stack.input` never reaches the input region: the sheets behind do not fan it
   out, and the gaps between fanned cards collapse it.
2. At the bottom edge, a deck that fans out under a still pointer hovers the wrong card.
3. In the center, whatever does not fit the scrolled window whole loses its wash, edge
   light, dot, buttons and glow. The first tile never glows, and at 1.5 rounding does it to
   blocks that are wholly there (`center/render.rs`, `whole`).
4. A card covered by newer ones before it was ever drawn counts as seen.
5. A toast's level bar ignores the shadow's room and lies over the words.
6. Toasts are drawn at scale 1 and stretched: blurred at 1.5 and 2.
