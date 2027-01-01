# Does Blood look like Rust?

Every scene that has pictures was played with both programs on 25 December 2026 and compared pixel by pixel. Rust's
were built from eb2856898, Blood's from 437e26ca2; the notifier and the wallpaper were played again with their
repairs, 5b7e40f34 and 566c58ab2. Rust ran twice where the script can: what differs between two runs of it is no
finding. Numbers like B12 are rows of `RUST-BUGS.md`: there Blood is right and Rust is not.

**Open**: in looks at 1.5 and 2 the bar's pictures were sorted by a script, not seen. `hotplug` was played with a debug
build of Rust and `icons.sh` with a bar that has `icon-image`: all the same.

"0/12/0" is how many differ at scale 1, 1.5 and 2.

## Bar

| Scene (`popups.py`) | Pictures | Differ | Because |
|---|---|---|---|
| kept | 8 | 7/7/7 | B4 |
| volume, power, middles, buttons, keys | 35, 19, 12, 11, 17 | 0/12/0, 0/7/0, 0/6/0, 0/9/0, 0/1/0 | B2 |
| tray, menus | 25, 36 | 1/1/1, 4/4/4 | B5 |
| looks | 60 | 18/19/18 | B12 |
| looks_many | 14 | 6/6/6 | B12 |
| looks_few | 11 | 3/3/3 | B15 |
| restyled | 33 | 6/10/10 | B4, B12; 21 also differed in one of two runs at scale 1, most likely taken while it moved |
| tips, toasts, menu_storms, scaled, rail, icons, words, counts, ends, looks_odd | 16, 11, 10, 15, 14, 41, 24, 21, 40, 5 | 0 | |

Played again later that day, buttons 2 and counts 21 differ at 1 and 2, on purpose: what comes up under a pointer at
rest is not pointed at (#1430, `PARITY.md`), and this Rust is older than that.

In the looks afterglow and linen, at scale 1, one pair of each scene was looked at, and every picture that differs in
more than its corners was listed:

| Scene | Differ, in either look | Because |
|---|---|---|
| volume, power, tips, toasts, looks, menu_storms, middles, scaled, rail, buttons, keys, counts, ends | 15, 14, 1, 9, 42, 7, 4, 5, 14, 9, 15, 17, 24 | B12 |
| tray, menus | 16, 20 | B12; tray 23 and menus 25 to 28 B5 |
| restyled | 16 | B12; 27 and 28 B15 |
| kept | 0 | |

| Scene | Pictures | Differ | Because |
|---|---|---|---|
| `bus-modules.py`, scales 1 and 1.5: bluetooth, tray, limits, host | 21, 24, 8, 9 | 0/2, 0/5, 0/3, 0/1 | B16 |
| themed | 29 | 1/5 | B6, B16 |
| manager | 4 | 2/2 | B7 |
| media, flood, together, reload, settings | 34, 1, 3, 9, 1 | 0 | |
| `looks.sh` | 500 | 20 | B11 |
| `network.sh` | 54 | 6 | B1 |
| `windows.sh` | 37 | 1 | B16 |
| `custom.sh`, `power.sh`, `bell.sh` | 18, 96, 180 | 0 | |
| `icons.sh` | 6 | 0 | |

## Launcher, scales 1, 1.5 and 2

| Scene | Pictures at each | Differ | Because |
|---|---|---|---|
| panel | 271 | 13 at each | L6 |
| switcher | 62 | 0 | |
| gallery, at 1 and 1.5 | 108 | 0 | |

Since January 2027 the switcher's cards are larger and have pictures of the windows, so all 62 differ on purpose.

## Notifier, seven sets of scale and look

| Scene | Pictures | Differ | Because |
|---|---|---|---|
| cards (`notify-look.sh`) | 13 | 0; one in 2 of the 7 | S10: the card came up under the pointer. 40 more runs did not show it again |
| `notify-hands.sh`, `notify-frost.sh` | 1, 4 | 0 | |
| center | 37 | 30 | N4, N9, N15 |
| around | 12 | 2 at scale 1, 4 there in a look, 6 at 1.5 and 2 | N4, N10 |

For the center N4 was put into a copy of Blood: then 35 of 37 are equal at scale 1. The last two show a dot on a card
that Rust takes for read (N9). Nine cards sent within some 3 ms of each other, 24 times over, with every frame written
down: the 20 that stayed unread were exactly those that were in no frame. At 1.5 and 2, 24 to 25 of 37 are equal; the rest are that dot and 4 to 24 pixels off by one level (N15).

## Wallpaper

| Scene | Pictures | Differ | Because |
|---|---|---|---|
| back, config, spaces, stand-ins, web, random (three seeds), slides | 28, 54, 48, 46, 36, 206, 54 | 0 | |
| basic, scale, ways | 44, 30, 30 | 3, 2, 2 | JPEGs, by up to 3 levels: another decoder |

In all seven a JPEG is shown. In `scale`, where its pixels are not resized, Blood has those of libjpeg in 22,000 of
22,000 that were compared; Rust has others in 311 of them. Against a decoder with exact arithmetic both are wrong by the same 0.46 levels on average.

## Lock, login and compositor

| Scene | Differ | Because |
|---|---|---|
| Lock, 29 scenes | 0 | |
| Login: logind-back, logind-gone | yes | G7 |
| Login: none-closed, badwall-said, letters-badfile | yes | two runs of Rust differ too |
| Login: the other pictures of 40 scenes | 0 | |
| Compositor: capture | the pictures 0; its `damage` events yes | S38; since 4bc7a58d2 |
| Compositor: lock_abandoned, lock_errors | the words on the red | S46: Blood says why the screen is locked, since 602d4082c. The rest is equal |

## The whole desktop

26 December 2026: Rust fbf154c13 (#1430) and the shipped programs of 30ed2389a, each with its own compositor, no settings,
three windows, the fonts of the looks. Rust ran twice and never differed from itself.

| Scene, in afterglow and linen, at 1 and 2 | Pixels that differ | Because |
|---|---|---|
| at rest, the lock, the login screen | 0 | |
| three windows; the launcher; three cards | afterglow 4 and 16, linen 0 | S65 |
| the power menu open | afterglow 372 and 1,367, linen 212 and 772 | B12 at the menu's four corners; S65 |

The lockers were the ones with the pretended PAM (`lock-probe`, `lock-check`), and nothing was typed.

## How the last level was judged

For S65 the color under the frame was read from a run with a clear frame: 18, on which 241 at 61 of 255 gives 71.35.
One row higher it is 19, and 72 is right in both.

For B16 and N15 the exact color was worked out: how much of the pixel lies inside the round corner, and the blend of what is
under it with what is over it, without rounding in between. At the bar's end 0.935 and 0.784 of two pixels are covered,
which gives a blue of 42.7 and 39.8. Blood shows 43 and 40, Rust 42 and 39. Along the corners of the chosen row Blood is
0.64 levels off on average and Rust 0.68; in linen 0.71 and 0.72.
