# What the Rust scoot does and Blood's does not

Read on 2026-12-24 in the code, not in the other files here. Nothing was built or run.

**How it was checked.** Config keys and command lines were taken from `site/config-keys/`
and `site/cli-help/`, which Rust tests hold to the programs. Each name was then looked for in
Blood's source, tests left out, here and in the five worktrees beside this one. So a row says
that the code is not there. That a thing is *not* listed says only that its name was found, not
that it behaves the same. Rows marked **(from notes)** rest on a worktree's own notes.

**Where** says who has it: everything the worktrees had is merged, so **nobody**.
**Size**: S is under a day of an agent's hours, M a few days, L more.
Rust places are under `crates/`, Blood's under `blood/`.

## In short

| | In worktrees | Nobody has it |
|---|---|---|
| Compositor | 0 | 4 |
| Bar | 0 | 0 |
| Launcher, notifications, lock, login, `scoot look` | 0 | 0 |
| Packaging and checks | 0 | 2 |
| **Together (6 rows)** | **0** | **6** |

Nothing is missing by name in: IPC requests, events and actions (all are there), the default key
bindings (the same list), `scoot msg`, `scootbg`'s commands, `scoot-look`, the portal,
the config keys of the launcher, notifications, lock and looks, and the D-Bus names used.

## The compositor (`scoot`)

| # | What is missing | Rust | Blood place | Where | Size | What waits for it |
|---|---|---|---|---|---|---|
| C10 | With two outputs and `--renderer gpu` the CPU draws (from notes) | `scoot/src/compositor/render.rs` | `scoot/glass.blood` | nobody | M | C6 |
| C16 | Night light and mode setting by atomic commits, which Apple's display driver needs | `scoot/src/compositor/tty/ctm.rs:59` | `scoot/drm.blood` | nobody | M | after C3, needs hardware |
| C17 | `--nested`: touchpad gestures from the host | `scoot/src/compositor/nested.rs:577` | `scoot/nested.blood` | nobody | S | after C3 |
| C18 | `--nested`: GPU frames handed to the host as dma-bufs | `scoot/src/compositor/nested.rs:713` | `scoot/nested.blood` | nobody | M | after C4 |

Remote control (C7) is done: `VINPUT.md`.

Not gaps, though older notes say so: moving windows by their own frame (`scoot/window.blood:201`),
`--private-look`, 64 control connections and lines of 1 MiB (`scoot/desk.blood:36`). Neither
version has touch, plans from `wlr-output-management`, or captures of one window.

## The bar (`scootbar`)

| # | What is missing | Rust | Blood place | Where | Size | What waits for it |
|---|---|---|---|---|---|---|

## The other programs

Nothing is missing by name: looks, the gallery and the last `scoot look` commands are in `WEAR.md`.

Done since, in `APPS2.md`: A5 to A9 and shapes 5, 9 and 13. A9 was wrong: `scootbg` did
end cleanly on all three; what it did wrong was to end on one it was started to ignore.

Tried with the real PAM, greetd, logind and systemd in one test machine (`PACKAGE.md`). Never tried
with the real thing (from notes): Orca, xdg-desktop-portal, any real GPU driver. Rust's debugging variables (`SCOOTBG_DEBUG_*` and the like) are left out on purpose.

## Packaging and checks

Nix packages, the switch in the modules, the version and the CI job are there: `PACKAGE.md`.
Rust itself has no shell completions and no man pages.

| # | What is missing | Rust | Blood place | Size | What waits for it |
|---|---|---|---|---|---|
| P5 | Debian, Fedora and Arch packages. A build must happen on the oldest system it is for: Nix's asks for glibc 2.38 | `packaging/deb/build-deb.sh`, `packaging/rpm/scoot.spec`, `packaging/arch/` | same | M | everyone without Nix |
| P7 | x86-64 was evaluated, never built or run, and the login test (`nix/blood-vm-test.nix`) runs by hand, in no CI job | `.github/workflows/ci.yml` (`greeter_vm`) | same | S | a machine with KVM |

## Crates

| Crate | In Blood |
|---|---|
| `scoot` | partly: the C rows |
| `scoot-core` | ported (`scoot-core`) |
| `scoot-ipc` | ported (`scoot-ipc`) |
| `scootctl` | ported (`scootctl`) |
| `scoot-look` | ported (`scoot-look`) |
| `scoot-dbus` | ported (`scoot-dbus`) |
| `scoot-globalshortcuts-portal` | ported (`scoot-portal`) |
| `scoot-rt` | ported as far as used: `scootkit.ease`, `scoot-zone` |
| `scoot-xdg` | ported (`scootkit.entry`) |
| `scootbar` | partly: the B rows |
| `scootbg` | ported |
| `scootbg-mem` | not needed as a package |
| `scootlaunch` | ported |
| `scootlock` | ported |
| `scootnotify` | ported |
| `scootgreet` | ported |
| `scootui` | ported |
| `scoot-version` | ported (`label.sh`, `scootkit/version.blood`) |

## Still shaped like Rust

Against the guide of Blood 0.0.22. By what it would save, most first. Only 3 and 14 are left:
4, 7, 11, 12, 15 and the rest of 13 are done, in `SHAPES.md`, which also says what of 4 and 12 was
not worth it.

| # | Place | What | Better |
|---|---|---|---|
| 3 | `scoot/request.blood:25` | One function of 352 lines sends every request on, and 318 places in 43 files take the whole `World` to change | A function for each protocol, and parts that own their state, as `guard` and `motion` do. Then a model needs only its part |
| 14 | `bench/compositor-plant.sh` and the lists beside it | Planted bugs are patches in text files, 1,366 lines of them in six, tried by hand with a rebuild each. `verify.breaks` is used nowhere | For the cores with a model, mutants inside the tests, with `assert_caught()`. Keep patches for the rest |

`fixed_gamma` (`scoot/state.blood:266`), a flag from the rim to the core, is gone in `seat`
already, and there is one reader of looks.

## Order of the code

Read from the sources of this branch, tests and generated protocol code apart. Two copies were
looked for by equal lines and by functions of one name with much the same words.

**Largest functions**, in lines. Most others are below 65.

| Function | Lines | |
|---|---|---|
| `scoot/request.blood:25` `act` | 416 | row 3 above; the one that matters |
| `scootctl/request_docs.blood:14` `Verb.doc` | 154 | text, a `match` over the verbs |
| `scoot-xwm/toy.blood:288` `Toy.serve_one` | 147 | a pretended X server; no test file since `scoot`'s tests use it too |
| `scootnotify/request.blood:141` `read_request`, `scoot-core/replay.blood:98` `say_world` | 84 | |
| `scoot-dbus/a11y_answer.blood:329` `put_answer` | 82 | |
| `scootnotify/pane.blood:191` `Screen.center_hears`, `scoot/obey.blood:43` `Server.obey`, `scoot-cursor/outline.blood:76` `Outline.path` | 80 | |
| `scootctl/looks/new.blood:95` `draw_look` | 78 | |

**Largest files**: `scoot-greet/flow` 808, `scoot-xwm/wm` 745, `scootui/draw/outline` 737,
`scootnotify/screen` 725, `scootnotify/daemon` 713, `scootbg/help` 665 (text), `scootnotify/pane` 623,
`scoot-xwm/pick` 583, `scootlock/lock` 570, `scootbar/minimap` 561. Of tests: `scoot/world_tests` 1,018 (the
3,757 of `scoot/protocol/ask_tests` are generated). `scoot` is one package of 23,462 lines, more than
`scootbar` (15,064) and `scootui` (10,306): an edit anywhere checks it all.

**Packages that ask for more than they use**

| Package | Asks for | Uses |
|---|---|---|
| `scootpam`, `scootlock-check` | all of `scootlock` and `scootui`, so fonts, pictures and svg stand beside the password | `scootui.line.Pages`, `scootlock.judge`, `.system` and one message. Those want a small package |
| `scootnotify` | `image` | nothing |
| 13 packages | much the same list of some 30 C functions, copied from `scootkit` | their own few; what `allow_ffi` needs of it is to be tried |

**Code that exists twice**

| What | Where |
|---|---|
| The first trial of a compositor, 3,034 lines with tests, and `spike-ffi` | `spike-compositor`: `sys`, `geometry`, `surface`, `paint`, `server`, `keys` are older copies of `scoot`'s. Both can go, once nobody wants the `pread` comparison of `COMPOSITOR.md` |
| Messages with descriptors: `Message.aim`, `send`, `receive`, `pair` | `scoot/sys`, `scootkit/sys` |
| How a picture gets to the screen: `present`, `fit`, `present_part`, `present_ground` | `scootlock/lock:487`, `scoot-greet/present:60` |
| `Hears`, the screen reader's ear | `scootlock/hears`, `scoot-greet/hears` |
| `suggest`, "did you mean" | `scoot-ipc/help:11`, `scootkit/words:109` |
| `linear`, Oklab to light, to the last digit | `scoot-look/color:100`, `scootkit/hue:130`; much of it in `scootui/draw/avatar:122` |
| `minutes`, reading HH:MM | `scoot-zone/zone:130`, `scootctl/looks/units:39`, `scootnotify/hours:27`, `scoot/wallpaper:159` |
| `escaped`, text without control characters | `scootlock/cli:125`, `scootnotify/config:335` |
| `Lines`, a stream cut into lines | `scoot-ipc/lines`, `scootkit/lines` |
| `connect` to the display | `scootbar/bar:76`, `scootui/shell:180`, `scootkit/display:36` |
| `machine_id`, and `print` | `scootnotify/daemon:646`, `scoot-portal/main:191`; `scootnotify/main:23`, `scootkit/base:6` |
| `wear`, a look put on | `scootlaunch/look:67`, `scootui/draw/look:93`, `scootnotify/look:168` |
| Easing curves | `scootkit/ease`, `scootbg/easing` |
