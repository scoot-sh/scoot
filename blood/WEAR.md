# Wearing looks

`scoot-look` works out what a look says (`LOOKS.md`). This is about who wears it:
the bar, the launcher and its gallery, the lock, the notifications, and the last
four `scoot look` commands. Blood 0.0.22, measured 2026-12-24 in the shared dev VM
(NixOS, aarch64, 6 cores).

## What is there

| Part | Where |
|---|---|
| one reader for all apps: settings checked, the user's own on top | `scoot-look/layer.blood`, `setting.blood`, `shadow.blood` |
| colors on their way from look to look, text never lost on its ground | `scoot-look/shift.blood` |
| the bar: layers, `msg reload` and `reload-look`, fades, `motion` keys, weight, fallback fonts, the `looks` module | `scootbar/{worn,fade,looks,letters,reload}.blood` |
| the launcher: look, shadow, motion | `scootlaunch/{look,motion,draw}.blood`, `scootui/draw/{strip,stage}.blood` |
| the gallery: `scootlaunch --looks`, `--looks-msg` | `scootlaunch/looks/` |
| flags of the bar over the look: `Fresh.over` | `scootbar/{worn,config_flags}.blood` |
| one font finder for all: weights and the fonts behind are part of the wish | `scootui/fonts.blood` |
| the lock and the notifications, on the same reader | `scootui/draw/look.blood`, `scootnotify/look.blood` |
| `look watch`, `install`, `target add`, `preview --capture` | `scootctl/looks/{watch,saves,install,parcel,download,repository,add_target,capture}.blood` |

`Follower` was planned for all. The launcher, the lock and the notifications read a
look when they start or are told to, and hold no colors in between, so they use the
`Reader` it is made of; the bar has its own clock and uses `Shift`. The lock still
needs `scootui/draw/look.blood`: it says what the settings mean in that app.

A popup of the bar takes its colors from `scootbar.fade.Theme` (background,
foreground, accent, hover, dim, urgent, and the `States`): `b.config.look.theme()`.
It is right at every step of a fade.

What it took for the notifications to follow looks: `scoot_look.Reader.Notifications
.follow(state)` gives the settings and notes, and each setting is one arm of a match
in `scootnotify/look.blood`. A toast that is up is laid out anew.

## Proven

Rust against itself was the control, and differed in nothing unless it is said.
The live desktop and the frosted notifications are of the merge with 7717b295e, all
tests of the one with 1b4a4c4aa, and both were built from nothing, as Blood 0.0.22 can
give back old code after some edits. The costs are of ac34661b7. The other
runs are of builds before that, from stores that were in use, and were not repeated.

| Script | What | Result |
|---|---|---|
| `wear-live.sh` | the whole desktop with no settings and, in Blood, no `--font`: in no look, afterglow, linen, afterglow; in each a card, the center, a popup, launcher and gallery; then three looks applied over an open popup (which closes: "Still shaped"), card and gallery | all programs live to the end. Cards, gallery, bare desktop and end: 0 pixels differ. Center: 1,812 and 1,768, bug 9. Desktop: only the toast, which wears the new look. Launcher: 589 to 972, its SVG icons. Popups have no counterpart here: see "Still shaped" |
| `notify-frost-parity.sh` | 12 scenes over a wallpaper in afterglow and linen, scale 1 | 24 pictures, all the same |
| `wear-bar.sh` | the bar in each shipped look and 14 made up ones, broken ones too | 66 pictures, 6 differ, and in those Rust differs from itself too: the clock's minute. Blood has the power module there as well, which this build of Rust's bar lacks |
| `launch-looks.py` | the gallery, at scales 1 and 1.5: keys, pointer, requests, trials, damage | 50 cases, 199 pictures: all the same but the words for a missing font. On the last build 8 of the cases again, 38 pictures: the same; a whole run on it was stopped, as the busy host upset it |
| `launch-panel.py` | the launcher with shadows and motion, at scales 1, 1.5 and 2 | 243 cases: 3 differ in words, 2 in a panel as wide as the screen (at 2: 1376 pixels, by 10 of 255 at most); Rust once differed from itself. In 39 pictures Rust has old corners: bug 6 |
| `notify-look.sh` | 13 cards in both shipped looks | the same; no wallpaper program ran |
| `lock-parity.sh` | 25 scenes, 62 pictures, against the Blood lock before the change (no Rust lock was built here) | the same |
| `look-ctl.pl` | all look commands there were | 364 of 364 the same |
| `look-take.py` | `install`, `target add`, `preview --capture`: 224 folders, tar files, addresses and repositories, served by the script itself | 217 the same, 7 differ: below |
| `look-take.py`, 600 damaged tar files | Blood may take no more than Rust | 0 taken that Rust refuses, 36 refused that Rust takes |
| `look-watch.py` | `look watch`: 65 saves, whole, cut, moved in, wrong, the folder gone | 63 the same, 2 in the words for a corrupt record |
| `wear-plants.py` | bugs planted | 36, all caught, 8 of them only after new tests. The three that swap things, or came after one that did, again from nothing: caught |

Of the 7: four are Rust's bugs 1 to 3 below, three are words. Messages
differ in general by `(os error N)` and in how a TOML error is told.

Tests: scoot-look 61, scootbar 295, scootlaunch 87, scootctl 62, scootnotify 87,
scootui 87, scootkit 91, scootlock 22, scoot-greet 51, scoot 448; 1,588 in all packages. A step of a fade and a frame of a
moving panel take no memory (`@budget`), and nothing wakes at rest.

## Cost

`wear-cost.sh`, medians of 5, 1920x1080, after the last merge. The host was busy with
other work: two earlier runs were too noisy to use, and in one of them Blood's median
fade took longer than Rust's. Opening the gallery is no faster than in Rust.

| Processor time, or PSS | Rust | Blood |
|---|---:|---:|
| bar: a change of look | 2.2 ms | 1.5 ms |
| bar: the same with a fade of 200 ms | 4.8 ms | 4.4 ms |
| bar: 5 s at rest afterwards | 0, no wakeup | 0, no wakeup |
| bar: memory | 5.5 MB | 3.3 MB |
| launcher: opening, look worn | 48 ms | 36 ms |
| launcher: memory | 8.2 MB | 6.7 MB |
| gallery: opening | 23.7 ms | 24.6 ms |
| gallery: memory | 19.5 MB | 16.6 MB |
| `look watch`: from a save to the look worn | 1.3 s | 0.4 s |

With all of it open after the last look (`wear-live.sh`, three runs, PSS in MB, Rust then
Blood): bar 3.7, 3.2 (Rust's without popups); notifications 2.8 to 4.7, 3.4; wallpaper
4.4 to 4.6, 2.2; gallery 11.9 to 14.5, 11.7.

Release builds with a compiler that was new to the store, at load 3: bar 20 s, launcher
34 s, `scootctl` 31 s; after an edit 6 to 11 s. Rust's, from `LAUNCH.md` and `BAR.md`
and not taken again: launcher 212 s and 111 s or more, bar 151 s after an edit.

The first version of the fade cost five times Rust's: every pixel was mixed alone,
and all twelve app colors were worked out for every step. Runs of pixels and colors
on demand made it cheaper than Rust, for every bar and card.

## What Blood made different

- **Rules apart from the world.** `Shift`, `Glide`, `Wish`, `Model`, `Place`, `Inks`,
  `Parcel.unpack` and `Reader.settings` take values and give values: no clock, file or
  socket. A fade and the gallery are tested with made up times, without a screen.
- **What is there only while it is needed.** A fade is one `Option` that holds all it
  has; the five loose fields before could disagree. A wish for a look and since when
  are one value too.
- **One list of settings** (`scoot-look/apps.blood`) says what each app takes. The
  look's checker and all apps read it. Rust has a parser in each app.
- **One way in.** Folder, tar file and repository all go through `Parcel`, so they
  cannot differ in what they let in.
- **Memory is part of the test.** A step of a fade and a frame of a moving panel are
  under `@budget(max_heap_allocs: 0)`.
- **Helpers behind a service.** `looks.Programs` and `looks.Notes` are layers; tests
  give others. No flag or hook for tests is in the code.
- `look watch` writes to the one of two folders that is not worn. Rust writes the
  worn one anew, and whoever reads just then finds half a look.
- The toast that says "Look changed" wears the new look. Rust's keeps the old one.
- A pipe in place of a look is refused.

## Still shaped like Rust or missing

- **Each app matches settings by their names in text**, with an arm for the rest. A new
  setting in the list that an app forgets would pass in silence; only the comparison
  with Rust would show it. An enum made from the list would be better.
- `scoot_look.Follower` has no user: all four apps needed less. It can go unless the
  login screen takes it.
- The plants are run by a script, not by `verify.breaks`, and nothing here is a
  `verify` model; the order of trials is a property against a plain retelling.
- **Popups in a look were not held against Rust's.** They were looked at in both looks
  and in none. The Rust bar of this VM has no popups; an older one (0.8.1) has, but
  does not wear these looks. Without a look they were compared in `POPUPS.md`. To do
  it: `RUSTBAR=... bench/wear-live.sh` with a bar that has them.
- **On a machine that lacks a module's hardware, every look closes an open popup of the
  bar and starts all its modules anew**, even the look that is worn. The usual bar has a
  battery and a backlight module, so that is any desktop machine. While a module is
  missing, a reload tries them all again (`Bar.adopt`); Rust has the same rule
  (`takes_fast_path`), read in its code, not seen. With a bar that lacks nothing the
  popup stays open and wears the new look: seen for both looks. A reload of the look
  alone need not try the modules again; that is not done.
- **A popup in linen has square light corners outside its round ones**, where its shadow
  is left out. `POPUPS.md`, 7, says that Rust's are cut so too.
- SVG icons differ a little (`LAUNCH.md`). Messages keep Rust's words.
- `install` from the real web was never tried: only a server on this machine.
- Nothing ran on a real screen, with a GPU, or in the user's session.

## Bugs found in Rust

1. `look install` hangs for ever on a pipe.
2. A name over 100 bytes in a tar file is cut, and then refused.
3. A name in a tar file that is not ASCII is installed with `?` in it.
4. `look watch` has moments in which the worn look is not there, and says that it
   rendered the save twice.
5. A user's own picture for an icon and a look's glyph for it: the bar refuses the look.
6. A panel that got shorter leaves old pixels outside its lower corners.
7. The toast about a new look is shown in the old one, for as long as it is up.
8. With a private look state, as every headless scoot has, notifications are not told
   of a new look.
9. After a change of look the notification center has no light around its app tiles. A
   daemon that starts in the look has it.
