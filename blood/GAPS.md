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
| Compositor | 0 | 0 |
| Bar | 0 | 0 |
| Launcher, notifications, lock, login, `scoot look` | 0 | 0 |
| Packaging and checks | 0 | 2 |
| **Together (2 rows)** | **0** | **2** |

What is there by name but does otherwise: `PARITY.md`. Nothing is missing by name in: IPC requests, events and actions (all are there), the default key
bindings (the same list), `scoot msg`, `scootbg`'s commands, `scoot-look`, the portal,
the config keys of the launcher, notifications, lock and looks, and the D-Bus names used.

## The compositor (`scoot`)

| # | What is missing | Rust | Blood place | Where | Size | What waits for it |
|---|---|---|---|---|---|---|

Remote control (C7) is done: `VINPUT.md`. So are night light and mode setting by atomic commits,
gestures and GPU frames under `--nested` (`SCREENS2.md`). That the CPU draws when the GPU has two
outputs was never so: `bench/gpu-outputs.py`.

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
| `scoot` | ported |
| `scoot-core` | ported (`scoot-core`) |
| `scoot-ipc` | ported (`scoot-ipc`) |
| `scootctl` | ported (`scootctl`) |
| `scoot-look` | ported (`scoot-look`) |
| `scoot-dbus` | ported (`scoot-dbus`) |
| `scoot-globalshortcuts-portal` | ported (`scoot-portal`) |
| `scoot-rt` | ported as far as used: `scootkit.ease`, `scoot-zone` |
| `scoot-xdg` | ported (`scootkit.entry`) |
| `scootbar` | ported |
| `scootbg` | ported |
| `scootbg-mem` | not needed as a package |
| `scootlaunch` | ported |
| `scootlock` | ported |
| `scootnotify` | ported |
| `scootgreet` | ported |
| `scootui` | ported |
| `scoot-version` | ported (`label.sh`, `scootkit/version.blood`) |

## Still shaped like Rust

Against the guide of Blood 0.0.22. Only 14 is left: 3, 4, 7, 11, 12, 13 and 15 are done, in
`SHAPES.md`, which also says what of them was not worth it.

| # | Place | What | Better |
|---|---|---|---|
| 14 | `bench/compositor-plant.sh` and the lists beside it | Planted bugs are patches in text files, 1,366 lines of them in six, tried by hand with a rebuild each. `verify.breaks` is used nowhere | For the cores with a model, mutants inside the tests, with `assert_caught()`. Keep patches for the rest |

`fixed_gamma` (`scoot/state.blood:266`), a flag from the rim to the core, is gone in `seat`
already, and there is one reader of looks.

## Order of the code

Read from the sources of this branch, tests and generated protocol code apart. Two copies were
looked for by equal lines and by functions of one name with much the same words.

**Largest functions**, in lines. Most others are below 65.

| Function | Lines | |
|---|---|---|
| `scootctl/request_docs.blood:14` `Verb.doc` | 154 | text, a `match` over the verbs |
| `scoot-xwm/toy.blood:288` `Toy.serve_one` | 147 | a pretended X server; no test file since `scoot`'s tests use it too |
| `scootnotify/request.blood:141` `read_request`, `scoot-core/replay.blood:98` `say_world` | 84 | |
| `scoot-dbus/a11y_answer.blood:329` `put_answer` | 82 | |
| `scootnotify/pane.blood:191` `Screen.center_hears`, `scoot/obey.blood:43` `Server.obey`, `scoot-cursor/outline.blood:76` `Outline.path` | 80 | |
| `scootctl/looks/new.blood:95` `draw_look` | 78 | |

**Largest files**: `scoot-greet/flow` 808, `scoot-xwm/wm` 745, `scootui/draw/outline` 737,
`scootnotify/screen` 725, `scootnotify/daemon` 713, `scootbg/help` 665 (text), `scootnotify/pane` 623,
`scoot-xwm/pick` 583, `scootbar/minimap` 561, `scootlock/lock` 503. Of tests: `scoot/world_tests` 1,024 (the
3,757 of `scoot/protocol/ask_tests` are generated). `scoot` is one package of 23,462 lines, more than
`scootbar` (15,141) and `scootui` (10,220): an edit anywhere checks it all.

**Code that exists twice**

| What | Where |
|---|---|
| The first trial of a compositor, 3,034 lines with tests, and `spike-ffi` | `spike-compositor`: `sys`, `geometry`, `surface`, `paint`, `server`, `keys` are older copies of `scoot`'s. Both can go, once nobody wants the `pread` comparison of `COMPOSITOR.md` |
| Messages with descriptors: how the control bytes are laid out, some 30 lines | `scoot/sys`, `scootkit/sys`. `scoot` looks at each descriptor before it takes it and has tests in which the kernel fails; `scootkit` closes what was not asked for |
