# What is not there, and what could be better

**Nothing of the Rust scoot is missing by name**: every config key, command, request, event, protocol, key binding and page was looked
for (`PARITY.md`, which also lists what is otherwise on purpose). Neither version has touch screens, plans from
`wlr-output-management`, captures of one window, HDR, shell completions or man pages.

## Not there

| What | What waits for it |
|---|---|
| x86-64 ran on GitHub's runners (tests, packages, the login machine) and under qemu-user (`DISTRO.md`), never on a machine with a screen | a real x86-64 machine |
| `blood-nightly.yml` has never run on GitHub | main: a schedule runs only from there |
| Signing and a package repository. A release builds and tries the packages and keeps them with the run (`DISTRO.md`) | a key; the word that they shall be published |
| Whole systems with the Rust upgrade, openSUSE and an Ubuntu without a graphics card in them (`DISTRO.md`): written, not run | a run on GitHub |
| Real hardware: `HARDWARE.md` lists what to try | somebody with the machines |
| Emoji in color, to do after the PR: a box, or one color where a font has an outline. Rust draws a box too, or nothing where the bar's `fallback-fonts` names Noto Color Emoji (seen live). It takes `CBDT`, `sbix` and `COLR` in `scootui/draw`, and `spare` that no longer passes such fonts over | |
| `blood lint` in CI: the tree has many old warnings | |

## Rust's crates and where they went

By the same name, but: `scoot-globalshortcuts-portal` is `scoot-portal`; `scootgreet` is `scoot-greet`; `scoot-xdg` is
`scootkit.entry`; `scoot-rt` is `scootkit.ease` and `scoot-zone`; `scoot-version` is `label.sh` and `scootkit/version.blood`;
`scootbg-mem` is not needed.

## Shapes that could be better

- For the cores with a model, bugs could be planted inside the tests (`verify.breaks`, `assert_caught()`) and not as patches
  that are tried with a rebuild each (`bench/planted`).
- `Lane` is one mutable object with a screen's buffers; frames and descriptors are plain numbers.
- Round corners take a drawing for each run of pixels that are cut alike: some 20 for a frame with two windows.
- A client's shared memory is always copied to the GPU. `udmabuf` could save that, but only where users may open it.
- The bar's flags: `scootbar/README.md`.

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

**Largest files**: `scootnotify/daemon` 742, `scootui/draw/outline` 737, `scootnotify/screen` 712, `scoot-greet/flow` 687,
`scootbg/help` 665 (text), `scootnotify/pane` 595, `scoot-xwm/pick` 583, `scoot/server` 569, `scoot/xwindow` 553. Of tests: `scoot/world_tests` 1,024 (the
3,757 of `scoot/protocol/ask_tests` are generated). `scoot` is one package of 23,462 lines, more than
`scootbar` (15,141) and `scootui` (10,220): two packages were
tried and cost more after an edit (f2a481eed).

**Code that exists twice**

| What | Where |
|---|---|
| Messages with descriptors: how the control bytes are laid out, some 30 lines | `scoot/sys`, `scootkit/sys`. `scoot` looks at each descriptor before it takes it and has tests in which the kernel fails; `scootkit` closes what was not asked for |
