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
The Rust programs are of eb2856898 with all their features (the bar before that lacked
popups and looks). The live desktop, the bar, its popups, the costs, the planted bugs
and all tests are of this tree, built from nothing, as Blood 0.0.22 can give back old
code after some edits. Most scenes of popups came before the last change, the order of
sums in `area.blood`; the two that show it, `icons` and `ends`, after. The frosted notifications are of the merge with 7717b295e, from
nothing too. The other runs are of older builds, from stores in use, not repeated.

| Script | What | Result |
|---|---|---|
| `wear-live.sh` | the whole desktop with no settings and, in Blood, no `--font`: in no look, afterglow, linen, afterglow; in each a card, the center, a popup, launcher and gallery; then three looks applied over an open popup, card and gallery | all programs live to the end. Cards, gallery, bare desktop and end: 0 pixels differ. Popup: only its corners (162 to 376). Center: bug 9, and the bell's flash of 2 s, which was just over (timed: as long in both). Desktop: only the toast, in the new look. Launcher: 407 to 736, the edges of its SVG icons. After a look over an open popup bug 10. The toast lasts as long in both, but `look apply` takes Rust 0.7 s and Blood 0.24, so a picture after it may show Rust's only |
| `popups.py`, `LOOK=afterglow` or `linen` | 7 scenes of popups, tooltips and toasts at scale 1, 1.5 and 2, in no look and in both; Rust against itself: all the same | of 597 pictures each, 494, 254 and 254 are the same and 60, 317 and 317 differ only in the corners of a popup. The other 43, 26 and 26 are faults of Rust, sorted in `POPUPS.md` |
| `popups.py kept` | four looks over an open popup, on a bar that lacks a module | Rust closes it at the first; Blood's wears each and still takes keys |
| `notify-frost-parity.sh` | 12 scenes over a wallpaper in afterglow and linen, scale 1 | 24 pictures, all the same |
| `wear-bar.sh` | the bar in each shipped look and 14 made up ones, broken ones too | 66 pictures, 6 differ, and in those Rust differs from itself too: the clock's minute |
| `launch-looks.py` | the gallery, at scales 1 and 1.5: keys, pointer, requests, trials, damage | 50 cases, 199 pictures: all the same but the words for a missing font. On the last build 8 of the cases again, 38 pictures: the same; a whole run on it was stopped, as the busy host upset it |
| `launch-panel.py` | the launcher with shadows and motion, at scales 1, 1.5 and 2 | 243 cases: 3 differ in words, 2 in a panel as wide as the screen (at 2: 1376 pixels, by 10 of 255 at most); Rust once differed from itself. In 39 pictures Rust has old corners: bug 6 |
| `notify-look.sh` | 13 cards in both shipped looks | the same; no wallpaper program ran |
| `lock-parity.sh` | 25 scenes, 62 pictures, against the Blood lock before the change (no Rust lock was built here) | the same |
| `look-ctl.pl` | all look commands there were | 364 of 364 the same |
| `look-take.py` | `install`, `target add`, `preview --capture`: 224 folders, tar files, addresses and repositories, served by the script itself | 217 the same, 7 differ: below |
| `look-take.py`, 600 damaged tar files | Blood may take no more than Rust | 0 taken that Rust refuses, 36 refused that Rust takes |
| `look-watch.py` | `look watch`: 65 saves, whole, cut, moved in, wrong, the folder gone | 63 the same, 2 in the words for a corrupt record |
| `wear-plants.py` | bugs planted | 45, each built from nothing: 44 caught, and one that the compiler refuses, for `Modules.wear` has no way to the bus. 8 were caught only after new tests |

Of the 7: four are Rust's bugs 1 to 3 below, three are words. Messages
differ in general by `(os error N)` and in how a TOML error is told.

Tests: scoot-look 61, scootbar 299, scootlaunch 87, scootctl 62, scootnotify 87,
scootui 87, scootkit 93, scootlock 22, scoot-greet 51, scoot 448; 1,594 in all 23
packages that have any, `bench/lock-check` and `scootpam` with one each among them. A
step of a fade and a frame of a moving panel take no memory (`@budget`), and nothing
wakes at rest.

## Cost

`wear-cost.sh`, medians of 7 with the least and the most, 1920x1080, against the whole
Rust bar, on three processors kept for it while others worked on the rest.

| Processor time, or PSS | Rust | Blood |
|---|---:|---:|
| bar: a change of look | 2.0 ms (1.4 to 2.8) | 0.6 ms (0.4 to 3.8) |
| bar: the same with a fade of 200 ms | 3.6 ms (3.1 to 5.5) | 3.2 ms (2.2 to 3.8) |
| bar: 5 s at rest afterwards | 0 | 0 |
| bar: memory | 3.4 MB (3.0 to 5.6) | 3.2 MB (3.2 to 3.2) |
| launcher: opening, look worn | 23.6 ms (15.0 to 52.9) | 20.8 ms (15.2 to 39.0) |
| launcher: memory | 9.1 MB (7.2 to 9.3) | 7.2 MB (7.2 to 7.3) |
| gallery: opening | 10.8 ms (7.3 to 75.3) | 10.8 ms (8.0 to 17.5) |
| gallery: memory | 19.4 MB (17.6 to 21.2) | 16.3 MB (16.3 to 16.3) |
| `look watch`: from a save to the look worn | 1.3 s | 0.4 s |

PSS shares a page among all who map it, so Rust's is low while another agent runs the
same program: alone, its bar holds 5.7 to 5.8 MB (three runs). The fade, the launcher
and the gallery are too close to call a win. With all of it open after the
last look (`wear-live.sh`, four runs, PSS in MB, Rust then Blood): bar 3.1 to 4.0, 3.5;
wallpaper 4.1 to 4.7, 2.2; gallery 11.9 to 13.8, 11.6; **notifications 2.1 to 2.8, 3.4:
there Rust wins**, and why was not looked into.

Release builds with a compiler that was new to the store, at load 3: bar 20 s, launcher
34 s, `scootctl` 31 s; after an edit 6 to 11 s. Rust's, from `LAUNCH.md` and `BAR.md`
and not taken again: launcher 212 s and 111 s or more, bar 151 s after an edit.

The first version of the fade cost five times Rust's: every pixel was mixed alone,
and all twelve app colors were worked out for every step. Runs of pixels and colors
on demand made it cheaper than Rust, for every bar and card.

## What Blood made different

- **A look starts nothing anew.** It says only how things look, and its reader refuses
  all else, so the bar dresses the modules that run (`Modules.wear`). An open popup
  stays, wears the look and still takes keys; a bar that changes size takes it along.
  On a machine without a battery or backlight, as any desktop, Rust starts every module
  again at each look: the popup closes, the count on the bell is lost, and all
  connections are made anew.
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
- A reload of the config with a module missing starts all modules anew, to try it again,
  and closes an open popup, as in Rust. To try only the missing one would be better.
- `Bar.adopt` has no unit test of its own; the scene `kept` and `wear-live.sh` run it.
  They found that a look which turns the title's dot off did not do so at once.
- Messages keep Rust's words. SVG icons differ from Rust's at their edges (`LAUNCH.md`).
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
10. A new look closes the bar's open popup, and takes the count off the bell while
    notifications still wait. Blood keeps both.
