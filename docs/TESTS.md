# The tests

    scripts/blood-test                                  # at your desk: seconds
    scripts/blood-test -k clock                         # those with a name like it
    scripts/blood-fresh scripts/blood-test --timeout 60 # what you report, merge or ship

`scripts/blood-test` compiles everything with `blood check` (not with `--half` or on a Mac), and then runs every test of `src/` in
nine groups side by side. It prints a line for each and ends with 1 when a test fails, code does not compile,
or no test ran.

## When Blood says "refused"

`refused=1` at the end of a run is no verdict on a test: something could not be run. The line then does not begin
with `ok` and the exit code is 2, so a gate fails. Five reasons were seen, and the line "refused ..." above names all but the third:

| It says | Because |
|---|---|
| "incomplete reach", or a fault of the code | A test that reaches this package does not compile, maybe one of **another** package. `scootpam` could fail so when `scootbg` was broken, though its own test passes. Blood 0.0.30 does not always look that far: it depends on what the store has, so only `blood check` is sure to |
| "No space left on device" | The disk, or `/tmp`, is full. With `blood-fresh`, `scootpam` needs between 100 and 200 MB |
| Nothing, and `blood test` keeps two cores busy for ever | The package does not compile. Seen with two faults in `scoot-svg`; `blood check PACKAGE` names them at once |
| "no matching tests" | The package has none: `scootlock-check`, `notify-shapes` |
| "host object missing or unreadable after compile", "unreadable ELF input" or "object changed under the build during compile" | No fault of the code: another `blood` with the same cache folder compiled the same object at the same time, see below |

**Several `blood` at once need a cache folder each** (0.0.24). Two that miss an object both compile it, and the later one
renames its own over the other's. Blood takes that for a change under its hands and refuses, though the bytes are the same. Seven small packages
at once on an empty cache were refused in 5 of 60 rounds, four in 1 of 60, seven with a folder each in none of 60.
One `blood` alone was refused in 3 of 40 when a loop renamed copies over its objects, in none of 40 when it only made them. Nothing
was deleted or trimmed. So `scripts/blood-test` and `scripts/blood-build` give each run a `BLOOD_CACHE_DIR` in its store.
In all of scoot 2 to 4 of 2,357 objects of the tests are compiled twice, and 4 of 1,020 of the programs.

Neither a busy machine (50 runs of `scootpam` from nothing, two at a time) nor a source file rewritten under them (20 runs)
caused it.

## What each command proves

| Command | What a pass says |
|---|---|
| `scripts/blood-test` | Nothing you changed is seen to break a test. What passed from nothing and is as it was then is left out ("What is left out"). Of the rest, verdicts are kept. Blood 0.0.22 kept wrong ones after an edit that swaps two things of a kind; 0.0.24 did in none of 160 steps of `bench/cache-edits.py` (0.0.22: 9 of 30), and 0.0.23 in none of 39 edits of our own code. That is no proof, so only a pass from nothing is noted. **For your desk only** |
| `scripts/blood-fresh scripts/blood-test` | Every test passes with this code: nothing is kept from before, and nothing is left out. What is reported or merged rests on this: the merge queue and the night run it. A pull request's CI starts from nothing too, but runs only the packages that the change can reach (`--without`; `dev/ci.md`, "What bloodtest picks") |
| `blood check` | All of it compiles, also what no test reaches, such as a `main` |
| `scripts/test_blood_test.sh` | `blood-test` itself fails when it should, and counts every test |
| `scripts/test_blood_build.sh` | `blood-build` builds what a change touched, in every program, leaves the others alone, and fails when it should: each kind of change once, from a source to the linker, a program that was spoiled, that Blood's store is read ahead and no reader is left, and that neither Blood nor the reader outlives a script that is told to end |
| `scripts/test_blood_trim.sh` | `blood-trim` deletes the stores it says, oldest first, and none that is in use |
| `bench/cache-edits.py`, `bench/cache-own.py DIR WHAT` | What Blood kept gives the same programs and verdicts as nothing kept, over a walk of edits: in small code, and in ours |
| `bench/fonts-stay.sh` | A program leaves the outlines of a font in its file where that is on a read-only mount, as NixOS has `/nix/store`; elsewhere `blood-test` cannot see it |
| `bench/walks.sh` | `scoot-prove` and Blood's own `verify` find the same states, steps and faults in each model |
| `bench/plants` | The tests notice each bug of `bench/planted/`. A green run alone does not show that |
| `bench/outside-numbers.py` | No arithmetic that a number from outside could make trap stands without a reason (`ARCHITECTURE.md`, "Numbers from clients"); `numbers-test.sh` tests it |
| `bench/bloodtest-plants.py` | bloodtest (`dev/ci.md`) would have run the test that notices each bug of `bench/planted/`; nothing is run. 2027-01-01, 6edbc6f, bloodtest afb2519: 3965 bugs, none passed over; for 3806 the test is known, from a night's logs, and 25 of those only another package's test sees; the other 159 are judged by their own package alone |
| `bench/mac-symbols.py` | scoot compiles for macOS, and asks it for nothing that is not there: `PACKAGE.md`, "On a Mac" |
| `bench/plants-parts-test.py` | Every planted bug is in exactly one part of the night, and by what a bug of its package takes no part is too long |
| `bench/plants-test.sh` | `bench/plants` tells each end of a planted bug from the others, the same with good hints, wrong ones and none, and leaves no test program running |
| `bench/compositor/twin-ends.py SCOOT` | `twin-storm.py`, cut off in the middle of its sessions (SIGTERM, SIGHUP, SIGINT, SIGKILL, a lost ssh), leaves no compositor running. `stopped.tied()` in `bench/stopped.py` has the kernel see to it: a script that starts a program passes it to `Popen` as `preexec_fn`. To do: some 25 more scripts that start a scoot, in `bar/`, `launch/`, `notify/`, `wallpaper/`, `hostile/`, `speed/` and `card/`, and `compositor/at-rest.py` and `log-lines.py`, have no tie yet; in CI `leaves.py` ends what they leave, unless it is killed itself |
| `bench/leaves-test.sh` | `bench/leaves.py COMMAND` ends all that the command left behind, and nothing else |
| `bench/red-test.sh [NAME...]` | The scripts here can end badly: each that gives a verdict is content with the programs in PROGRAMS, and not with programs that do nothing, or with none. `bench/red.txt` says how each is run; `--list` finds a script it does not know |
| `bench/red-test.sh --good [NAME...]` | Wherever one of these scripts looks, the programs in PROGRAMS (`bench/good-programs.sh`) do as those in RUST (`bench/rust-now.sh`), but for what `bench/wanted.txt` lists. It needs Linux and the tools of the scripts, and takes a while: JOBS says how many run at once |
| `bench/pages/pages.py RUST BLOOD [PART...]` | Both sets of programs do what the tables, lists and examples of `site/` say, as far as a part asks for it. It counts what it did not meet; `SHOW=1` lists what it tried, `LEFT=1` what it did not meet. **Of 1,629 statements 862 hold (in 3 of them the site has a detail wrong for both programs), 2 are wrong on the site itself, 300 are met and left to another test (142 of them to `options.py`, 28 of the notifier and 34 of the launcher to scenes that hold their pictures against those of Rust), and 465 are not asked by any part** (2026-12-26): of `desktop/` 111, `reference/` 82 (packages and releases), `scoot/` 74, `start/` 47, and nothing of the running text. `bench/pages/options.py` holds the tables of NixOS options against the modules, with the programs in Rust and in Blood: 159 are there, for 119 the usual value is as the page says, and for 40 it is only known that they exist; it needs nix |
| `bench/pretended-test.sh LOCKER...` | The scripts refuse a locker, and a login screen's greetd, that could reach the machine's PAM. LOCKER: the shipped ones, which must be refused |
| `bench/shipped-test.py` | The scripts that time refuse programs other than the package's, rounds of others, and a shipped locker that could reach a libpam other than the stand-in. The lockers here are small C programs made for it |
| `bench/hostile/run.sh BIN` | Clients, files and programs made to do harm neither end nor hold up the built scoot and apps in BIN. It prints its seed and `ok` or `BAD` for each case |
| `bench/hostile/busnumbers.py BIN` | Every number and length that a bus brings, at the ends of its type and in each other type's place (0, -1, least, most, not a number, endless), ends nothing, holds up nobody and takes no memory: hints, ids, times and pictures at the notifier; players, tray icons, menus, Bluetooth and logind at the bar; logind at scoot; options at the portal; a screen reader's questions at the locker. Part `numbers` of `run.sh` |
| `bench/by-night.sh TIMES SEED [PACKAGE...]` | The tests whose draws and walks are small by day find nothing in TIMES as many draws from other seeds, nor in the larger walks that a `// night:` line keeps beside the day's |
| `bench/order-storms.sh FIRST COUNT` | Whatever is done in whatever order, the apps live, and at rest every pixel is a fresh program's. `scripts/blood-test` plays a few of these storms, always the same, and this as many as you like: the nightly takes new ones each time. Those that once found something it plays first. What it finds is fixed and joins the few; if it is too slow for them, `@storm NUMBER` at its bug in `bench/planted/` keeps it for the night. It prints the number of one that fails, and `STORM=NUMBER blood test FILE` plays it again. From `STORM=1000000000` on the compositor never gives a buffer back, and only what the app takes is watched; a tenth as many are of these. `STORM_STEPS` makes it shorter or longer, and `STORM_PICTURES=DIR` keeps what it showed and what it should have shown |
| `STORM=FIRST-LAST blood test scoot/card_storm_tests.blood` | The same for the screens under `--tty`: plugs, modes, colors, another session, and calls that fail, in any order, on a card and a seat that keep books (`card_books_tests.blood`, `seat_books_tests.blood`, written from the kernel's rules). At rest every screen shows its output or is dark, its colors are the wanted ones, and every buffer, mapping and blob was given back once. `order-storms.sh` plays it too. `STORM_TRACE=FILE` keeps what the card was asked. What it found is in `card_faults_tests.blood`, each in a few steps |
| `STORM=FIRST-LAST blood test scoot/screen_storm_tests.blood` | The same for the whole server under `--tty` with a GPU. At its end each program shows the same once more in another buffer and says that nothing is new, and must get the one before back. The programs draw in dma-bufs and in shared memory, and only in buffers that they were given back. EGL, OpenGL and gbm are pretended ones that keep books too and draw pixel by pixel, slowly (`easel_tests.blood`). At rest every screen, with all planes over each other, and every picture that somebody took is what the processor draws from nothing; no picture was drawn in while a screen read it, or shown before it was done; and the GPU and the card have as much as there are screens and buffers. It fails without `/dev/udmabuf` |
| `STORM=FIRST-LAST blood test scoot/seat_walk_tests.blood` | The seat and the devices under `--tty`: hands, plugs, other sessions and calls that fail, in any order, on a pretended libseat, libudev and libinput that keep books (`touch_tests.blood`). What was done is heard as it was, and every device, file and event is given back once |
| `STORM=FIRST-LAST blood test scoot/xserver_walk_tests.blood` | The same for the X server's life and the clipboard between X and Wayland. The server is the real one; the test plays Xwayland, an X client and a Wayland client. Copies arrive whole both ways, also over a wire that is full and to one that reads slowly, a bad X server is ended and started again after its wait, and at rest no file or process is left over. `STORM_WAYS=1` prints how many copies arrived, and fails on purpose |
| `bench/wallpaper/bg-storm.py SCOOT SCOOTBG FIRST COUNT` | The same for the wallpaper, whose ways in are programs of their own: random commands to a packaged `scootbg` in a headless `scoot`, not waited for, then both screens against a daemon that starts anew. A seed takes 2 to 3 s; the one that fails is printed with its commands, and as FIRST with COUNT 1 it plays again. Needs `foot` |
| `bench/wallpaper/bg-cut.py SCOOT SCOOTBG [PICTURE...]` | The file of a wallpaper is cut short while it is read: the process that reads it is stopped, the file cut, and it goes on. `set` has to say so, and the daemon has to live and show the next picture. It makes a PNG and an interlaced one, takes copies of each PICTURE too, and cuts each at nine moments |
| `bench/hostile/stuck-disk.py SCOOT SCOOTBG SCOOTNOTIFY [SCOOTBAR]` | A picture on a disk that does not answer, as a network drive that is gone, costs that picture only: the wallpaper daemon still answers, shows the next and ends, also when a slideshow's folder or a config's picture is there, and the notifier reads the next card's. The bar takes another config at once while a command of its own waits for the disk. Not even the kernel can end a process that waits for such a disk. Rust's three fail it. Takes half a minute; needs `unshare`, /dev/fuse and `dbus-daemon`, but no rights |
| `bench/hostile/stuck-desktop.py SCOOT` | The compositor with its config, a folder of `PATH`, the cursor theme or the whole home on such a disk: a reload says so and keeps what runs, a start has the built-in settings, the config is taken by itself once the disk lets go, programs start, and SIGTERM ends it. The user's own keyboard layout comes by itself too. Rust's hangs in all of them |
| `bench/hostile/stuck-files.py SCOOT` | A client hands over files whose close, or first read, never ends: of a disk that it plays itself, and connections that linger. As a pool, a gamma table, a keymap, a picture, what is pasted into, unasked, 60 times a thousand, beside a call to the control socket, with an urgent byte, when no descriptor is left for them, or while a program or the locker is started; where a filter refuses `close_range` those start all the same. The others are answered within a second, at most 4 helpers wait, what is held stays under 5,400 files, and SIGTERM ends the session: a helper kept by such a disk goes when the disk does, and holds none of the session's sockets meanwhile. SIGKILL does, too, unless `scoot` holds such a file itself just then, as for half a request: the kernel closes it then, and `scoot` stays for as long as that takes. Rust's stands still. Takes two minutes; needs `unshare` and /dev/fuse, Linux 6.16 for the control socket, and sudo: it uses up the files that a user may have on their way, so it runs as a user that nobody is (`bench/as-other.sh`). A paste out of an X program into such a file is not played |
| `bench/hostile/stuck-apps.py SCOOT SCOOTBAR SCOOTNOTIFY SCOOTBG SCOOTLAUNCH` | The bar, the notifier, the wallpaper daemon and the launcher with their own file, a folder of `PATH`, what the time zone links to or the whole home on such a disk: each is up within a second, says what it does without, answers, takes its file by itself once the disk lets go, and ends when told. `-` leaves one out. Of the twelve cases Rust's pass one, the bar's command. Takes a quarter of a minute; needs what `stuck-disk.py` does |
| `bench/hostile/stuck-home.py SCOOT SCOOTLOCK` | A home folder on such a disk, or only the user's own dead keys, look or fonts there, keeps nobody out: the locker locks, shows the field within 5 s, says what it does without, and ends when told, also after a key. Rust's locks and never shows the field |
| `bench/bar/bar-storm.py SCOOT SCOOTBAR FIRST COUNT` | The same for the whole bar, on buses of its own with a played sound server, player, logind and tray programs: clicks, keys, popups, tooltips, toasts, looks, settings, scales and workspaces, then both screens, the popups and `query` against a bar that starts anew. A seed takes 4 to 8 s and is printed and played again as above. Needs `foot`, `dbus-daemon`, `perl`, and a .ttf file as `FONT` outside the dev shell |
| `bench/compositor/twin-storm.py RUST BLOOD FIRST COUNT` | One random session of 20 to 60 steps, played to Rust's scoot and to ours at once: windows, menus, panels, parts, drags, copies, input methods, the lock, both mice, keys, `scoot msg`, reloads, screens plugged and scaled, and objects asked for late, twice or given back. After each step all that every program was told, IPC's answers and the pictures are the same, but for what `twin_wanted.py` names: each a row of `PARITY.md`, "Told otherwise, on purpose", or of `RUST-BUGS.md`. A seed is a session; one that differs is printed in the fewest steps found in SHORTEN seconds, and REPLAY plays such steps again. Screens come and go only if RUST was built with debug assertions. Seeds from 10000 mostly arrange windows (every action of `scoot msg` but `lock`, `spawn`, `show_keymap` and `quit`), and from 20000 on with a menu or a dialog open meanwhile. By hand, as CI has no Rust program: 30 to 70 sessions a minute on a busy machine. Played with actions until December 26: about 570 sessions below seed 10000, where one step in 19 is one, and some 8,400 above, where one in three is. In all those before, both programs refused every action alike, for the storm wrote them wrongly: they say nothing about the layout. What that found in ours: nothing; in Rust's: S85 to S88. Six small faults planted in the layout's code (`scoot-core/actions.blood`): four showed within 60 sessions, one within some 260, and one, a width that is not tried again, not in 255; the unit tests catch that one. Not asked for by any step: gestures, output management, screen capture, pointer constraints, the idle notifier, tablets and what needs a GPU |
| `bench/hostile/wrong-start.py SCOOT PROGRAMS` | A wrong line in `bar.toml`, `launch.toml` or `notify.toml` keeps neither the bar, the launcher nor the notifier away: they start, say the file and the line once, the first two also on screen, and the bar takes the file when it is mended |
| `bench/hostile/soak.py PROGRAMS LOCKER MINUTES [OUT]` | A whole desktop that is used at ten times a person's pace does not grow: memory, descriptors, threads, children that ended, and at rest the processor's time and wakeups, of scoot, bar, wallpaper, notifier and switcher, counted once a minute. Windows, launcher, looks, reloads, popups, cards, the clipboard, X programs, the lock with a pretended checker. 40 minutes, as at night, find 1 MB an hour (`bench/growth-test.py`); 120 find 10 KB a minute. Room that is kept for the largest so far comes in a few jumps, at any minute: up to three of 128 KB or more are taken out and named, and more are growth. So a leak of a few large pieces, up to three in the time that counts, passes with its jumps named. What the C library's heap has free and uses again is not counted: scoot's gets 2 MB longer at its top at some moment (from 1,980 to 4,028 KB in one minute, when what was in use went from 1,537 to 1,569), and in that room a leak of 1 MB an hour stayed unseen for all of 23 minutes. Needs `xclip`, `wl-copy`, `xterm`, `foot`, Xwayland, `perl` and `dbus-daemon` |
| `bench/card/seat-soak.py SCOOT ROUNDS [OUT]` | The same for screens, terminals and devices that come and go under `--tty`, on the pretended machine of `bench/card/standin`: 60 of them a round, in some 8 s |

CI runs all of these, and from `walks.sh` on at night (`PACKAGE.md`, "CI"), `hostile/run.sh` with the icons of Adwaita. By hand, `walks.sh`, `order-storms.sh` and `hostile/run.sh` take minutes:

    bench/walks.sh
    bench/hostile/run.sh BIN                     # everything
    SEED=7 bench/hostile/run.sh BIN control:looks svg  # some parts and cases

The planted bugs take hours, so machines share it. This is part 1 of 6, from the top of the repository:

    nix develop .#blood-ci --command python3 bench/plants --part 1/6 --jobs 3 --memory verdicts.jsonl

For each bug it first runs the one file of tests that noticed it the last time (`bench/caught-by.txt`), and everything as before when
that file does not notice it: a hint that is old or wrong costs seconds and changes no answer. `bench/plants --learn LOG...` writes the
hints anew from what `plants` said, such as the logs of a night.

That shell has Blood and the fonts the tests draw with. Without Nix: `blood` 0.0.30, `python3` and
`git` on `PATH`, and `SCOOT_TEST_FONTS` set to that folder of fonts. Tests that draw in the shipped looks read `../looks`;
if `src/` is copied away from the repository, set `SCOOT_TEST_LOOKS` to that folder, or they fail with "no look". 12 tests of `scoot` fail where they may not
open `/dev/udmabuf` (`sudo chmod a+rw /dev/udmabuf`). Nothing else is needed:

- `ROOM` is a folder for its copies, `/dev/shm` if there is one. In three minutes a job for `scoot`,
  the largest package, was at 1.6 GB there and 2.3 GB of memory; one for `scootnotify` at 0.4 and 0.8.
- No program that it starts may ask for more than 4000 MB (`LEAVES_MB`): a bug that takes memory without end is caught
  by its own test, where it once took GitHub's runner along. The compiler took up to 1.2 GB, test programs 40 MB.
- `verdicts.jsonl` keeps each verdict for as long as the sources and Blood are the same. So a run that was
  stopped goes on where it was, and the files of several machines can be put into one with `cat`.
- It ends with 0 when a test noticed every bug, 1 when some lived, did not compile or no longer fit, and 75 when
  some were not run, as when a test was ended by signal 9: that is the kernel, out of memory, and no verdict. Those that only a scene can see are "left to" it and count as good; `--scenes` tries them,
  and each list says what that needs.
- For your desk: `bench/plants LIST`, and `bench/plants --check` after each edit, which takes a second.

## Bugs drawn by lot

Whoever plants a bug has a test in mind. So these were not chosen: 40 changes in each package's product code, drawn by lot from all that a script could make (a comparison turned,
a line left out, a number off by one), and tried on the package's own tests (dc1845e3d). Where more than one in five lived,
tests were written for them, and the best are planted for good in `bench/planted/lot.txt`.

| Package | Compile | Lived at first | Seen now | Left, and why |
|---|---|---|---|---|
| `scootctl` | 39 | 22 | 21 | 1 no longer compiles now that a test reaches it |
| `scoot-protocols` | 40 | 15 | 12 | the exit code of `main`; 2 make no difference |
| `scoot-portal` | 40 | 14 | 10 | 2 in `main`'s arguments, the warning of `serve`, a flag of the bus's timer |
| `scoot-secret` | 40 | 14 | 10 | 2 were in a line that did nothing, now gone; a limit; 1 makes no difference |
| `scoot-look` | 40 | 14 | 10 | 2 change only the words of a refusal; a contrast of exactly 3; 1 makes no difference |
| `scootpam` | 36 | 14 | 8 | 5 make no difference; what happens without memory |
| `scoot-cursor` | 40 | 10 | 8 | 2 make no difference |
| `scoot` | 40 | 15 | 10 | 3 show only on a card or a GPU: pictures and planes not given back; 1 only asks the seat once more; 1 makes no difference |
| `scootbg` | 38 | 20 | 12 | 6 between the daemon, the compositor and its own processes; 2 make no difference |
| `scootlock` | 39 | 29 | 16 | 1 that only a build that watches memory can see, 1 more; 11 make no difference |
| `scootlaunch` | 39 | 23 | | to be read; 1 more takes memory without end, so no test can judge it |
| `scootui`, its own tests | 40 | 21 | 12 | the dots of a password that is marked, a step in the light behind the clock; 5 make no difference or are only slower; 2 were in the compositor that only tests play. The tests of its users saw 1 of the 21 |
| `scootbar` | 40 | 20 | 11 | what a clock says of a home that is not there, a request to logind that needs a system bus, some of its notes; 4 make no difference |
| `scootnotify` | 39 | 20 | 18 | 1 is only slower, 1 makes no difference |
| `scoot-greet` | 40 | 19 | 16 | 1 that only a comparison of pixels sees; 2 make no difference |
| `scootkit`, `entry.blood` | 40 | 7 | 1 | 5 give the same by a slower way; a limit |
| `scoot-gl`, what needs no GPU | 15 | 7 | 4 | 3 make no difference |
| `scoot-dbus` | 40 | 6 | 3 | 3 make no difference |
| `scoot-ipc` | 34 | 2 | 1 | 1 only wakes up more often |

What the share means for who uses scoot: where 10 of 40 such slips live, about one in four small mistakes in that package's
code gets past its tests, and only the scripts in `bench/`, a review or the user would notice it (40 draws tell this to
within about 14 in 100 either way).

`bench/mutants PACKAGE --lot 40 --seed 2 --but FIRST-LOT` draws anew, and `bench/plants LOT --own --quick` judges it.

"Makes no difference" is what reading the code says, not a proof. The generator of `scoot-protocols` is held against what is
checked in, so a file in `scoot/protocol/` that was edited by hand, or not made anew, fails its test too.

`scootctl` was by far the worst, so it was drawn from again, each time with new changes and after tests were written for what
had lived before. Each draw was judged before anything was written for it, so the last is the measure.

| Draw | Compile | Lived |
|---|---|---|
| first | 39 | 22 |
| second, with tests of whole commands | 38 | 14 |
| third | 39 | 15 |
| fourth | 40 | 9 |

The machine ran out of memory while the third and fourth draws were judged, and the runner of that day took a test that was
killed for one that saw the bug. Each bug that had counted as seen was judged again with the tests of today: all are seen
by a test that fails by itself.

Four more lived often, so they were drawn from again the same way. The second number is of those that reading found to
make a difference, and in doubt they count as such:

| Draw | `scoot` | `scootbg` | `scootbar` | `scootui` |
|---|---|---|---|---|
| first | 15 of 40, 13 real | 20 of 38, 18 real | 20 of 40, 16 real | 21 of 40, 14 real |
| second | 18 of 40, 14 real | 17 of 40, 15 real | 12 of 39, 10 real | 21 of 39, 12 real |
| third | 20 of 38, 12 real | 19 of 40, 12 real | 17 of 39, 15 real | 20 of 40, 11 real |
| fourth | 15 of 38, 10 real | 17 of 38, 14 real | | |
| fifth | 18 of 40, 15 real | 22 of 40, 17 real | | |

The last of each package was judged with Blood 0.0.23, those before with 0.0.22; what is planted from them was judged
again with 0.0.23. So in these four a small mistake that matters still gets past the package's own tests about once in
three times: writing tests for the single bugs of a draw did not lower the share of the next. Most of what is left in
`scoot` and `scootbg` needs a card, a seat, an X server or a second process.

What do all the other checks see of those? The 58 real ones of the last draws were tried against the tests of the packages that
use the code, the scenes and the comparisons with Rust, one by one until something failed. 57 were judged (2026-12-26), and
30 of them were seen: 10 of 15 in `scoot`, 8 of 17 in `scootbg`, 6 of 15 in `scootbar` and 6 of 10 in `scootui`. So of the 159
changes drawn last, about one in six matters and gets past everything. It took nine hours, so it is no check for every day.

Three were not judged and are not counted: one of `scoot`'s fourth draw (`plight.blood`, `fold`) takes memory until it is
killed, one of `scootbg`'s fourth (`copies.blood`) made the tests longer than their time, and with one of `scootbar`'s
third (`exec.blood`, `close`) the test was killed.

Four more were drawn from again, and here writing tests for each draw did lower the share of the next:

| Draw | `scootnotify` | `scootlock` | `scoot-greet` | `scootlaunch` |
|---|---|---|---|---|
| first | 18 of 39 real | 18 of 39 real | 17 of 40 real | 23 of 39 lived |
| second | 16 of 40 | 12 of 39 | 17 of 38 | 8 of 40 real |
| third | 14 of 39 | 12 of 40 | about 15 of 40 | 11 of 40 |
| fourth | 13 of 40 | 11 of 40 | about 17 of 39 | 7 of 39 |
| fifth | 10 of 39 | 6 of 39 | 11 of 39 | |
| sixth | 3 of 37 | 11 of 38 | 13 of 39 | |
| seventh | | 9 of 39 | 10 of 38 | |
| eighth | | | 10 of 39 | |

The last two draws of the lock and of the login screen were judged before a test was written for them: 21 of 76 were real,
then 19 of 78, 24 in 100. A mistake that makes the tests turn without end counts as noticed, by time. Of these 40, 32 are
closed since and planted in `bench/planted/lot-login.txt`. Eight are left:

- in the lock five that lie between processes: the words when the compositor goes away, a start without the reader's stage,
  where that stage's own output goes, that it gets a scope of its own, and that the program locks at all;
- in the login screen the place of the session's button in two rare layouts, and a contrast of exactly 4.5.

No test sees these; the scripts in `bench/` were not asked. What the walks of both know (`storm_tests.blood`): a person who
types, picks and waits, a checker or greetd that keeps its own rules, screens that come, go and change their size. After each
step what is shown must fit what was typed and said, at rest each pixel must be a fresh program's, and on the login screen a
click must meet what is seen there and nothing else (`touch_tests.blood`).

`scootui/draw` was drawn from twice more by itself, with a second painter to compare with: about 7 of 39 were real, then
about 11 of 38. The last 11 are open, in `field.blood`, `message.blood` and `control.blood`.

### The same lot for Rust

What do the numbers above mean? So the same kind of lot was drawn once from the Rust programs that ours replace, and judged
by their own tests:

| Package | Compile | Lived | Real | In 100 |
|---|---|---|---|---|
| `scoot` | 38 | 13 | 10, two of them only a line for whoever looks for a fault | 26 |
| `scootbar` | 39 | 18 | 15 | 38 |

Ours lie beside that, not above it: `scoot` 26 to 39 in 100 over its five draws, `scootbar` 26 to 41 over its three. One
draw of 40 for each tells it only to within about 15 in 100.

### What did lower the share

In `scootnotify` it fell with each of six draws (the table above). What was done there:

- The real gaps of a draw were first put together by why nothing saw them, and one test was written for each reason, not for
  each bug. Most were of one kind: something kept from before was wrong after the next thing came.
- For that kind there is a storm: anything that can come, in any order, and at rest every pixel and place must be what a
  program that was started just now shows for the same state. It says nothing about how, so it also sees what nobody drew.
- Where such a test was hard to write, the code was taken apart first (what is decided apart from what is sent).
- Two tests hold numbers of today's pictures. They are the weak part: without them 8 of the last draw live, with them 5. They
  only say that something is another, not that it was right.
- For the drawing of `scootui` such a second painter is there (`draw/*walk_tests.blood`): it asks every pixel by itself
  what lies on it, for random shapes, glyphs, programs and words. The real gaps fell from 31 of 90 to 7, 12, 10 and
  3 of about 39 in four draws; the 12 and the 10 lay mostly in the field and its messages, which it did not know.

### Where the gaps are

All draws from the eight packages that lived most often, put together: 777 changes, of which 373 lived and 290 are real gaps.
`scootctl` is not in it, and neither are the stand-ins that only tests use. "Left" are the real gaps for which no bug was planted
since. The last number carries the share over to every change that the script could make in that area; with so few draws
it gives the order of size, no more. The four packages that were drawn from once (`scootlock`, `scoot-greet`, `scootlaunch`,
`scootnotify`) were sorted by one quick reading.

| Area | Judged | Real | In 100 | Left | In all its code, about | Files with most |
|---|---|---|---|---|---|---|
| Wallpaper: from the wish to the screen | 67 | 36 | 54 | 2 | 900 | `daemon.blood` 9, `paint.blood` 7, `player.blood` 6, `settle.blood` 4 |
| Letters, outlines and pictures | 90 | 31 | 34 | 3 | 2950 | `draw/outline.blood` 8, `draw/avatar.blood` 2, `draw/picture.blood` 2, `draw/pieces.blood` 2 |
| Bar: popups, pointer, reload, its surfaces | 67 | 29 | 43 | 3 | 1780 | `minimap.blood` 5, `wayland.blood` 4, `popups.blood` 3, `reload.blood` 3 |
| Wallpaper: what it reads | 63 | 24 | 38 | 5 | 440 | `section.blood` 7, `cli.blood` 4, `deliver.blood` 4, `fetch.blood` 3 |
| Lock: its round, its checker, what a reader hears | 33 | 18 | 55 | 2 | 360 | `lock.blood` 12, `hears.blood` 4, `stage.blood` 3, `checker.blood` 2 |
| Card, GPU, planes and colors | 39 | 20 | 51 | 18 | 1650 | `glass.blood` 4, `glass_screen.blood` 2, `stage.blood` 2, `nested_gpu.blood` 2 |
| Login: its round, its list, its supervisor | 40 | 17 | 42 | 1 | 1550 | `present.blood` 4, `greeter.blood` 3, `corner_paint.blood` 2 |
| Notifications | 39 | 18 | 46 | 0 | 2630 | `daemon.blood` 4, `paint.blood` 3, `pane.blood` 2, `screen.blood` 2 |
| What clients ask of the compositor | 73 | 16 | 21 | 3 | 1760 | `surface.blood` 4, `clip.blood` 2 |
| What the compositor paints | 40 | 14 | 35 | 1 | 1140 | `scene.blood` 3, `stack.blood` 2 |
| Wallpaper: pictures and ways in | 66 | 14 | 21 | 1 | 360 | `decode.blood` 4, `draw.blood` 3, `field.blood` 3, `frames.blood` 2 |
| Bar: buses, sockets, clocks, programs | 51 | 12 | 23 | 5 | 1190 | `logind.blood` 2, `netlink.blood` 2 |
| Launcher: the rest | 26 | 11 | 42 | 11 | 960 | `draw.blood` 2, `files.blood` 2, `switcher.blood` 2 |
| Seat, input devices, X server | 33 | 11 | 33 | 9 | 760 | `seatd.blood` 3, `devices.blood` 2, `xserver.blood` 2 |
| Launcher: the panels of the looks | 13 | 10 | 76 | 10 | 1180 | `looks/paint.blood` 5, `looks/desk.blood` 2 |
| Windows, seat and keyboard of the toolkit | 19 | 6 | 31 | 0 | 500 | `surface.blood` 2 |
| Recorder | 11 | 3 | 27 | 3 | 140 | `record/run.blood` 2 |
| Lock: the rest | 7 | 0 | 0 | 0 | 0 |  |

The first area now has a walk of its own, `scootbg/storm_tests.blood`: the daemon as it is, in one process with a compositor
that keeps strict books, a plain list of what was wished for, and programs it starts that the test plays. Wishes, screens,
workspaces, answers and failures come in an order drawn from a number, and at rest every output must show the newest wish for
it, every file must be closed, and a second look must find nothing left to do. It found three faults, all mended and planted in
`bench/planted/lot-paper.txt`: the memory of a picture that failed was kept for good; a picture waited for a turn that might
not come although there was room; and the daemon ended itself, or marked the wrong picture, when one drawing was done in the
turn in which another was forgotten. Two draws of 40 from this area alone, each judged with the tests from before and with those
from after the walk, before anything was written for that draw:

| Draw | Before: lived, real | After: lived, real |
|---|---|---|
| first | 26 of 40, 20 real | 15 of 40, 9 real |
| second | 24 of 40, 18 real | 17 of 40, 11 real |

So the share fell from 48 to 25 in 100. With tests for those 20 as well, 5 are left: two are in `main`, one in how
softly dawn spreads, one in how finely a way in moves, and one in when a player draws the next frame.

The seat, the input devices and the X server have two walks since: `scoot/seat_walk_tests.blood` and
`scoot/xserver_walk_tests.blood`. They found one fault: a command that had ended was looked after a second from each turn on,
so a desktop where something happens every second never let go of it. A new draw of 40 from their four files, tried on both and
on `xserver_tests.blood` alone: 13 of the 39 that compile lived, 4 of them real, where it had been 11 of 33. Three of the four
came of one reason, that the wire to the X server was never full and what it was given was never looked at, and are caught now.
The last is the wording of a line in the log. The 9 of the older draw above were not tried again.

The helpers came next: the processes that read strangers' pictures, download, and write the state file for the wallpaper and
the notifications, and `scootkit/proc.blood`, which starts and ends them. Tests play helpers that die, say half, too much or
something else, and are never done; the storm above has its drawings fail in these ways too, and
`bench/hostile/stuck-disk.py` has one that nobody can end. What was found, mended and planted in `bench/planted/stuck.txt`: a helper
on a dead drive held up the whole wallpaper daemon for good, and the notifier read no picture ever after; a drawing that was
killed after it had said "ok" was shown; and a state file whose writer was killed was not told of. Draws of 40 from these
files alone, each new to the tests:

| Draw | Tests | Real |
|---|---|---|
| first | from before | 18 of 37 |
| second | from before | 17 of 37 |
| third | with those written for the first two | 8 of 39 |
| fourth | with those for the third as well | 8 of 38 |

So the share fell from 47 to 21 in 100. Four are left: an open file when a helper cannot be started, the room that is
asked for before a large picture is read, the words when the state file takes too long, and a picture of the center that
nobody waits for any more.

The bar's popups, pointer, reload and surfaces have `scootbar/storm_tests.blood`: the whole bar in one process with the strict
compositor of `scootui/pretend.blood`, which now has popups, workspaces, windows, old seats, names that change and too little
room for a menu. Three questions are asked at rest: is all as a bar shows it that starts just then (pictures, places, objects
kept, the answer to `query`); is it where a plain reading of the settings puts it; and does a user get what is owed (a press
opens the menu, Escape and the next press end it, the wheel, the tooltip, each workspace by a press). The third is there
because the first cannot see what is broken in both bars. The walk found one fault: an output that had not said its name yet
was given the bar of another table. Mended, and planted with the rest in `bench/planted/lot-bar.txt`.
Of the 42 faults known to have lived or been planted here before, 14 still lived without the walk, and 5 do now: 2 make no
difference, and the others are a size at a limit, a note at the start and one row of a slider.

Shares in this area. Each draw is 40 new changes, judged before anything was written for it, but the tests grew between the draws:

| Draw | Tests from before | With the walk as it was then |
|---|---|---|
| first | 13 of 40 lived, 11 real | |
| second | | 9 of 40 |
| third | | 15 of 39, for 13 of them with some tests written after the first 26 |
| fourth | | 15 of 40 |
| fifth, by both | 21 of 40 | 16 of 39 |

So the walk alone lowers it little: from 21 to 16 in the one draw that both judged. What it lets through is what both bars do
alike, and what no user is owed in so many words. Tests written for the draws catch those, not the next ones.

What clients see of the compositor (windows, menus, panels, focus, grabs, drags, clipboard, lock, reload, control socket) was
drawn from by itself. Its random clients are of four kinds: polite, careless, rude, and with numbers as large as there
are (`model_tests.blood`, `client_storm_tests.blood`). At rest `reckon_tests.blood` works out slowly and plainly who must have the
keyboard and the pointer, what lies where and what is drawn, and compares that with the compositor; each client keeps its own
list of what it was told. The nightly plays new numbers through `order-storms.sh`. This found eight faults, among them: a
button's release for a window that never saw the press, a window out of view that took the pointer, a panel with an absurd
margin that moved all windows. They are mended and planted in `bench/planted/lot-desk.txt`.

| Draw | Tests | Lived | Real |
|---|---|---|---|
| first three, 120 changes | from before | 44 | 26 |
| fourth, 40 changes, one not judged | with the random clients, and tests for those 26 | 11 | 6 |

The random clients alone caught 1 of those 26. They find what comes of an order of events; most of what lived was one wrong
word to a client, one setting or one thing kept too long, which one small scene shows. So the tests written for them did the
work. Two of the 32 are left: whether a start
on a real screen finds the screens at once, and whether the log says that a key binding took a letter typed with an accent key.

| Kind of change | Judged | Real | In 100 |
|---|---|---|---|
| a line or an early return left out | 179 | 85 | 47 |
| smaller and larger, true and false | 61 | 24 | 39 |
| "and" and "or" | 69 | 25 | 36 |
| a number off by one | 307 | 110 | 36 |
| a comparison | 161 | 51 | 32 |

## Questions about the lock that no test sees

Each question in `scoot/` whether the session is locked was taken away once, 67 of them (2026-12-26). Most have a test and a
planted bug (`bench/planted/lot-login.txt`). These ten make no difference today, each because something else keeps
the lock as well; they stay as a second bolt:

| Where | What else keeps it |
|---|---|
| `haul.blood`, `seize` and `haul_by_client` | Behind the lock no window lies under the pointer, and the lock lets go of every button |
| `seat.blood`, `aim`; `outrank.blood`, `is_outranked` | The lock closes the menus |
| `tether.blood`, `reach` and `stays_confined` | Only a surface of the locker's own could hold the pointer |
| `locker.blood`, `hush` | The end of the lock ends the hush too, and behind it keys are never asked about it |
| `locker.blood`, `mind_lock`, its first question | The lights that wait go off some lines below, in the same turn; only a line in the log would be wrong |
| `pointer.blood`, `on_cover` | It only decides whether a resting pointer hides |
| `stage.blood`, `play_screens` | `Guard.shown` does nothing unless the lock is just closing |

## Whole commands of `scoot look`

`scootctl/looks/said/*.txt` has them word for word, one scene in each file, and `House.play` in `house_tests.blood` plays it
in a house of its own: folders, a `PATH`, a bus that answers nobody.

| A line begins with | It |
|---|---|
| `$ ` | is a command. What it prints follows, errors after `! `, and `= 1` if it ends so |
| `% NAME ` | puts a program on the `PATH`, in the words of a shell. It writes down how it was called in the file `told` |
| `< ` | is for the shell, in the house: to put a file there, or show one |
| `? ` | shows a file and empties it |

What a scene calls besides the shell's own words is listed in `TOOLS` there, and is looked for on the `PATH` that the test was
started with, never in `/usr/bin`: in the box that Blood runs in, programs of a machine without Nix do not find their libraries.
If one does not start, the test says which.

`@/` is the house. When the words change on purpose, the failure prints how each step reads now: read it, then put it in the file.

## What tests share

`blood test` starts each test as a process of its own, many in the same instant. So a limit, the environment,
the working folder and the descriptors are a test's own, and it may change them. The machine is shared: files, ports,
names. For a file or a socket take a new folder, never a name made from the clock or the process id:

    let dir = std.r#test.TempDir.keep(std.r#test.TempDir.with_prefix("s")?)

No other test can have it. `blood test` removes it at the end, also when the test fails, so nothing needs to be
cleaned up. A socket's path has 107 bytes at most and the folder takes up to 90, so call it `s.sock`.
`scripts/check-repo-rules` refuses the made-up names.

## Tests that need a GPU

Two tests of `scoot/fences_tests.blood` ask the kernel's driver at `/dev/dri/renderD128` for timelines. GitHub's runners have none,
so there they pass unplayed, and `scripts/blood-test` says so at its end; with `SCOOT_TEST_ALL=1` they fail instead. Run it so on a
machine with a GPU after a change to `scoot/fences.blood` or `scoot/timeline.blood`.

A third needs no GPU but the kernel's modules `vkms` and `vgem`: `SCOOT_TEST_CARD` names the first one's device, for example
`/dev/dri/card1`, and `SCOOT_TEST_VGEM` the second one's. Without both it passes unplayed. The planted bugs marked `@card` and
`@node` are those that only these three tests see.

## Tests that need OpenGL

They pass unplayed unless `SCOOT_TEST_GPU` is set, and in `scripts/blood-test` and a pull request's CI it is not.
Two commands set it, and both hide the machine's screen:

| Command | Draws with | Where |
|---|---|---|
| `bench/soft-gl.sh COMMAND` | the processor. `MESA` is Mesa's folder, for example from `nix build --print-out-paths nixpkgs#mesa` | any Linux, and each night |
| `bench/no-card.sh COMMAND` | the GPU, `/dev/dri/renderD128` | only a machine with a GPU, by hand |

So a night judges all planted bugs of `bench/planted/gl.txt`, and plays the scene `gpu` of `bench/card/seat.py`:

    MESA=... bench/soft-gl.sh python3 bench/plants gl --scenes --memory ""

**Only a machine with a GPU can say** whether a real driver draws the same, and whether it takes the memory of a client's
GPU in its own layouts. Run the tests of `scoot` and `scoot-gl` there with `no-card.sh` after a change to either.
What is told to the driver about such memory needs neither: `scoot-gl/images_tests.blood`. The bugs of
`bench/planted/screens2.txt` that name a scene want a card, real or `vkms`, and no night tries them.

## What is left out

After `scripts/blood-fresh scripts/blood-test`, the folder that `scripts/blood-trim --where` names has a note in `proved/` for each package that passed: the hash of
every file of the package, of all that it uses and of `looks/`, Blood itself, `PATH` and the variables that tests read, and
what of `/etc` they open. `scripts/blood-test` leaves a package out while its note still holds, and says so. So:

- Start from nothing once, after a merge for example. From then on an edit costs only the packages that it reaches.
- Only a run from nothing writes a note. After a pass that Blood's old code may have spoiled, the package runs again each time.
- `-k` and other options that choose tests leave nothing out.
- A note does not know the kernel's state, the graphics card's or a service's. To run all: `rm -r "$(scripts/blood-trim --where)/proved"`.
- A test that reads a file of another folder needs that folder in `made_of` of the script. By `strace`, none does.

## Which verdicts are kept

Blood keeps the verdict of a test that is pure: the same code gives the same
answer. The others run each time, and a warm run is mostly those: they
use the kernel, files, processes or C, or something that only looks impure:

| Looks impure to Blood 0.0.23 | Write |
|---|---|
| `verify.assert_proved`, `verify.property` | `assert prove.flaw(verify.check(...) { ... }) == ""` (`scoot-prove`) |
| `verify.explore` | `prove.walk`, and assert the exact count of states |
| `sort_by_key`, `sort_unstable`, `sort_u64` | `sort()` or `sort_by`; `common.order.sort_short` for a few entries on a hot path |
| `dbg` | Say it when it fails: `std.r#test.fail_msg` in a helper that `needs { std.test.Asserts }` |
| The real clock | `provide { std.sys.Clock.Test }` |
| The real files | `std.sys.MemFs` |
| Reading a PNG with `pkg/image` | Nothing: such a test runs each time |

At your desk, say it the same way each time. With another value of `BLOOD_CC`,
`BLOOD_CPU`, `BLOOD_TEST_TIMEOUT_MS` or `CC`, which another Nix shell may set, or with another
`--timeout`, Blood runs every test anew; go back, and the old verdicts hold again. Another `TMPDIR`,
`PATH`, `SHELL`, `BLOOD_JOBS` or cache folder changes nothing, nor does a `BLOOD_*` that Blood does not know.

Do not make product code slower for this. A sort that a frame goes through is
measured first (`bench/sorts.sh`, `bench/compositor/frame-cost.sh`).

## Draws change with Blood's version

`verify.check(seed: ...)` draws other numbers in 0.0.23 than in 0.0.22 from the same seed. So a new version may show an
old mistake: 0.0.23 showed two tests that played what no server or keyboard does. And a planted bug that only draws
catch has to be tried again. First try what was found, written out as plain steps, with the older Blood too: if that
fails as well, the compiler is not to blame.

## How to write a fast one

- **Never sleep.** Set the clock, or wait for the thing itself (`poll` on the
  socket). A sleep is slow at rest and too short under load.
- **A limit is for a hang only:** 60 s, not 2. CI has two to four busy cores. A
  script that must be seen half way waits for a file that the test makes, not for
  `sleep 0.2`.
- **Never ask that something took less than** a second. Ask that it took at least
  its time, or that it ended at all.
- **Walk a small world.** Two windows and one screen reach the states that a rule
  about two windows has. Before you make a world smaller, count its states and
  plant bugs in the rule; do both again after.
- **Assert the count of states.** A walk that suddenly finds fewer has lost some.
- **Keep the large one for the night.** A line `// night: TEXT` above a line of a `*_tests.blood` means that
  `bench/by-night.sh` has TEXT in its place. It also draws more cases, from other seeds, in each `verify.check(seed: S, trials: N)`.
- **Ask for what you use:** `needs { std.sys.Fs }`, not `Host`. A function that needs
  the host makes every test that reaches it run each time.
- **Put tests into a file named `*_tests.blood`.** When any other file has one,
  Blood looks through everything for what reaches that file: 14 s for
  `bench/probes/lock-check`, now 0.05 s. A package without tests named to
  `blood test` costs the same.
- **Cut a long test in parts** that stand in for it exactly. Tests of one package
  run side by side, one test does not. Blood's own limit is 30 s, and a test of 14 s took 45 s
  while others used the machine.
- **Begin a clock before what it measures.** "At least 60 ms" fails when the machine stops between the start of the
  wait and the first look at the clock.

## Why nine groups

- One `blood test` works through its packages one after the other.
- Blood does not find again what it knew of a run when that is more than about
  93 MB, which all of `scoot` is. Then it checks all of it once more, however small
  the edit. So `scoot` is two groups, by the first letter of the file.
- It also checks again when a package whose verdicts were all kept runs with one
  that has others. Those are the group `kept`. If one of them gets a test that
  runs each time, move it to the list of none: the script puts it into `rest`.
- What takes longest from nothing is to compile, and the last group to end decides. So the lock and the login screen
  (`login`) and the launcher and the notifications (`panels`) are not in `ui`, which they made the longest by far: apart,
  the second half takes 106 s and not 151 (4 cores, 2026-12-30). To take `apps` apart as well gained 6 s of 131, so it is one.
- Each has two jobs at least (`BLOOD_JOBS`). The small groups end first, and with one each the last would leave cores idle.

When only a part of a group has to run, each package of it runs alone, in a folder of its own: in the group's, Blood checks
all that the part uses anew at each edit. An edit of `scootlaunch` took 9 to 10 s that way and 3 s alone.

CI runs the groups in two halves (`--half`): the two of `scoot`, `kept` and `apps`; and `bar`, `ui`, `login`, `panels` and `rest`.
The second's job also runs `blood check` and the client for macOS, the first's the names and planted bugs.
`scripts/blood-test --list` names the packages of each.

A new package needs no change: it is in `rest`. To see where the time of a
run goes: `BLOOD_DB=... blood --self-profile test PACKAGE`; look at `asks:`, where
`fresh` means that it was checked again.

## Tests that need real time or a real program

Look here first when a test fails on a slow machine and passes on yours. `scripts/blood-test` gives each test 120 s, or
what `--timeout` says, and `bench/plants` gives as much. `blood test` by itself gives 30 s.

One that plays the clock and fails only on a machine that has just started mixes that clock with the kernel's, which is
behind the played one then. It fails on any machine in a time namespace whose monotonic clock is set back (`unshare(2)`, `time_namespaces(7)`).

| Test file | What it waits for | Its limit |
|---|---|---|
| `scoot/alone`, `locker`, `logind` | a locker that ends; the time itself is set | 60 s |
| `scoot/paper`, `server` | a stand-in's file; a still screen of 40 ms | 60 s |
| `scoot/trial` | a program that never answers, 100 ms at least | 60 s |
| `scoot/closer`, `lasting_files`, `held`, `disks` | a file whose close or first read never ends | 20 or 60 s |
| `scoot/record` | a full pipe, 30 ms | none above |
| `scoot/cards`, `fences`, `importer` | the graphics card; that nothing blocks | 60 s, 30 s, 30 s |
| `scoot/rules` | that a bad pattern ends | 30 s |
| `scoot-ipc/client` | silence, 60 and 100 ms | 60 s |
| `scootbar/exec`, `network_join` | a script | 60 s |
| `scootlock/checker` | a script as the checker | 60 s |
| `scootlock/checks` | the same. The locker itself gives it 3 s | 60 s |
| `scoot-greet/powers` | a command that ends | 60 s |
| `scoot-dbus/link` | silence, 60 ms; a timer; an answer that is there | 60 s |
| `scootlaunch/feed` | silence, 50 ms | 20 s |
| `scootkit/proc`, `wire`, `program`, `host` | a script, a socket | 60 s, or its end |

## Times

On the test machine (12 cores of an Apple M5 Pro, in a VM). From nothing: with the machine to itself, two runs at 2cf964ed8,
begun at a load of 4. The edit in `scoot`: the median of seven of `--half 1`, which has it, with nine cores at a load of 7. The others: at a load of 26 to 33,
so they are upper bounds; three runs each, for an edit without the first, which builds the package's folder.

| `scripts/blood-test` | |
|---|---|
| With `scripts/blood-fresh`: nothing kept anywhere | 59.3 and 59.8 s |
| Nothing changed since that | 1.4 to 2.0 s |
| After an edit in `scootlaunch` | 3.2 and 4.7 s |
| After an edit in `scootbar` | 4.1 s |
| After an edit in `scoot` | 3.2 s |
| After an edit in `scootctl`, which `scoot` uses | 13.7 and 14.7 s |

**Where the time goes.** Before packages were left out, a run in which nothing had changed took 10.7 s at a load of 6, as long as
one after an edit. By Blood's own trace two thirds were the 500 tests that run each time, most of the rest checking,
making machine code and linking for them. Looking at the sources took 0.3 s, starting next to nothing. After an edit of
`scoot` it is its 172 such tests and what Blood checks again. A busy machine matters more than either: at a
load of 30, and with 25 such tests more, the same edit took 13 to 14 s.
