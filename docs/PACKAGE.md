# Packages, the switch and CI

How the programs in Blood are built, named, installed and checked. Packages for other distributions: `DISTRO.md`; sizes: `SPEED.md`.

## What is there

| | Where |
|---|---|
| A true version, made at build time from `VERSION`, the tag and the commit | `label.sh`, `scootkit/version.blood` |
| One package for each of the nine programs, and all under one roof; on a Mac only the client and `scoot-look` ("On a Mac", below) | `nix/blood-apps.nix`: `.#scoot`, `.#scootbar` and so on, `.#scoot-blood-all`; `.#scoot-blood` and so on are the same under their first names |
| The same names in the overlay and the flake's apps | `nix run .#scoot -- --headless -- foot` |
| What is left of the switch between Blood and Rust: `false` is an error that says what to do | `programs.scoot.blood.enable`, `nix/modules/blood.nix`; test: `nix/blood-tests.nix` |
| A login in a machine of its own | `nix/blood-vm-test.nix` |
| CI ("CI", below) and its shell | `.github/workflows/ci.yml`, `.github/workflows/blood-nightly.yml`, `nix develop .#blood-ci` |
| The compiler, with only the parts of clang that it calls | [blood-nix](https://github.com/steveyackey/blood-nix), an input of `flake.nix`; what it says of the archives, for what runs without Nix: `nix/blood-release.json` |
| What starts a program that other packages take from: `scootlock`, `scootnotify`, `scootbg`, `scootgreet`, `scoot-look` and, for `bench/`, `scootctl` | `src/scootlock-main` and so on: Blood takes no package for a program that is in the `deps` of another |

A package is built offline: Blood checks its dependencies against `package.lock`, Nix against the
hash in `nix/blood-apps.nix`. `scripts/update-blood`, run on Linux, writes that hash, and brings `licenses/`, the texts of Blood's
own licenses, up to date.

Run it:

    bench/package/package.sh           # build twice, compare, versions, closures; --once builds once
    bench/package/order-test.sh        # that old lists are counted; package.sh runs it too
    bench/package/version.sh           # what a build is called
    bench/package/package-plants.py    # the planted bugs
    nix build .#legacyPackages.x86_64-linux.scoot-blood-vm    # the login test, with KVM
    nix build .#legacyPackages.x86_64-linux.scoot-vt-switch-vm    # terminal switches while somebody types, with KVM
    nix build .#legacyPackages.aarch64-linux.scoot-blood-vm-slow    # the same without KVM, about 10 minutes

## On a Mac

`.#scoot` is there too, and is what the flake installs on aarch64-darwin: the client. `scoot msg`, `scoot look` and the
help are the same code as on Linux; the compositor and `record` say that they run only there. It needs macOS 15,
as all that Blood builds there; the one in Rust needed 14. It links with Apple's libSystem alone and holds no path of Nix but its licenses.
`.#scoot-look` is there for home-manager, which renders looks with it.


What only Linux has stands behind `std.os.target() is .Linux`, written out in each place: only by that the compiler leaves it out.
It is built for size (`optOnMac` in `nix/blood-apps.nix`): it waits for the socket and for files, not for its own code. And its
functions lie in the order of `order/mac/scoot.txt`, as macOS reads a program by pages of 16 KB: built
for speed and without the list a command had 55 of them in memory, now 22. `bench/package/order-mac.py` writes the list again on a Mac, from a client that notes each function it enters.
`bench/mac-symbols.py` says how many names are gone, and warns above a tenth.

A full flush of a Mac's disk takes 4 ms, so a file that is saved gets one and its folder none, as with Rust's: after a
power cut the old one or the new one is there, whole. Linux flushes the folder too, so there it is the new one.

Otherwise there: a socket's path has 103 bytes; the socket itself never waits, as `send` heeds no flag for that; `look watch` looks
at the files five times a second, as there is no inotify; and a program that runs is found by `ps`.

No CI job runs the client on a Mac (`dev/ci.md`). What holds the client instead:

| | Where | Proves |
|---|---|---|
| `bench/mac-symbols.py` | in `blood`, one job of four, 2 min 35 s from an empty store on a machine of 6 cores | all of it still compiles for macOS and asks for no function that was not there when it was last linked on a Mac (`mac-symbols.txt`) |
| `nix/blood-tests.nix` | in `nix-check` | the flake and the switch give a Mac this package |
| `scripts/blood-test` | on a Mac, by hand, 25 s | the client's own tests |
| `bench/ctl/cli.pl`, `bench/ctl/stuck.py` | on a Mac, by hand, with the Rust client of `v0.10.0` | the same words, exit codes and bytes sent, also with a compositor that is stuck or gone |
| `bench/look/terminals.py RUST BLOOD LOOKS` | on a Mac, by hand | `scoot look apply` finds a running helix and btop by `ps`, and sends the signal of macOS: 30 and 31, where Linux has 10 and 12 |

After a change in `scoot-ipc`, `scootctl` or `scoot/main.blood`, run the last three on a Mac if you have one. When `mac-symbols.py`
names a new function that macOS does have, `mac-symbols.py --write` there takes it in.

**The site's pages** tell of these programs. Where Rust's were otherwise, `reference/nix.md` says so.

## The login test

A test machine with the real greetd, cage, PAM, logind and systemd, and a made-up user. It shows the
login screen, has a wrong password refused, logs in, checks logind's session and the user's targets,
finds the bar and a terminal on the screen, types into it, locks, has a wrong password refused again,
unlocks, logs out, kills the login screen once and sees it come back, and looks for passwords and
crashes in the journal. Between them: another terminal by the keys and back, asleep and awake (all but the
sleep itself), lockers that are killed or cannot open again, a session typed on a text terminal that is ended and one that
is killed, and the bar's clock over a night and a new time zone. All 17 steps passed on GitHub's x86-64 runner (run 51894326577). It counts
crashes from greetd's restart on: `cage` can abort in the first seconds, before the machine has a keyboard. One round needs 2 GB of memory and 45 MB of disk beyond what the build has.

When greetd starts before the kernel has a screen, cage ends and
the text login takes over, as it is meant to. On this slow machine the test therefore starts greetd
once more when the devices are there.


`nix/vt-switch-vm-test.nix` switches to a text terminal and back six times and
types 26 letters in the moment the terminal is back. When it still did so with Rust's scoot too, both came back each time, and of the letters
3, 6, 7, 7, 7 were missing with Blood, 3, 7, 9, 7, 17 with Rust: typed before logind gave the session its keyboard. It is no
part of CI.

## What holds

- Two builds of all programs give the same bytes, and no package holds the compiler or clang: `bench/package/package.sh` looks.
- A program's level (`--opt`) is in `nix/blood-apps.nix`: `2` for scootbg and the launcher, `s` for the login screen, `3` for the others.
  `s` reads PNGs slower, and for the lock no level wins everywhere. `--lto` changes nothing.
- **Licenses.** Each package, Nix's too, brings `LICENSE`, `NOTICE` and `THIRD-PARTY-LICENSES`: those of Blood's runtime and
  libraries, of the start files of Debian's C compiler that the portable programs begin with (`licenses/START-FILES.txt`), and of each Wayland protocol, taken from its XML file. `bench/package/package.sh` looks.
  `scripts/blood-sbom` lists the same for a release and refuses a license it does not know. Under Nix they lie in
  `share/licenses/scoot-blood`.
- **No second build without the GPU.** For who has no GPU it is
  the same program: without libEGL, libGLESv2 and libgbm it starts, says what is missing and draws with the CPU, headless and on a card
  (`bench/card/seat.py no_gpu_libraries`, at night; the card is pretended).
- An edit builds again, under Nix, the programs that are made of what it changed (`compiled` in `nix/blood-apps.nix`): one of the
  bar's sources only the bar, one of `src/scootkit` nearly all.
- The compiler wants its loader in `/lib`; blood-nix writes the one of Nix into it. So building the programs needs no user
  namespace, which Ubuntu 24.04 and later refuse. CI allows them where a script of ours makes one, and for an older compiler:
  bloodtest's, and that of an older scoot in `blood-speed.yml`.
- The lock and the login screen say in one line that no screen reader is there, also when nobody asked for one.

## CI

On a pull request a change here starts the jobs `blood` and the lab, whose fidelity tests read the sources; in the merge
queue also the packages, `nix-check` and the machines of the login and the lock (`dev/ci.md`). What of
`src/` needs a file outside it, `scripts/check-ci-filters.py` reads from the sources: a shipped look (`looks/`), with which the
tests draw, starts `blood`; what the packages bring from `resources/` and `packaging/` starts `blood-packages`, and `packaging/` also `blood-distro`; `flake.lock`,
`VERSION` and `NOTICE` start everything.

| When | Job | Does | Runner minutes |
|---|---|---|---|
| each push to a pull request | `blood`, 2 jobs: 2 halves on arm64 | `blood check` and the tests that the change can reach ([`dev/ci.md`](../dev/ci.md), "What bloodtest picks"), from nothing; names, planted bugs still fit | 2 to 4 each |
| the same, if what they are made of changed; in the merge queue and at night always | `blood-tools` | the tests of `blood-test` and `blood-build` | 2.5 |
| merge queue and at night | `blood`, 4 jobs: x86-64 too | `blood check` and every test, from nothing | 3 to 4.5 each, 16 in all |
| merge queue, if something of Blood changed, and at night; a pull request that changes what packages are made of | `blood-packages`, 4 jobs: `packages` and `clients` on arm64, `packages` (with the clients) and `machines` on x86-64 | builds, inspects and starts the packages; hostile clients for 50 s, 60 beside the packages; what the site says of flags and keys, and the smoke test; a login, the end of a session and the lock screen, each in a NixOS machine | 2 to 4 each, 12 in all |
| pull request and merge queue, if `packaging/`, `nix/blood-distro.nix`, `nix/blood-portable-cc.nix` or their scripts changed | `blood-distro`, 4 jobs: `upgrade` and `systems` on each processor | over packages as the Rust ones were, and back, in all four formats (`nix/blood-upgrade-check.nix`); Debian 12 and Fedora 43 on arm64, Debian 12 and Arch on x86-64: the same, and used, two systems at a time | 2.5 to 4.5 each, 14 in all |
| at night ("What a night runs", below) | `blood-nightly.yml` | every planted bug in 6 parts that take about as long (`bench/plants`, TAKES), and those of the packages; in nine more jobs both provers, a desktop used for 40 minutes, storms in every app, hostile clients, files and programs (`bench/hostile/run.sh`), a machine that sleeps in the middle of a login, `scoot --tty` on a pretended machine (`bench/card/seat.py`), the tests that need OpenGL (`TESTS.md`), two builds with the same bytes, the age of the order lists, every system | about 8 hours by the times of 2026-12-29, over in two; the two weekly jobs take 75 minutes more |

**Measured on GitHub's runners** on 2026-12-25, in up to three runs by hand of `ci.yml`. A pull request has its answer in 3 to 4
minutes when runners are free, 10 seconds of them the `changes` job. Beside all jobs of that time it was 6, as two halves waited for a
runner. Once a checkout alone took 5.
- **The merge queue catches what a push does not:** a change of the programs meets the packages and the login machine
  there. The other systems see it at night (`dev/ci.md`, "What is only seen at night").
- **A pull request has no x86-64:** none of 197 attempts in December 2026 was red there alone. The queue tests both before main.
- **`nix-build.yml`** also runs for a change here. It has to run, as it publishes the flake, and it builds the programs here for the binary
  cache, from nothing, so that whoever updates does not have to. And what the desktop modules change of other people's programs (`nix/desktop-packages.nix`).
- **The jobs that need the packages compile them together**, a share each (`dev/ci.md`, "Compiled once in a run").
- **Two packages are also made alone** (`alone` in `nix/blood-apps.nix`), for the jobs that run nothing else: the login screen
  and `scoot-look`. They are the package's own to the byte. `tests.alone` compares them: `nix-build.yml` on x86-64 for each change on main, `package.sh` at night on arm64.
- **What a night runs:** every job, but for the planted bugs of the deb and rpm packages and the age of the order, which wait a week
  after they were green (`scripts/night-jobs`). So a program that has more in memory at rest for an old list, or a check of the packages
  that sees nothing any more, may be told up to six days late. When it cannot be told, all run. By hand all run, or some:
  `gh workflow run blood-nightly.yml --ref BRANCH -f only="plants walks"`.
- **A red night** is a red run under Actions, for which GitHub writes a mail, as with `ci.yml`'s own nightly. The job that was red runs
  again each night until it is green.
- **The night takes the packages that main built** from the public cache, as far as they are the same, and cannot write there.
- **Cached: only Blood's downloads** (`~/.cache/blood/v1/pkgs`), written on main, by the nightly. **Never** a store or a verdict: Blood
  0.0.22 took old code for new, and that 0.0.30 was not seen to is no proof. Fonts, the compiler and the Debian files are fetched again, each checked by its hash.
- **Before a push**, `scripts/pre-push` checks names and planted bugs, and runs the tests in `nix develop .#blood-ci`. Elsewhere
  it says that it skipped them.
- No job has a secret, so a pull request from outside runs them all.

## The order of functions

The kernel maps 64 KB around every page of a program that is touched. A start runs a tenth of the
functions, but they lay all over the file, so nearly all of it was in memory. The linker now lays
those that a program runs at its start and in a day's use side by side. The lists are in `order/`, one for each
program; `nix/blood-apps.nix` hands them to lld. They run backwards: what only helpers run comes first, what the
start runs last, ending where a window of 64 KB ends (`bench/package/order_list.py` says why).

    bench/package/order.sh PROGRAMS            # trace all again, or: order.sh PROGRAMS scootbar

- **When to run it again:** before each release, when the night is red for it, and after a change to what a start
  or a frame runs. Nobody has to think of it in between: `link.sh` holds the list against the functions that the object
  files have. A renamed one gives its place to the function that took it over (the same name with other types, or the same
  name in another type of its module). A new one is laid beside the listed ones of its module. A function that was there
  and did not run when the list was traced stays away: the comments in a list are short numbers of those.
- **A list that is a little old is no reason to stop a change, one that is far too old is:** the merge queue refuses it when more than
  25 of 100 of a list's names are gone or new (and more than 50), or when nobody counted (`package.sh`), and the packages for other systems, which a release takes, do not build with it.
  The message has the command that traces it anew. The Nix package only warns: whoever builds a release with a patch of his own keeps his build. Above half of that it is a warning
  in the queue, and the night is red. The queue's jobs also run for a pull request that changes `link.sh` or `order/`. In the week before the
  limit an ordinary change moved a list by 0 to 5 of 100, one to code that all share by 3 to 24, but the notifier's to 64, and one to the wallpaper its own to 79: the notifier started in 1.57 ms where it had 1.19, and held 0.7 MB more. Nobody saw it, as the count of the last programs was lost (below).
- **What an ordinary change does to a list.** Each build counts the names that are gone and the new functions without a
  place, and warns above 1 of 100. So does CI wherever it builds the packages (`package.sh --once`, a warning in Actions): in the queue, and for a pull request that changes what they are made of.
  The night traces anew and fails when a program at rest holds more with its old list by 10 percent and 128 KB
  (`bench/package/order-age.sh PROGRAMS`); it says the command that mends it.
- **Machines differ in what a start runs:** the fonts' settings, the icons, the timing. With lists traced on one arm64 machine and
  played on another, no name was gone and 10 functions of the bar's 1,855 were not listed, such as the reader of an `include` in the fonts' settings.
  Known as cold, 9 of them lay in 6 places of their own: 0.2 MB. So a new list keeps what the former one had, and `order-age.sh` says
  in its log what ran there and is in no list. Put that in, on any machine that has the maps (`KEEP=DIR` of `order-age.sh`):
  `python3 bench/package/order_list.py --also DIR/plain/scootbar.map scootbar LOG src/order/scootbar.txt`.
  Then play both (`order-cost.py`): the locker held 128 KB more with what two machines had added, so its list stayed as it was.
  **In the list is not yet among those that run:** 36 of the notifier's were listed, but as late, and GitHub's start runs them: 3 windows, 192 KB.
  `order-age.sh` tells of each program over its limit, and of each named to it, which windows of code and data are in memory
  at rest with both lists, and what ran in those that are there for little (`order_rest.py`). `--also` takes that from the log too: these go into
  the last window, and the list remembers them (`#+ NAME`), so that a new trace on another machine leaves them there.
  The night keeps the lists, the maps and the programs of that machine for five days (`blood-order`). For some programs only, in minutes:
  `gh workflow run blood-nightly.yml --ref BRANCH -f order="scootnotify scootbar"`.
  `order-age.sh` judges by the lowest round: on GitHub's machines scoot has 1.5 MB more at some starts, with fewer page faults.
- **No release with old lists:** run `package.sh` and `order-age.sh` before it, on the very commit; both must be content.
- **Did it help?** `bench/package/order-cost.py RUST_DIR OLD_DIR NEW_DIR ROUNDS SCENE...` plays two builds in turns: memory, page faults,
  time of the first picture and of each action, bare and in a look. Name the rounds before you look.
- **It is traced from the programs as they are shipped**, and lld's map says which function lies where (`BLOOD_MAP`, `link.sh`).
  A build with `--symbols`, `--dev` or another level has other functions: from such a one, 440 KB of the compositor's start
  were in no list, though every name in it was found. `order-test.sh` fails when `order.sh` builds in another way than the package.
- **What it is traced from** is in `bench/package/order.py`, and with a program the helpers it starts from itself, such as those that read pictures. An action that is not there has its functions strewn over the
  file: before popups were, the bar's first one brought in 12 places of 64 KB.
- **Without the numbers the warning came late.** It saw functions that were gone, not new ones. Lists that
  were older by one merge had 4 of 870 names gone for the launcher (no warning) and cost it 131 to 513 KB.
- **After each move to another Blood, run it for all:** `order.sh PROGRAMS` (it keeps what the former lists knew, by name where the hash is new).
  Then the job `order-age` on GitHub, and for each program that it finds bad `order_list.py --also MAP NAME LOG LIST` with its log and the map in `blood-order`.
  0.0.23 cut the code into other functions. The compositor's list
  named only 4 that were gone, but 50 were missing in it, and it held 1 MB more than with 0.0.22; traced again, 0.3 MB.
  With 0.0.24 the locker held 128 KB more at rest with the list of 0.0.23 than with its new one (20 of 20 rounds).
- **Trace where a start is like everybody's:** `PROGRAMS` a package's folder, `$(nix build --print-out-paths .#scoot-blood-all)/bin`, and `TMPDIR` on the disk of `/`. The launcher's list
  was traced on Rust's scoot, which tells a new window of no pointer above it, and in `/dev/shm`, where a program asks otherwise
  whether its files answer. What every start runs came late in it or among the cold: 380 KB more at rest, in 12 of 12 rounds. `order.sh` now refuses a desktop that is not in Blood, before it builds, and takes `/var/tmp` when `TMPDIR` is on another disk.
  All other lists were traced again so: 128 KB less at rest for scootbg, 64 for scoot and scootnotify, the rest level or a little less.
- **The same code is cut in two ways,** by what the C compiler answers to `-v --target=... -###`. If it ends with 0, Blood
  links the standard library as an archive where it has one for the processor, as in our shell. If not, it compiles that anew inside
  the program. What we ship is the second, on both processors, and the lists are traced from that, so `link.sh` ends that question with 1.
  Blood then says "cannot verify Clang default config" in the packages' builds: that is this. Up to 0.0.24 the question had no
  `-###`, and failed by the words for lld that `link.sh` hands on. 0.0.28 answered it in spite of them: on arm64 4,594 functions
  of the portal were in no list, on x86-64, for which there is no archive at `generic`, 27.
  **It has to be the same answer for all:** Blood asks once for all programs that are built with one cache. `order-test.sh` and
  `package-plants.py` hold both. `scripts/blood-build`, `blood-fresh` and the tests link without `link.sh` and a list: they are cut in the first way, all of
  them, whatever was built before. None of it is shipped, so do not time or weigh those as what users get. Blood keeps a good answer in its cache, also for a new store, so `order.sh` builds with a cache
  of its own, as the package does. A `link.sh` that answers well needs new lists for all programs at `--opt` 2 and 3.
- **What an old list costs:** nothing breaks. Each function of a start that the list lacks may cost 64 KB: with
  a tenth of the launcher's names taken out, half of the gain was gone.
- **Names are stable.** Between two versions of the launcher, 2542 of 2737 stayed. Three functions that
  were in both had another hash, since their types had changed.
- **On x86** the names of functions are the same: at most 4 of a list's are gone there. Only what the compiler
  makes for a type is called otherwise, so it is not counted. The lists of January 2027 were
  traced on x86-64, and hold at rest what the former ones did with the compiler they were traced for, give or take 0.13 MB.
- Two builds still give the same bytes. The size changes by less than 1 kB.
- **A profile (`--pgo`) gives less**, for the launcher 3233 KB where the order gives 2042 (20 of 20 rounds),
  and starts and keys are not to be told apart. Blood 0.0.22 also passed over a profile without a word when
  `BLOOD_CC` is set, as it is here; 0.0.23 was not asked.

What it gives in memory: `SPEED.md`.

## Which processors

`BLOOD_CPU` decides. Blood's own default asks for more than Rust's build does:

| | Default | Here (`generic`) |
|---|---|---|
| x86-64 | `x86-64-v3`, AVX2: Intel from 2013 on, not older Atoms and Celerons | any x86-64 |
| arm64 | ARMv8.2 with dot product and LSE, so no Raspberry Pi 4 | any ARMv8 |

The packages take `generic`. What that costs in speed, and what it is for: `DISTRO.md`. On x86-64 a name that Blood
does not know becomes v3 without a word; on arm64 it is an error. So `nix/blood-apps.nix` refuses any other name, and
`bench/package/processor.sh` reads the machine code of what ships: a build for newer processors ends the packages' build.
